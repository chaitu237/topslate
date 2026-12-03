//! The placeholders for the slow kinds of making (F4): video, image edit, lip sync and upscale. Each
//! is started, waited for over a set number of checks, and collected, and each makes a real file the
//! media helper accepts as the kind it should be. Nothing is sent anywhere.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use topslate_core::{Aspect, Flicks};
use topslate_data::catalog::Capability;
use topslate_media::{Ffmpeg, MediaKind};
use topslate_providers::fake::StandInMedia;
use topslate_providers::{MediaMaker, MediaRequest, Poll};

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap()
}

fn picture(dir: &Path, name: &str) -> PathBuf {
    let file = dir.join(name);
    ffmpeg().test_picture(&file, 320, 180).unwrap();
    file
}

fn request(capability: Capability, prompt: &str, inputs: &[(&str, &Path)]) -> MediaRequest {
    MediaRequest {
        capability,
        prompt: prompt.into(),
        inputs: inputs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_path_buf()))
            .collect(),
        choices: BTreeMap::new(),
        aspect: Aspect::Landscape,
    }
}

/// Starts `req`, checks until it is ready (counting the checks), and collects it.
async fn make(maker: &StandInMedia, req: &MediaRequest, out: &Path) -> (String, u32) {
    let remote = maker.submit(req).await.unwrap();
    let mut checks = 0;
    loop {
        checks += 1;
        match maker.poll(&remote).await.unwrap() {
            Poll::Waiting => continue,
            Poll::Ready => break,
            Poll::Failed(why) => panic!("{why}"),
        }
    }
    maker.fetch(&remote, out).await.unwrap();
    (remote, checks)
}

#[tokio::test]
async fn a_video_is_made_from_its_first_and_last_frame_after_three_checks() {
    let tmp = tempfile::tempdir().unwrap();
    let first = picture(tmp.path(), "first.png");
    let last = picture(tmp.path(), "last.png");
    let maker = StandInMedia::new(ffmpeg(), tmp.path().join("jobs"), 3);
    let req = request(
        Capability::Video,
        "Steam rising from a cup",
        &[("first_frame", &first), ("last_frame", &last)],
    );
    let out = tmp.path().join("made.mp4");
    let (remote, checks) = make(&maker, &req, &out).await;
    assert_eq!(checks, 3);
    let probe = ffmpeg().probe(&out).unwrap();
    assert_eq!(probe.kind, MediaKind::Video);
    assert!(
        probe.duration.unwrap() >= Flicks::from_millis(4_500),
        "{probe:?}"
    );
    // What the placeholder was given is what was asked: the prompt and both frames.
    let got = maker.received(&remote).unwrap();
    assert_eq!(got.prompt, "Steam rising from a cup");
    assert_eq!(got.inputs.get("first_frame"), Some(&first));
    assert_eq!(got.inputs.get("last_frame"), Some(&last));
}

#[tokio::test]
async fn an_edited_picture_a_lip_synced_video_and_an_upscaled_picture_are_real_files() {
    let tmp = tempfile::tempdir().unwrap();
    let pic = picture(tmp.path(), "pic.png");
    let maker = StandInMedia::new(ffmpeg(), tmp.path().join("jobs"), 1);

    let edited = tmp.path().join("edited.png");
    make(
        &maker,
        &request(Capability::ImageEdit, "Warmer light", &[("picture", &pic)]),
        &edited,
    )
    .await;
    assert_eq!(ffmpeg().probe(&edited).unwrap().kind, MediaKind::Still);

    let bigger = tmp.path().join("bigger.png");
    make(
        &maker,
        &request(Capability::Upscale, "", &[("picture", &pic)]),
        &bigger,
    )
    .await;
    let probe = ffmpeg().probe(&bigger).unwrap();
    assert_eq!((probe.width, probe.height), (Some(640), Some(360)));

    let clip = tmp.path().join("clip.mp4");
    make(&maker, &request(Capability::Video, "A cup", &[]), &clip).await;
    let sound = tmp.path().join("voice.wav");
    ffmpeg()
        .test_tone(&sound, Flicks::from_millis(3_000), 440)
        .unwrap();
    let synced = tmp.path().join("synced.mp4");
    make(
        &maker,
        &request(
            Capability::Lipsync,
            "",
            &[("video", &clip), ("sound", &sound)],
        ),
        &synced,
    )
    .await;
    let streams = ffmpeg().streams(&synced).unwrap();
    assert!(streams.len() >= 2, "a picture and a sound: {streams:?}");
}

#[tokio::test]
async fn the_checks_count_survives_a_new_placeholder_as_after_the_program_stopped() {
    let tmp = tempfile::tempdir().unwrap();
    let jobs = tmp.path().join("jobs");
    let first = StandInMedia::new(ffmpeg(), jobs.clone(), 3);
    let remote = first
        .submit(&request(Capability::Video, "A cup", &[]))
        .await
        .unwrap();
    assert_eq!(first.poll(&remote).await.unwrap(), Poll::Waiting);
    drop(first);
    let again = StandInMedia::new(ffmpeg(), jobs, 3);
    assert_eq!(again.poll(&remote).await.unwrap(), Poll::Waiting);
    assert_eq!(again.poll(&remote).await.unwrap(), Poll::Ready);
}

#[tokio::test]
async fn a_placeholder_told_to_fail_says_so_when_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let maker = StandInMedia::new(ffmpeg(), tmp.path().join("jobs"), 2).failing();
    let remote = maker
        .submit(&request(Capability::Video, "A cup", &[]))
        .await
        .unwrap();
    assert_eq!(maker.poll(&remote).await.unwrap(), Poll::Waiting);
    assert!(matches!(
        maker.poll(&remote).await.unwrap(),
        Poll::Failed(_)
    ));
}
