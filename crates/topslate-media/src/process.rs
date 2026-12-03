//! Running a helper to completion with a deadline.

use std::io::Read;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::MediaError;

pub(crate) struct Finished {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

/// How much of the helper's error text is kept.
const STDERR_KEPT: u64 = 64 * 1024;

/// Runs `command` and collects its output. The helper is killed when it runs
/// past `limit` or writes more than `max_stdout` bytes.
pub(crate) fn run(
    mut command: Command,
    limit: Duration,
    doing: &'static str,
    max_stdout: u64,
) -> Result<Finished, MediaError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| MediaError::HelperMissing(e.to_string()))?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");

    // One byte more than allowed is read, so "exactly the limit" and "over
    // the limit" can be told apart.
    let over_limit = Arc::new(AtomicBool::new(false));
    let reader_flag = over_limit.clone();
    let out_reader = thread::spawn(move || {
        // Room for all the output is reserved at once. Growing by doubling copies a large
        // picture several times and leaves up to twice its size reserved after it. Only
        // address space is reserved: pages are used as the helper writes. Output expected to
        // be larger than 256 MB still grows as it comes.
        let mut bytes = Vec::with_capacity((max_stdout + 1).min(256 << 20) as usize);
        let _ = stdout.take(max_stdout + 1).read_to_end(&mut bytes);
        if bytes.len() as u64 > max_stdout {
            reader_flag.store(true, Ordering::SeqCst);
        }
        bytes
    });
    let err_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(STDERR_KEPT).read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });

    let deadline = Instant::now() + limit;
    let mut pause = Duration::from_millis(1);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if over_limit.load(Ordering::SeqCst) {
            // The output passed its size limit while the helper is still writing; it
            // would otherwise block forever on a full pipe. A reader that merely
            // finished (the helper closed its output and is slow to exit, as on a
            // busy machine) is not this case, so only the reader's own count decides.
            let _ = child.kill();
            let _ = child.wait();
            return Err(MediaError::TooLarge(format!(
                "the helper produced more than {max_stdout} bytes while {doing}"
            )));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            // The readers are left to finish on their own: a grandchild may
            // still hold the pipes open, and waiting for it would defeat the
            // deadline.
            return Err(MediaError::TimedOut(doing));
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    };

    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    if stdout.len() as u64 > max_stdout {
        return Err(MediaError::TooLarge(format!(
            "the helper produced more than {max_stdout} bytes while {doing}"
        )));
    }
    Ok(Finished {
        status,
        stdout,
        stderr,
    })
}

/// The last meaningful line of the helper's error text, for messages.
pub(crate) fn last_line(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("no reason given")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_helper_that_is_slow_to_exit_after_writing_is_not_called_too_large() {
        // It writes two bytes, closes its output, and only then takes a while to exit:
        // what a busy machine does to any helper.
        let done = run(
            shell("echo x; exec 1>&-; sleep 0.3"),
            Duration::from_secs(5),
            "testing",
            1024,
        )
        .expect("small output must be accepted however slowly the helper exits");
        assert_eq!(done.stdout, b"x\n");
        assert!(done.status.success());
    }

    #[test]
    fn a_helper_that_writes_too_much_is_stopped() {
        let result = run(
            shell("yes | head -c 100000; sleep 5"),
            Duration::from_secs(5),
            "testing",
            1024,
        );
        assert!(
            matches!(result, Err(MediaError::TooLarge(_))),
            "{:?}",
            result.map(|f| f.stdout.len())
        );
    }
}
