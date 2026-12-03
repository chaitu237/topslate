//! Create: idea to video (E15), through the door and the real program, with stand-ins so nothing is
//! spent. The choices on Home (shape, who writes the script, the voice's language, what makes the
//! pictures and voices) reach the project; a priced step waits for a yes of its price; progress is
//! reported while the video is made.

use std::path::{Path, PathBuf};

use topslate_api::{
    Api, CreateChoices, GenModel, Progress, Shape, StepAnswer, VideoAnswer, VideoChoices,
};
use topslate_core::Micros;
use topslate_media::{Ffmpeg, Limits};

fn helper_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

fn api() -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env("TOPSLATE_FFMPEG_DIR", &helper_dir().to_string_lossy())
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

fn free_video(language: Option<&str>, voice: Option<&str>) -> VideoChoices {
    VideoChoices {
        maker: GenModel::StandIn,
        language: language.map(str::to_string),
        voice: voice.map(str::to_string),
    }
}

#[test]
fn a_vertical_project_makes_a_vertical_video_and_progress_is_said_while_it_is_made() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_project(
            tmp.path(),
            "Chai is made at dawn. The stall opens at six.",
            &CreateChoices {
                shape: Shape::Vertical,
            },
        )
        .unwrap();
    let mut seen = Vec::new();
    let answer = api
        .make_video(&made.dir, &free_video(None, None), None, |p| seen.push(p))
        .unwrap();
    let VideoAnswer::Made(video) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(video.spent, Micros::ZERO);
    let probe = Ffmpeg::at(&helper_dir(), Limits::default())
        .unwrap()
        .probe(&video.video)
        .unwrap();
    let (w, h) = (probe.width.unwrap(), probe.height.unwrap());
    assert!(h > w, "a vertical video: {w}x{h}");
    assert!(
        seen.iter().any(
            |p| matches!(p, Progress::Rendering { done, total } if done == total && *total > 0)
        ),
        "{seen:?}"
    );
    assert!(
        seen.iter()
            .any(|p| matches!(p, Progress::Made { count } if *count > 0)),
        "{seen:?}"
    );
}

#[test]
fn the_language_and_the_voice_chosen_reach_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_project(
            tmp.path(),
            "Chai is made at dawn.",
            &CreateChoices::default(),
        )
        .unwrap();
    api.make_video(
        &made.dir,
        &free_video(Some("hi"), Some("Puck")),
        None,
        |_| {},
    )
    .unwrap();
    let store = topslate_store::ProjectStore::open(&made.dir).unwrap();
    let options = topslate_pipeline::remembered_options_in(&store)
        .unwrap()
        .unwrap();
    assert_eq!(options.language.as_deref(), Some("hi"));
    assert_eq!(options.voice, "Puck");
}

#[test]
fn the_ai_writer_comes_back_as_a_price_and_writes_after_a_yes_of_it() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_project(
            tmp.path(),
            "Chai is made at dawn.",
            &CreateChoices::default(),
        )
        .unwrap();
    let before = std::fs::read_to_string(made.dir.join("video.spec.md")).unwrap();
    let StepAnswer::NeedsYes { estimate } = api
        .write_script(&made.dir, GenModel::PricedStandIn, None)
        .unwrap()
    else {
        panic!("a priced writer must ask first");
    };
    assert!(estimate > Micros::ZERO);
    assert_eq!(
        std::fs::read_to_string(made.dir.join("video.spec.md")).unwrap(),
        before,
        "nothing was written without the yes"
    );
    let StepAnswer::Done { spent } = api
        .write_script(&made.dir, GenModel::PricedStandIn, Some(estimate))
        .unwrap()
    else {
        panic!("with the yes it writes");
    };
    assert!(spent <= estimate, "never more than the price shown");
}

#[test]
fn a_priced_video_comes_back_as_a_price_and_makes_nothing_without_a_yes() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_project(
            tmp.path(),
            "Chai is made at dawn.",
            &CreateChoices::default(),
        )
        .unwrap();
    let priced = VideoChoices {
        maker: GenModel::PricedStandIn,
        language: None,
        voice: None,
    };
    let answer = api.make_video(&made.dir, &priced, None, |_| {}).unwrap();
    assert!(
        matches!(answer, VideoAnswer::NeedsYes { estimate } if estimate > Micros::ZERO),
        "{answer:?}"
    );
    assert!(
        api.history(&made.dir).unwrap().is_empty(),
        "nothing was made"
    );
}
