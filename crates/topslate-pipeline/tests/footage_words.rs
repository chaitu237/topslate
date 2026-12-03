//! D5: hearing the words of a video in pieces, and showing them as captions.
//!
//! The stand-in recogniser here really listens: it reads the piece of sound it
//! is given and reports one "word" for every beep in it, numbered by pitch. So
//! a wrong cut, a wrong offset or a lost piece shows up as wrong words or times.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use topslate_core::{Flicks, Micros, WordCue};
use topslate_export::Cancel;
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, RunnerParts, import_footage};
use topslate_providers::{
    CallRecord, Estimate, ProviderError, TranscribeRequest, Transcriber, fake,
};
use topslate_secrets::Redactor;
use topslate_spec::{FootageSpec, VideoSpec};
use topslate_store::ProjectStore;

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn roomy(_: &Path) -> std::io::Result<u64> {
    Ok(u64::MAX / 2)
}

/// When each beep starts and how long it lasts, in milliseconds: irregular, with a long silence
/// around every minute so that pieces can end there.
fn beeps(total_ms: i64) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    let mut at = 700;
    let mut n = 0_i64;
    while at + 600 < total_ms {
        let length = 180 + (n * 37) % 240;
        out.push((at, length));
        at += length + 220 + (n * 53) % 900;
        // Nothing is said from 2 s before each whole minute to 2 s after it.
        let minute = (at + 2_000) / 60_000 * 60_000;
        if minute > 0 && (at - minute).abs() < 2_000 {
            at = minute + 2_000;
        }
        n += 1;
    }
    out
}

/// A video with the beeps as its sound (a small still test card as its picture).
fn beep_video(ff: &Ffmpeg, out: &Path, total_ms: i64) {
    let sound = out.with_extension("f32");
    let mut pcm = vec![0.0_f32; (total_ms * 48) as usize];
    for (start, length) in beeps(total_ms) {
        for n in 0..(length * 48) as usize {
            pcm[(start * 48) as usize + n] =
                (n as f32 * 880.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.4;
        }
    }
    fs::write(
        &sound,
        pcm.iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>(),
    )
    .unwrap();
    let done = ff
        .command()
        .args(["-y", "-f", "lavfi", "-i"])
        .arg(format!(
            "testsrc2=size=160x90:rate=5:duration={}",
            total_ms as f64 / 1000.0
        ))
        .args(["-f", "f32le", "-ar", "48000", "-ac", "1", "-i"])
        .arg(&sound)
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "200k",
        ])
        .args(["-c:a", "aac_at", "-b:a", "128k", "-shortest", "-f", "mp4"])
        .arg(out)
        .output()
        .unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

/// Hears beeps in a WAV file (16-bit, one channel): one word per beep.
struct BeepEars {
    calls: AtomicUsize,
    lengths_ms: Mutex<Vec<i64>>,
}

#[async_trait]
impl Transcriber for BeepEars {
    fn estimate(&self, _: &TranscribeRequest) -> Estimate {
        Estimate {
            cost: Micros::ZERO,
            seconds: 1,
        }
    }

    async fn run(
        &self,
        request: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.lengths_ms
            .lock()
            .unwrap()
            .push(request.length.to_millis());
        let bytes =
            fs::read(&request.audio).map_err(|e| ProviderError::BadResponse(e.to_string()))?;
        let data = bytes
            .windows(4)
            .position(|w| w == b"data")
            .map(|at| &bytes[at + 8..])
            .ok_or_else(|| ProviderError::BadResponse("not a WAV file".into()))?;
        let rate = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as i64;
        let samples: Vec<i16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect();
        let mut cues = Vec::new();
        let mut started: Option<usize> = None;
        let mut quiet = 0_usize;
        let at_ms = |sample: usize| Flicks::from_millis(sample as i64 * 1_000 / rate);
        for (n, value) in samples.iter().enumerate() {
            if value.unsigned_abs() > 2_000 {
                started.get_or_insert(n);
                quiet = 0;
            } else if let Some(from) = started {
                quiet += 1;
                // 20 ms of silence ends a beep.
                if quiet as i64 > rate / 50 {
                    cues.push(WordCue {
                        word: "beep".to_string(),
                        start: at_ms(from),
                        end: at_ms(n - quiet),
                    });
                    started = None;
                }
            }
        }
        if let Some(from) = started {
            cues.push(WordCue {
                word: "beep".to_string(),
                start: at_ms(from),
                end: at_ms(samples.len()),
            });
        }
        Ok((
            cues,
            CallRecord {
                provider: "test".into(),
                model: "beep-ears".into(),
                cost: Micros::ZERO,
                elapsed_ms: 1,
                prompt_version: "v1".into(),
            },
        ))
    }
}

struct Made {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    video: PathBuf,
    ears: Arc<BeepEars>,
}

/// A project with a beep video imported as `talk.mp4`.
fn project(total_ms: i64) -> Made {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p.topslate");
    let mut store = ProjectStore::create(&dir, &VideoSpec::parse(PROTO).unwrap()).unwrap();
    let video = tmp.path().join("talk.mp4");
    beep_video(&ff, &video, total_ms);
    import_footage(&mut store, &ff, &video, &roomy).unwrap();
    Made {
        _tmp: tmp,
        dir,
        video,
        ears: Arc::new(BeepEars {
            calls: AtomicUsize::new(0),
            lengths_ms: Mutex::new(Vec::new()),
        }),
    }
}

/// The engine as a command opens it, hearing with the beep ears, in pieces of `piece_s` seconds.
fn engine(made: &Made, piece_s: i64) -> Engine {
    let ff = ffmpeg();
    let mut providers = fake::providers(&ff);
    providers.transcriber = made.ears.clone();
    providers.models.transcribe = "beep-ears".to_string();
    let mut data = topslate_data::load().unwrap();
    data.footage.piece = Flicks::from_millis(piece_s * 1_000);
    data.footage.search = Flicks::from_millis((piece_s * 1_000 / 8).min(15_000));
    Engine::open(
        &made.dir,
        providers,
        ff,
        data,
        RunnerParts {
            caps: Caps::default(),
            ledger: Arc::new(MemoryLedger::default()),
            pause: Arc::new(TokioPause),
            redactor: Redactor::default(),
        },
    )
    .unwrap()
}

fn heard(made: &Made) -> Vec<WordCue> {
    let store = ProjectStore::open(&made.dir).unwrap();
    let asset = store.footage_file("talk.mp4").unwrap().0;
    store
        .transcript(&asset)
        .unwrap()
        .expect("words were kept")
        .0
}

#[tokio::test]
async fn pieces_joined_back_give_the_same_words_as_one_long_run_on_three_minutes() {
    let total = 185_000;
    // One run over the whole video.
    let whole = project(total);
    let report = engine(&whole, 1_200)
        .transcribe_footage(None)
        .await
        .unwrap();
    assert_eq!(whole.ears.calls.load(Ordering::SeqCst), 1);
    assert_eq!(report.videos.len(), 1);
    assert_eq!(report.videos[0].pieces, 1);
    let one = heard(&whole);

    // The same video heard in pieces of about a minute.
    let pieces = project(total);
    let report = engine(&pieces, 60).transcribe_footage(None).await.unwrap();
    assert_eq!(report.videos[0].pieces, 3);
    assert_eq!(pieces.ears.calls.load(Ordering::SeqCst), 3);
    let lengths = pieces.ears.lengths_ms.lock().unwrap().clone();
    assert_eq!(
        lengths.iter().sum::<i64>(),
        report.videos[0].length.to_millis()
    );
    assert!(
        lengths.iter().all(|l| (50_000..=75_000).contains(l)),
        "{lengths:?}"
    );
    let joined = heard(&pieces);

    // Every beep that was put in is heard, once, where it is.
    let wanted = beeps(total);
    assert_eq!(one.len(), wanted.len());
    assert_eq!(joined.len(), wanted.len());
    for ((a, b), (start, length)) in one.iter().zip(&joined).zip(&wanted) {
        for cue in [a, b] {
            assert!(
                (cue.start.to_millis() - start).abs() <= 30,
                "{cue:?} against {start}"
            );
            assert!(
                (cue.end.to_millis() - (start + length)).abs() <= 30,
                "{cue:?} against {}",
                start + length
            );
        }
        assert!(
            (a.start.to_millis() - b.start.to_millis()).abs() <= 3,
            "{a:?} {b:?}"
        );
        assert!(
            (a.end.to_millis() - b.end.to_millis()).abs() <= 3,
            "{a:?} {b:?}"
        );
    }
    assert_eq!(report.videos[0].words, wanted.len());
}

#[tokio::test]
async fn hearing_again_reuses_what_was_heard_and_a_silent_video_is_said_to_be_silent() {
    let made = project(20_000);
    let first = engine(&made, 120).transcribe_footage(None).await.unwrap();
    assert_eq!((first.made, first.reused), (1, 0));
    let again = engine(&made, 120).transcribe_footage(None).await.unwrap();
    assert_eq!((again.made, again.reused), (0, 1));
    assert_eq!(made.ears.calls.load(Ordering::SeqCst), 1);
    assert_eq!(again.videos[0].words, first.videos[0].words);

    // A second video with no sound track at all.
    let ff = ffmpeg();
    let silent = made.video.with_file_name("silent.mp4");
    let done = ff
        .command()
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90:rate=5:duration=3",
        ])
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-f",
            "mp4",
        ])
        .arg(&silent)
        .output()
        .unwrap();
    assert!(done.status.success());
    let mut store = ProjectStore::open(&made.dir).unwrap();
    import_footage(&mut store, &ff, &silent, &roomy).unwrap();
    drop(store);
    let report = engine(&made, 120).transcribe_footage(None).await.unwrap();
    let quiet = report
        .videos
        .iter()
        .find(|v| v.name == "silent.mp4")
        .unwrap();
    assert_eq!(quiet.words, 0);
    assert!(
        quiet.note.as_deref().unwrap().contains("no sound"),
        "{:?}",
        quiet.note
    );
    assert_eq!(
        made.ears.calls.load(Ordering::SeqCst),
        1,
        "nothing was sent for it"
    );
}

#[tokio::test]
async fn a_clips_captions_are_the_words_heard_inside_it() {
    let made = project(20_000);
    engine(&made, 120).transcribe_footage(None).await.unwrap();
    // One scene: the clip from 5 s to 11 s.
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    spec.front.schema_version = "1.1.0".to_string();
    spec.front.scenes.truncate(1);
    let scene = &mut spec.front.scenes[0];
    scene.narration = String::new();
    scene.data_callout = None;
    scene.duration_sec = 6.0;
    scene.footage = Some(FootageSpec {
        file: "talk.mp4".to_string(),
        in_sec: 5.0,
        out_sec: 11.0,
        reframe: Vec::new(),
    });
    fs::write(made.dir.join("video.spec.md"), spec.to_markdown()).unwrap();

    let mut reports = engine(&made, 120)
        .render(&["draft-360".to_string()], &Cancel::new())
        .await
        .unwrap();
    let report = reports.remove(0);
    assert!(report.passed(), "{:#?}", report.checks);
    let inside = beeps(20_000)
        .into_iter()
        .filter(|(start, length)| (5_000..11_000).contains(&(start + length / 2)))
        .count();
    assert!(inside >= 4, "the test needs several words in the clip");
    let srt = fs::read_to_string(&report.srt).unwrap();
    assert_eq!(srt.matches("beep").count(), inside, "{srt}");
    assert!(srt.contains("00:00:0"), "{srt}");
}
