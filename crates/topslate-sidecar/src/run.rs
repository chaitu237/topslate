//! Starting a sidecar, asking it, and making sure it is gone afterwards.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::protocol::{Hello, Kind, PROTOCOL_VERSION, Word};

/// The limits a sidecar is held to. They are TopSlate's and are never read from the sidecar.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    /// How long it may take to say hello, and to answer a health check.
    pub start: Duration,
    /// The least time any request is given.
    pub floor: Duration,
    /// A request is given `floor` plus the time the sidecar declared for that much audio, times this.
    pub slack: f64,
    /// The longest one answer may be, in bytes.
    pub max_answer_bytes: usize,
    /// The memory that is free for it, in megabytes. A sidecar that declares more is refused.
    pub memory_available_mb: u64,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SidecarError {
    /// The program could not be started at all.
    #[error("the sidecar could not be started: {0}")]
    Start(String),
    #[error("the sidecar did not answer {what} within {seconds} seconds, so it was stopped")]
    Timeout { what: &'static str, seconds: u64 },
    #[error("the sidecar stopped before it answered")]
    Exited,
    #[error("the sidecar's answer is not the protocol: {0}")]
    Protocol(String),
    #[error("the sidecar speaks protocol version {theirs}; this program speaks version {ours}")]
    Version { theirs: u32, ours: u32 },
    #[error(
        "the sidecar says it needs {declared_mb} MB of memory and {available_mb} MB is free, so it was not used"
    )]
    TooMuchMemory { declared_mb: u64, available_mb: u64 },
    #[error("the sidecar's answer is longer than {limit} bytes, so it was stopped")]
    TooLong { limit: usize },
    /// The sidecar itself said it could not do it. It is still running and can be asked again.
    #[error("the sidecar could not do it: {0}")]
    Refused(String),
    #[error("what the sidecar made is not what was asked for: {0}")]
    Output(String),
    #[error("this sidecar does {has:?}, not {asked:?}")]
    WrongKind { has: Kind, asked: Kind },
}

/// What a speech request made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speech {
    /// The length of the recording, as the sidecar reports it. The studio measures the file itself.
    pub audio_ms: u64,
}

/// One line from the sidecar, or why there is none.
enum Line {
    Text(Vec<u8>),
    TooLong,
    Closed,
}

/// A running sidecar. Dropping it stops the program and everything the program started.
pub struct Sidecar {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Line>,
    hello: Hello,
    limits: Limits,
    stopped: bool,
}

/// Reads the sidecar's output a line at a time, never holding more than the limit.
fn read_lines(out: impl Read, limit: usize, to: mpsc::Sender<Line>) {
    let mut reader = BufReader::new(out);
    loop {
        let mut line = Vec::new();
        // One byte more than the limit is enough to know the line is too long.
        let read = (&mut reader)
            .take(limit as u64 + 1)
            .read_until(b'\n', &mut line);
        let message = match read {
            Ok(0) | Err(_) => Line::Closed,
            Ok(_) if line.ends_with(b"\n") => {
                line.pop();
                Line::Text(line)
            }
            Ok(_) if line.len() > limit => Line::TooLong,
            // The output ended in the middle of a line.
            Ok(_) => Line::Closed,
        };
        let last = !matches!(message, Line::Text(_));
        if to.send(message).is_err() || last {
            return;
        }
    }
}

/// A name that is only a name: letters, digits, `-`, `_` and `.`, not starting with a dot.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl Sidecar {
    /// Starts the program and reads its hello. The program is given no input but the protocol, its
    /// error output is thrown away, and it runs in a process group of its own so that everything
    /// it starts can be stopped with it.
    pub fn start(program: &Path, args: &[&str], limits: Limits) -> Result<Sidecar, SidecarError> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| SidecarError::Start(format!("`{}`: {e}", program.display())))?;
        let (stdin, stdout) = match (child.stdin.take(), child.stdout.take()) {
            (Some(stdin), Some(stdout)) => (stdin, stdout),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SidecarError::Start(
                    "its input and output could not be opened".into(),
                ));
            }
        };
        let (to, lines) = mpsc::channel();
        let limit = limits.max_answer_bytes;
        thread::spawn(move || read_lines(stdout, limit, to));
        let mut sidecar = Sidecar {
            child,
            stdin: Some(stdin),
            lines,
            // Replaced below; a sidecar is never handed out with this.
            hello: Hello {
                name: String::new(),
                protocol: 0,
                kind: Kind::Speech,
                languages: Vec::new(),
                model: None,
                peak_memory_mb: 0,
                seconds_per_audio_minute: 1.0,
                cost_micros_per_audio_minute: 0,
            },
            limits,
            stopped: false,
        };
        let start = sidecar.limits.start;
        let answer = sidecar.ask(
            "hello",
            json!({"op": "hello", "protocol": PROTOCOL_VERSION}),
            start,
        )?;
        let hello = sidecar.checked_hello(answer);
        match hello {
            Ok(hello) => {
                sidecar.hello = hello;
                Ok(sidecar)
            }
            Err(e) => Err(sidecar.stop_with(e)),
        }
    }

    fn checked_hello(&self, mut answer: Value) -> Result<Hello, SidecarError> {
        // The version is looked at first, so that a newer sidecar is named as that and not as a
        // sidecar with unknown fields.
        if let Some(theirs) = answer["protocol"].as_u64()
            && theirs != u64::from(PROTOCOL_VERSION)
        {
            return Err(SidecarError::Version {
                theirs: u32::try_from(theirs).unwrap_or(u32::MAX),
                ours: PROTOCOL_VERSION,
            });
        }
        if let Some(fields) = answer.as_object_mut() {
            fields.remove("ok");
        }
        let hello: Hello = serde_json::from_value(answer)
            .map_err(|e| SidecarError::Protocol(format!("its hello is not a hello: {e}")))?;
        let bad = |what: &str| Err(SidecarError::Protocol(format!("its hello has {what}")));
        if !plain_name(&hello.name) {
            return bad("a name that is not a plain name");
        }
        if !hello.seconds_per_audio_minute.is_finite() || hello.seconds_per_audio_minute <= 0.0 {
            return bad("a speed that is not above zero");
        }
        if hello.cost_micros_per_audio_minute < 0 {
            return bad("a cost below zero");
        }
        if hello.languages.iter().any(|l| !plain_name(l)) || hello.languages.len() > 200 {
            return bad("a language that is not a plain code");
        }
        if let Some(model) = &hello.model
            && (!plain_name(&model.file)
                || model.sha256.len() != 64
                || !model.sha256.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return bad("a model file that is not a plain name with a SHA-256");
        }
        if hello.peak_memory_mb > self.limits.memory_available_mb {
            return Err(SidecarError::TooMuchMemory {
                declared_mb: hello.peak_memory_mb,
                available_mb: self.limits.memory_available_mb,
            });
        }
        Ok(hello)
    }

    /// What the sidecar said about itself.
    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    /// The process number of the sidecar.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Stops the sidecar and everything it started. Safe to call more than once.
    fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.stdin = None;
        // The whole group, so a program the sidecar started does not outlive it. The sidecar is the
        // leader of its own group, whose number is the sidecar's.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", self.child.id())])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn stop_with(&mut self, error: SidecarError) -> SidecarError {
        self.stop();
        error
    }

    /// Sends one request and reads one answer. Anything but a well-formed answer in time ends the
    /// sidecar. An answer that says `ok: false` is the sidecar's own refusal and does not.
    fn ask(
        &mut self,
        what: &'static str,
        request: Value,
        within: Duration,
    ) -> Result<Value, SidecarError> {
        // A sidecar that was stopped has no input left to write to, and is answered for below.
        // `to_string` writes a JSON object on one line: a line break in a text is written as `\n`.
        let line = format!("{request}\n");
        let sent = match self.stdin.as_mut() {
            Some(stdin) => stdin
                .write_all(line.as_bytes())
                .and_then(|()| stdin.flush()),
            None => return Err(SidecarError::Exited),
        };
        if sent.is_err() {
            return Err(self.stop_with(SidecarError::Exited));
        }
        let bytes = match self.lines.recv_timeout(within) {
            Ok(Line::Text(bytes)) => bytes,
            Ok(Line::TooLong) => {
                let limit = self.limits.max_answer_bytes;
                return Err(self.stop_with(SidecarError::TooLong { limit }));
            }
            Ok(Line::Closed) | Err(RecvTimeoutError::Disconnected) => {
                return Err(self.stop_with(SidecarError::Exited));
            }
            Err(RecvTimeoutError::Timeout) => {
                return Err(self.stop_with(SidecarError::Timeout {
                    what,
                    seconds: within.as_secs(),
                }));
            }
        };
        let answer: Value = match serde_json::from_slice(&bytes) {
            Ok(value @ Value::Object(_)) => value,
            _ => {
                return Err(self.stop_with(SidecarError::Protocol(
                    "a line that is not a JSON object".into(),
                )));
            }
        };
        match answer["ok"].as_bool() {
            Some(true) => Ok(answer),
            Some(false) => {
                let why = answer["error"]
                    .as_str()
                    .unwrap_or("it gave no reason")
                    .chars()
                    .take(500)
                    .collect();
                // A sidecar that cannot even say hello is of no use.
                if what == "hello" {
                    self.stop();
                }
                Err(SidecarError::Refused(why))
            }
            None => Err(self.stop_with(SidecarError::Protocol(
                "an answer that does not say `ok`".into(),
            ))),
        }
    }

    /// The time a request about this much audio is given.
    fn time_for(&self, audio: Duration) -> Duration {
        let declared = self.hello.seconds_per_audio_minute * audio.as_secs_f64() / 60.0;
        let extra = (declared * self.limits.slack).clamp(0.0, 24.0 * 3600.0);
        self.limits.floor + Duration::from_secs_f64(extra)
    }

    fn must_be(&self, asked: Kind) -> Result<(), SidecarError> {
        if self.hello.kind == asked {
            Ok(())
        } else {
            Err(SidecarError::WrongKind {
                has: self.hello.kind,
                asked,
            })
        }
    }

    /// Asks whether the sidecar is still able to work.
    pub fn health(&mut self) -> Result<(), SidecarError> {
        let within = self.limits.start;
        self.ask("health", json!({"op": "health"}), within)
            .map(|_| ())
    }

    /// Asks for a recording of `text` at `out`, which must be an absolute path where nothing is yet.
    /// `expected_audio` is about how long the recording will be; it sets the time limit.
    pub fn speech(
        &mut self,
        text: &str,
        language: Option<&str>,
        voice: Option<&str>,
        out: &Path,
        expected_audio: Duration,
    ) -> Result<Speech, SidecarError> {
        self.must_be(Kind::Speech)?;
        let Some(place) = out.to_str().filter(|_| out.is_absolute()) else {
            return Err(SidecarError::Output(
                "the place for the recording must be an absolute path".into(),
            ));
        };
        if out.symlink_metadata().is_ok() {
            return Err(SidecarError::Output(
                "there is already something at the place for the recording".into(),
            ));
        }
        let within = self.time_for(expected_audio);
        let answer = self.ask(
            "speech",
            json!({"op": "speech", "text": text, "language": language, "voice": voice, "out": place}),
            within,
        )?;
        let made = (|| {
            if answer["out"].as_str() != Some(place) {
                return Err("it says it wrote somewhere else".to_string());
            }
            let audio_ms = answer["audio_ms"]
                .as_u64()
                .filter(|ms| *ms > 0)
                .ok_or("it did not say how long the recording is")?;
            // Looked at without following a link: a link is not a recording.
            let file = out
                .symlink_metadata()
                .map_err(|_| "there is no file where it says it wrote".to_string())?;
            if !file.file_type().is_file() {
                return Err("what is there is not a regular file".to_string());
            }
            if file.len() == 0 {
                return Err("the file is empty".to_string());
            }
            Ok(Speech { audio_ms })
        })();
        made.map_err(|why| self.stop_with(SidecarError::Output(why)))
    }

    /// Asks for the words in a recording and when each is said. `length` is the recording's length
    /// as the studio measured it; `hint` is the script, if there is one.
    pub fn transcribe(
        &mut self,
        audio: &Path,
        length: Duration,
        language: Option<&str>,
        hint: Option<&str>,
    ) -> Result<Vec<Word>, SidecarError> {
        self.must_be(Kind::Transcribe)?;
        let audio_ms = u64::try_from(length.as_millis()).unwrap_or(u64::MAX);
        let within = self.time_for(length);
        let mut answer = self.ask(
            "transcribe",
            json!({
                "op": "transcribe", "audio": audio.to_string_lossy(), "audio_ms": audio_ms,
                "language": language, "hint": hint,
            }),
            within,
        )?;
        let checked = (|| {
            let words: Vec<Word> = serde_json::from_value(answer["words"].take())
                .map_err(|e| format!("its words are not words: {e}"))?;
            let mut last = 0;
            for word in &words {
                if word.text.trim().is_empty() {
                    return Err("a word with no text".to_string());
                }
                if word.start_ms < last || word.end_ms < word.start_ms || word.end_ms > audio_ms {
                    return Err(format!(
                        "the word `{}` is out of order or outside the recording",
                        word.text.chars().take(40).collect::<String>()
                    ));
                }
                last = word.start_ms;
            }
            Ok(words)
        })();
        checked.map_err(|why| self.stop_with(SidecarError::Protocol(why)))
    }

    /// Tells the sidecar to leave, waits a moment for it, and then makes sure it is gone.
    pub fn shutdown(mut self) {
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = stdin.write_all(b"{\"op\":\"shutdown\"}\n");
            let _ = stdin.flush();
        }
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.stop();
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        self.stop();
    }
}
