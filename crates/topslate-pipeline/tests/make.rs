//! One free-standing generation (`topslate make`, the Generate screen): a picture, a voice or a music
//! track from the person's own words, through the same job runner and spend check as the rest.

use std::path::PathBuf;
use std::sync::Arc;

use topslate_core::{Aspect, Micros};
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::{Ffmpeg, MediaKind};
use topslate_pipeline::{Engine, OneOff, PipelineError, RunnerParts};
use topslate_providers::{ImageSize, Providers, fake};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

struct Project {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

fn project() -> Project {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("chai.topslate");
    let spec =
        VideoSpec::from_brief("Chai", "chai", "Chai is made at dawn.", "proj_make_test").unwrap();
    drop(ProjectStore::create(&dir, &spec).unwrap());
    Project { _tmp: tmp, dir }
}

fn engine(p: &Project, providers: Providers, caps: Caps) -> Engine {
    Engine::open(
        &p.dir,
        providers,
        Ffmpeg::locate().unwrap(),
        topslate_data::load().unwrap(),
        RunnerParts {
            caps,
            ledger: Arc::new(MemoryLedger::default()),
            pause: Arc::new(TokioPause),
            redactor: Redactor::default(),
        },
    )
    .unwrap()
}

fn picture(prompt: &str) -> OneOff {
    OneOff::Picture {
        prompt: prompt.into(),
        aspect: Aspect::Landscape,
        size: ImageSize::K1,
    }
}

#[tokio::test]
async fn a_picture_a_voice_and_music_are_made_and_kept_in_the_project() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let e = engine(&p, fake::providers(&ffmpeg), Caps::default());
    let cases = [
        (
            picture("A clay cup of chai on a wooden counter"),
            MediaKind::Still,
        ),
        (
            OneOff::Voice {
                text: "Chai is made at dawn.".into(),
                voice: "Kore".into(),
                language: None,
            },
            MediaKind::Audio,
        ),
        (
            OneOff::Music {
                prompt: "Warm morning tabla".into(),
            },
            MediaKind::Audio,
        ),
    ];
    for (what, kind) in cases {
        let made = e.make(&what).await.unwrap();
        assert!(made.file.is_file(), "{:?}", made.file);
        assert_eq!(ffmpeg.probe(&made.file).unwrap().kind, kind);
        assert_eq!(made.spent, Micros::ZERO, "the free stand-ins cost nothing");
        assert!(!made.reused);
    }
    // Each one is a job of the project, so it is in its history and its spending.
    let store = ProjectStore::open(&p.dir).unwrap();
    assert_eq!(store.jobs().unwrap().len(), 3);
}

#[tokio::test]
async fn the_price_shown_first_is_the_price_the_job_records_and_making_it_again_is_free() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let prices = topslate_data::load().unwrap().gemini;
    let e = engine(&p, fake::priced(&ffmpeg, &prices), Caps::default());
    let what = picture("A clay cup of chai on a wooden counter");
    let price = e.make_price(&what).unwrap();
    assert!(
        price > Micros::ZERO,
        "the priced stand-ins show a real price"
    );
    let made = e.make(&what).await.unwrap();
    assert_eq!(made.spent, price);
    let jobs = ProjectStore::open(&p.dir).unwrap().jobs().unwrap();
    assert_eq!(jobs[0].estimated, price);
    // The same request again reuses the file and costs nothing; the price says so first.
    assert_eq!(e.make_price(&what).unwrap(), Micros::ZERO);
    let again = e.make(&what).await.unwrap();
    assert!(again.reused);
    assert_eq!(again.file, made.file);
}

#[tokio::test]
async fn a_price_over_a_limit_is_refused_and_nothing_is_made() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let prices = topslate_data::load().unwrap().gemini;
    let tiny = Caps {
        project: Micros(1),
        day: Micros(1),
    };
    let e = engine(&p, fake::priced(&ffmpeg, &prices), tiny);
    let refused = e.make(&picture("A clay cup")).await;
    assert!(
        matches!(refused, Err(PipelineError::NeedsApproval { .. })),
        "{refused:?}"
    );
    assert!(
        ProjectStore::open(&p.dir)
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn nothing_to_make_from_is_refused_in_words() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let e = engine(&p, fake::providers(&ffmpeg), Caps::default());
    let refused = e.make(&picture("   ")).await;
    assert!(
        matches!(refused, Err(PipelineError::Refused(_))),
        "{refused:?}"
    );
}

fn frame(dir: &std::path::Path, name: &str) -> PathBuf {
    sized_frame(dir, name, 320, 180)
}

fn sized_frame(dir: &std::path::Path, name: &str, w: u32, h: u32) -> PathBuf {
    let file = dir.join(name);
    Ffmpeg::locate().unwrap().test_picture(&file, w, h).unwrap();
    file
}

#[tokio::test]
async fn a_video_is_made_from_two_frames_slowly_and_kept_in_the_project() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let e = engine(&p, fake::providers(&ffmpeg), Caps::default());
    let inputs = tempfile::tempdir().unwrap();
    let what = OneOff::Video {
        prompt: "Steam rising from a cup".into(),
        first_frame: Some(frame(inputs.path(), "a.png")),
        // A different picture, so the project keeps two frames (the same picture is kept once).
        last_frame: Some(sized_frame(inputs.path(), "b.png", 256, 144)),
        duration_seconds: 5,
        aspect: Aspect::Landscape,
    };
    let made = e.make(&what).await.unwrap();
    assert_eq!(made.kind, "video");
    assert_eq!(ffmpeg.probe(&made.file).unwrap().kind, MediaKind::Video);
    assert!(made.file.starts_with(&p.dir), "kept inside the project");
    let store = ProjectStore::open(&p.dir).unwrap();
    let job = store.jobs().unwrap().pop().unwrap();
    assert_eq!(job.kind, "video");
    assert!(job.remote_id.is_some(), "the provider's id was kept");
    // The frames were copied into the project, so the job never depends on files elsewhere.
    assert!(store.assets().unwrap().len() >= 3);
}

#[tokio::test]
async fn a_slow_job_stopped_after_its_start_is_finished_by_the_next_engine() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let jobs = std::env::temp_dir().join("studio-stand-in-jobs");
    // A first program whose provider is slow enough that it is stopped while waiting.
    let mut slow = fake::providers(&ffmpeg);
    slow.media = Some(std::sync::Arc::new(fake::StandInMedia::new(
        ffmpeg.clone(),
        jobs,
        1_000,
    )));
    let first = std::sync::Arc::new(engine(&p, slow, Caps::default()));
    let running = {
        let first = first.clone();
        tokio::spawn(async move {
            first
                .make(&OneOff::Video {
                    prompt: "A cup".into(),
                    first_frame: None,
                    last_frame: None,
                    duration_seconds: 5,
                    aspect: Aspect::Landscape,
                })
                .await
        })
    };
    // Waits until the job is started at the provider, then stops the first program.
    let started = loop {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        let waiting = ProjectStore::open(&p.dir)
            .unwrap()
            .submitted_jobs()
            .unwrap();
        if let Some(job) = waiting.first() {
            break job.clone();
        }
    };
    running.abort();
    let _ = running.await;
    drop(first);

    // The next program finishes it, without starting it again.
    let next = engine(&p, fake::providers(&ffmpeg), Caps::default());
    let finished = next.resume_waiting().await.unwrap();
    assert_eq!(finished.len(), 1);
    assert_eq!(
        ffmpeg.probe(&finished[0].file).unwrap().kind,
        MediaKind::Video
    );
    let store = ProjectStore::open(&p.dir).unwrap();
    let job = store.job(&started.id).unwrap().unwrap();
    assert_eq!(job.state, topslate_store::JobState::Succeeded);
    assert_eq!(
        job.remote_id, started.remote_id,
        "the same job, not a new one"
    );
    assert_eq!(store.jobs().unwrap().len(), 1);
}

#[tokio::test]
async fn a_provider_that_makes_no_video_says_so() {
    let p = project();
    let ffmpeg = Ffmpeg::locate().unwrap();
    let mut none = fake::providers(&ffmpeg);
    none.media = None;
    let e = engine(&p, none, Caps::default());
    let refused = e
        .make(&OneOff::Upscale {
            media: frame(p.dir.parent().unwrap(), "x.png"),
        })
        .await;
    assert!(
        matches!(refused, Err(PipelineError::Refused(_))),
        "{refused:?}"
    );
}
