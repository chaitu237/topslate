//! The Export panel's side of the door (E18): the sizes a project can be written in, writing them
//! through the program's own `topslate render`, and handing the cut to another editor through
//! `topslate export-timeline`. With the free stand-ins, so nothing is called and nothing is spent.

use std::path::{Path, PathBuf};
use std::process::Command;

use topslate_api::{Api, ApiError};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ffmpeg_dir() -> String {
    root()
        .join("tools/ffmpeg/out/bin")
        .to_string_lossy()
        .into_owned()
}

fn api(tmp: &Path) -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env("TOPSLATE_FFMPEG_DIR", &ffmpeg_dir())
        .with_env("TOPSLATE_KEYCHAIN", "off")
        .with_ledger_file(tmp.join("spend.json"))
}

fn program(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_topslate"));
    command
        .args(args)
        .env("TOPSLATE_FFMPEG_DIR", ffmpeg_dir())
        .env("TOPSLATE_KEYCHAIN", "off");
    command
}

const IDEA: &str = "Chai is made at dawn. The stall opens at six. Who comes first?";

/// A project with its free pictures and voices made, ready to be written out.
fn made_project(api: &Api, root: &Path) -> PathBuf {
    let dir = api
        .create_project(root, IDEA, &Default::default())
        .unwrap()
        .dir;
    let out = program(&["generate", &dir.to_string_lossy(), "--stand-in"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

fn program_render(dir: &Path, size: &str) -> serde_json::Value {
    let out = program(&["--json", "render", &dir.to_string_lossy(), "--preset", size])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn every_size_is_offered_once_with_the_projects_own_shape_first_and_what_each_platform_publishes() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());
    let choices = api.export_choices(&dir).unwrap();

    let data = topslate_data::load().unwrap();
    let mut names: Vec<&str> = choices.iter().map(|c| c.name.as_str()).collect();
    names.sort();
    let mut expected: Vec<&str> = data.presets.iter().map(|p| p.name.as_str()).collect();
    expected.sort();
    assert_eq!(names, expected, "every preset, once");

    // The idea makes a wide project: the wide sizes come before the tall ones.
    let first_tall = choices.iter().position(|c| c.vertical).unwrap();
    assert!(
        choices[..first_tall]
            .iter()
            .all(|c| c.own_shape && !c.vertical)
    );
    assert!(
        choices[first_tall..]
            .iter()
            .all(|c| !c.own_shape && c.vertical)
    );

    let sharechat = choices
        .iter()
        .find(|c| c.name == "sharechat-vertical")
        .unwrap();
    assert_eq!(sharechat.max_bytes, Some(50_000_000));
    assert!(
        sharechat
            .source
            .as_deref()
            .unwrap_or("")
            .contains("ShareChat")
    );
    let wide = choices.iter().find(|c| c.name == "landscape-1080").unwrap();
    assert_eq!((wide.width, wide.height), (1920, 1080));
}

#[test]
fn an_export_through_the_door_gives_the_command_lines_checks_and_the_same_caption_files() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());

    let by_hand = program_render(&dir, "draft-360");
    let render = &by_hand["renders"][0];
    let srt = PathBuf::from(render["srt"].as_str().unwrap());
    let vtt = PathBuf::from(render["vtt"].as_str().unwrap());
    let (srt_by_hand, vtt_by_hand) = (std::fs::read(&srt).unwrap(), std::fs::read(&vtt).unwrap());

    let mut seen = 0;
    let written = api
        .export(&dir, &["draft-360".to_string()], false, |_| seen += 1)
        .unwrap();
    assert_eq!(written.len(), 1);
    let one = &written[0];
    assert_eq!(one.size, "draft-360");
    assert!(one.passed);
    assert!(one.video.is_file());
    assert_eq!(one.bytes, std::fs::metadata(&one.video).unwrap().len());
    assert!(seen > 0, "progress is told as it goes");

    let checks: Vec<(String, String, bool)> = render["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_string(),
                c["detail"].as_str().unwrap().to_string(),
                c["passed"].as_bool().unwrap(),
            )
        })
        .collect();
    let through_door: Vec<(String, String, bool)> = one
        .checks
        .iter()
        .map(|c| (c.name.clone(), c.detail.clone(), c.passed))
        .collect();
    assert_eq!(through_door, checks, "the same checks, said the same way");

    // The door gives paths as the system resolves them (`/private/var/...` for `/var/...` on a Mac).
    let real = |p: &Path| std::fs::canonicalize(p).unwrap();
    let captions: Vec<PathBuf> = one.captions.iter().map(|p| real(p)).collect();
    assert_eq!(captions, vec![real(&srt), real(&vtt)]);
    assert_eq!(std::fs::read(&srt).unwrap(), srt_by_hand);
    assert_eq!(std::fs::read(&vtt).unwrap(), vtt_by_hand);
}

#[test]
fn two_sizes_at_once_each_with_its_own_checks_and_sharechats_file_limit_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());
    let written = api
        .export(
            &dir,
            &["draft-360".to_string(), "sharechat-vertical".to_string()],
            false,
            |_| {},
        )
        .unwrap();
    let sizes: Vec<&str> = written.iter().map(|w| w.size.as_str()).collect();
    assert_eq!(sizes, ["draft-360", "sharechat-vertical"]);
    assert!(written.iter().all(|w| w.passed && w.video.is_file()));
    let sharechat = &written[1];
    let limit = sharechat
        .checks
        .iter()
        .find(|c| c.name == "file size")
        .expect("the platform's file limit is checked");
    assert!(
        limit.passed && limit.detail.contains("50000000"),
        "{limit:?}"
    );
}

#[test]
fn an_unknown_size_is_refused_in_words_and_nothing_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());
    match api.export(&dir, &["nosuch".to_string()], false, |_| {}) {
        Err(ApiError::Store(sentence)) => {
            assert!(
                sentence.contains("nosuch") && sentence.contains("landscape-1080"),
                "{sentence}"
            )
        }
        other => panic!("{other:?}"),
    }
    match api.export(&dir, &[], false, |_| {}) {
        Err(ApiError::Store(sentence)) => assert!(sentence.contains("size"), "{sentence}"),
        other => panic!("{other:?}"),
    }
    let renders = dir.join("renders");
    let videos = std::fs::read_dir(&renders).map(|d| d.count()).unwrap_or(0);
    assert_eq!(videos, 0, "nothing written in {}", renders.display());
}

#[test]
fn copying_asked_for_where_it_cannot_be_done_says_why_and_the_video_is_still_made() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());
    let written = api
        .export(&dir, &["draft-360".to_string()], true, |_| {})
        .unwrap();
    let one = &written[0];
    assert!(!one.copied);
    assert!(one.video.is_file() && one.passed);
    assert!(!one.not_copied.is_empty());
    assert!(
        one.not_copied
            .iter()
            .any(|r| r.contains("made, not footage")),
        "{:?}",
        one.not_copied
    );
    // Without asking, there is nothing to explain.
    let plain = api
        .export(&dir, &["draft-360".to_string()], false, |_| {})
        .unwrap();
    assert!(plain[0].not_copied.is_empty());
}

#[test]
fn a_project_with_nothing_made_is_refused_with_the_programs_own_sentence() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = api
        .create_project(tmp.path(), IDEA, &Default::default())
        .unwrap()
        .dir;
    match api.export(&dir, &["draft-360".to_string()], false, |_| {}) {
        Err(ApiError::Store(sentence)) => {
            assert!(sentence.contains("cannot be rendered yet"), "{sentence}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_hand_off_writes_the_command_lines_otio_and_never_replaces_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = made_project(&api, tmp.path());

    // The OTIO names the pieces it writes beside it after its own file name, so the two are written
    // under the same name, in two folders.
    let (hand_dir, door_dir) = (tmp.path().join("by-hand"), tmp.path().join("door"));
    std::fs::create_dir_all(&hand_dir).unwrap();
    std::fs::create_dir_all(&door_dir).unwrap();
    let by_hand = hand_dir.join("cut.otio");
    let out = program(&[
        "export-timeline",
        &dir.to_string_lossy(),
        "--otio",
        &by_hand.to_string_lossy(),
    ])
    .output()
    .unwrap();
    assert!(out.status.success());

    let through_door = door_dir.join("cut.otio");
    let written = api.hand_off(&dir, Some(&through_door), None).unwrap();
    assert_eq!(written, vec![through_door.clone()]);
    assert_eq!(
        std::fs::read(&through_door).unwrap(),
        std::fs::read(&by_hand).unwrap(),
        "the same file, byte for byte"
    );

    let before = std::fs::read(&through_door).unwrap();
    match api.hand_off(&dir, Some(&through_door), None) {
        Err(ApiError::Store(sentence)) => {
            assert!(sentence.contains("already exists"), "{sentence}")
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        std::fs::read(&through_door).unwrap(),
        before,
        "not replaced"
    );

    // An EDL lists footage only; this project's scenes are made, and the program says so.
    match api.hand_off(&dir, None, Some(&tmp.path().join("cut.edl"))) {
        Err(ApiError::Store(sentence)) => assert!(sentence.contains("EDL"), "{sentence}"),
        other => panic!("{other:?}"),
    }
}
