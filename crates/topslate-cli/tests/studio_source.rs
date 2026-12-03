//! Opening a real project in the preview (E16b): the frames, the sound and the timeline of a project
//! made by the real `topslate` program with the free stand-ins.

use std::path::{Path, PathBuf};

use topslate_api::Api;
use topslate_app::timeline::RowKind;
use topslate_app::{ProjectSource, ScriptOnDisk};
use topslate_media::{Ffmpeg, Limits};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ffmpeg_dir() -> PathBuf {
    root().join("tools/ffmpeg/out/bin")
}

fn api() -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env("TOPSLATE_FFMPEG_DIR", &ffmpeg_dir().to_string_lossy())
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

fn helper() -> Ffmpeg {
    Ffmpeg::at(&ffmpeg_dir(), Limits::default()).unwrap()
}

#[test]
fn a_made_project_opens_with_frames_sound_and_a_timeline() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_from_idea(tmp.path(), "A tea stall at dawn")
        .unwrap();
    api.make_free_video(&made.dir).unwrap();

    let source = ProjectSource::open(&made.dir, helper()).unwrap();
    assert!(source.frames() > 0);
    assert_eq!(source.fps(), 24);
    // The first and the last frame are drawn, and a frame past the end is the last one, not a panic.
    let first = source.frame(0).unwrap();
    assert_eq!(
        first.rgba.len(),
        (first.size.width * first.size.height * 4) as usize
    );
    source.frame(source.frames() - 1).unwrap();
    let beyond = source.frame(source.frames() + 500).unwrap();
    let further = source.frame(source.frames() + 5_000).unwrap();
    assert!(
        beyond.rgba == further.rgba,
        "past the end is always the same last picture"
    );
    // The sound is a real WAV of about the project's length.
    let wav = source.mix();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    let seconds = (wav.len() - 44) as f64 / (48_000.0 * 4.0);
    let wanted = source.timeline().millis as f64 / 1000.0;
    assert!(
        (seconds - wanted).abs() < 0.5,
        "sound {seconds} s, video {wanted} s"
    );
    // The timeline has scenes and a voice for each.
    let rows = source.timeline().rows;
    assert!(
        rows.iter()
            .any(|r| r.kind == RowKind::Scenes && !r.clips.is_empty())
    );
    assert!(
        rows.iter()
            .any(|r| r.kind == RowKind::Voice && !r.clips.is_empty())
    );
    assert_eq!(source.title(), "A tea stall at dawn");
}

#[test]
fn a_project_with_nothing_made_yet_says_so_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let made = api()
        .create_from_idea(tmp.path(), "A tea stall at dawn")
        .unwrap();
    // Only the script exists: no pictures, no voices.
    let Err(e) = ProjectSource::open(&made.dir, helper()) else {
        panic!("a project with nothing made should not open for preview");
    };
    let said = e.to_string();
    assert!(said.contains("not been made yet"), "{said}");
}

#[test]
fn a_folder_that_is_not_a_project_is_refused_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let Err(e) = ProjectSource::open(tmp.path(), helper()) else {
        panic!("a plain folder is not a project");
    };
    assert!(!e.to_string().is_empty());
}

#[test]
fn the_preview_gathers_the_same_media_as_the_export_captions_included() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_from_idea(tmp.path(), "Chai is made at dawn. The stall opens at six.")
        .unwrap();
    api.make_free_video(&made.dir).unwrap();
    let source = ProjectSource::open(&made.dir, helper()).unwrap();
    // The one function the export uses decides what the preview reads.
    let store = topslate_store::ProjectStore::open(&made.dir).unwrap();
    let media = store.media(store.project()).unwrap();
    assert_eq!(source.cues(), &media.cues);
    // The words heard in each voice are there, so the preview shows the same captions as the file.
    assert_eq!(media.cues.len(), 2, "{:?}", media.cues.keys());
    assert!(media.cues.values().all(|words| !words.is_empty()));
}

#[test]
fn a_script_file_changed_by_hand_is_reported_and_not_taken_in_by_looking() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_from_idea(tmp.path(), "Chai is made at dawn. The stall opens at six.")
        .unwrap();
    api.make_free_video(&made.dir).unwrap();
    let file = made.dir.join("video.spec.md");
    let before = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        before.replace("The stall opens at six.", "The stall opens at five."),
    )
    .unwrap();

    let source = ProjectSource::open(&made.dir, helper()).unwrap();
    assert_eq!(source.script(), &ScriptOnDisk::Changed);
    // Looking changed nothing: the project still has the old words, and the file the new ones.
    assert!(
        source.project().sequence.scenes[1]
            .narration
            .contains("six")
    );
    assert!(std::fs::read_to_string(&file).unwrap().contains("five"));

    // Taken in when asked, and then the preview agrees with the file.
    api.take_in_spec(&made.dir).unwrap();
    let source = ProjectSource::open(&made.dir, helper());
    match source {
        Ok(source) => {
            assert_eq!(source.script(), &ScriptOnDisk::Same);
            assert!(
                source.project().sequence.scenes[1]
                    .narration
                    .contains("five")
            );
        }
        // A changed line needs its voice made again; until then the project may have nothing to show.
        Err(e) => panic!("{e}"),
    }

    // A file with a mistake in it is reported with the reason.
    std::fs::write(&file, "this is not a script").unwrap();
    let source = ProjectSource::open(&made.dir, helper()).unwrap();
    assert!(matches!(source.script(), ScriptOnDisk::Invalid(why) if !why.is_empty()));
}
