//! The Home screen's side of the door (E11): the projects in a folder, their thumbnails, and
//! making a project from an idea. Through the real `topslate` program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use topslate_api::{Answer, Api, ApiError, IdeaProblem};

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_topslate"))
}

fn api() -> Api {
    Api::new(studio())
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &root().join("tools/ffmpeg/out/bin").to_string_lossy(),
        )
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

/// A project named `name` in `folder`, made by the real program from the prototype spec, whose files
/// were last changed `age` seconds ago.
fn project(folder: &Path, name: &str, age: u64) -> PathBuf {
    let spec = folder.join(format!("{name}.video.spec.md"));
    fs::write(&spec, SPEC.replace("Why Solid-State Batteries", name)).unwrap();
    let dir = folder.join(format!("{name}.topslate"));
    let made = Command::new(studio())
        .arg("new")
        .arg(&dir)
        .arg("--spec")
        .arg(&spec)
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .status()
        .unwrap();
    assert!(made.success());
    let then = SystemTime::now() - Duration::from_secs(age);
    for file in ["video.spec.md", "project.db"] {
        fs::File::options()
            .write(true)
            .open(dir.join(file))
            .unwrap()
            .set_modified(then)
            .unwrap();
    }
    dir
}

#[test]
fn the_projects_in_a_folder_are_listed_newest_first_with_what_a_card_needs() {
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "Oldest", 3_000);
    project(tmp.path(), "Newest", 10);
    project(tmp.path(), "Middle", 500);
    // Things that are not projects are left out, not an error.
    fs::create_dir(tmp.path().join("notes")).unwrap();
    fs::write(tmp.path().join("readme.txt"), "x").unwrap();
    let cards = api().projects(tmp.path()).unwrap();
    let titles: Vec<&str> = cards.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(
        titles[0].contains("Newest")
            && titles[1].contains("Middle")
            && titles[2].contains("Oldest"),
        "{titles:?}"
    );
    let first = &cards[0];
    assert_eq!(first.scenes, 4);
    assert_eq!(first.millis, 24_500);
    assert!(!first.rendered && first.thumbnail.is_none() && first.problem.is_none());
    assert!(first.dir.ends_with("Newest.topslate"));
    assert!(cards[0].modified_secs > cards[2].modified_secs);
}

#[test]
fn a_project_that_cannot_be_read_is_listed_with_a_sentence_and_does_not_stop_the_rest() {
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), "Fine", 10);
    let broken = project(tmp.path(), "Broken", 20);
    fs::write(broken.join("project.db"), b"this is not a database").unwrap();
    let cards = api().projects(tmp.path()).unwrap();
    assert_eq!(cards.len(), 2);
    let bad = cards
        .iter()
        .find(|c| c.dir.ends_with("Broken.topslate"))
        .unwrap();
    let why = bad.problem.as_deref().expect("a problem is said");
    assert!(why.ends_with('.') && !why.contains("panicked"), "{why}");
    assert!(
        cards
            .iter()
            .any(|c| c.dir.ends_with("Fine.topslate") && c.problem.is_none())
    );
}

#[test]
fn a_finished_video_gives_the_card_a_picture_made_from_it_and_kept_in_the_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let spec = tmp.path().join("clip.video.spec.md");
    fs::write(
        &spec,
        include_str!("../../../spec/examples/minimal.video.spec.md"),
    )
    .unwrap();
    let args = [
        spec.to_string_lossy().into_owned(),
        "--stand-in".into(),
        "--preset".into(),
        "draft-360".into(),
    ];
    assert!(matches!(
        api.run("run", &args, None).unwrap(),
        Answer::Done(_)
    ));
    let cards = api.projects(tmp.path()).unwrap();
    assert_eq!(cards.len(), 1);
    let card = &cards[0];
    assert!(card.rendered, "{card:?}");
    let picture = card.thumbnail.as_ref().expect("a picture");
    assert!(picture.starts_with(card.dir.join("cache")), "{picture:?}");
    let bytes = fs::read(picture).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "a PNG");
    assert!(bytes.len() > 500);
    // Clearing the cache removes it, and the list makes it again: it can always be made again.
    api.clear_cache(&card.dir).unwrap();
    assert!(!picture.exists());
    assert!(
        api.projects(tmp.path()).unwrap()[0]
            .thumbnail
            .as_ref()
            .unwrap()
            .exists()
    );
}

#[test]
fn an_idea_becomes_a_project_with_its_script_for_free_and_a_name_that_is_never_taken_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let one = api
        .create_from_idea(tmp.path(), "A tea stall at dawn")
        .unwrap();
    assert!(one.dir.is_dir() && one.dir.starts_with(tmp.path()));
    assert!(
        one.dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("a-tea-stall-at-dawn")
    );
    let view = api.project(&one.dir).unwrap();
    assert_eq!(view.title, "A tea stall at dawn");
    assert!(!view.scenes.is_empty(), "no script was written");
    // Nothing is made until the person asks: the card says so, and offers no Studio yet.
    let card = &api.projects(tmp.path()).unwrap()[0];
    assert!(!card.made, "{card:?}");
    assert_eq!(one.spent, topslate_core::Micros::ZERO);
    // The person's own words come back, for the screen to say, not the folder's name.
    assert_eq!(one.title, "A tea stall at dawn");
    // The same idea again makes another project, never the same folder.
    let two = api
        .create_from_idea(tmp.path(), "A tea stall at dawn")
        .unwrap();
    assert_ne!(one.dir, two.dir);
    // Hindi and Marathi ideas keep their words exactly, and still get a folder.
    let hindi = api
        .create_from_idea(tmp.path(), "सुबह की चाय की दुकान")
        .unwrap();
    assert_eq!(api.project(&hindi.dir).unwrap().title, "सुबह की चाय की दुकान");
    assert!(hindi.dir.is_dir());
    // Its folder is named in its own words, not `project`.
    let name = hindi
        .dir
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(name.starts_with("सुबह-की-चाय"), "{name}");
}

#[test]
fn the_free_script_is_made_from_the_persons_own_words_one_scene_a_sentence() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_from_idea(
            tmp.path(),
            "A tea stall at dawn: how a small shop holds a neighbourhood together",
        )
        .unwrap();
    let view = api.project(&made.dir).unwrap();
    let titles: Vec<&str> = view.scenes.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["A tea stall at dawn", "How a small shop holds a"]);
    let script = fs::read_to_string(made.dir.join("video.spec.md")).unwrap();
    assert!(
        script.contains("How a small shop holds a neighbourhood together"),
        "{script}"
    );
    assert!(
        !script.contains("stand-in"),
        "a test stand-in wrote this script:\n{script}"
    );
}

#[test]
fn an_empty_idea_is_refused_in_a_sentence_and_nothing_is_made() {
    let tmp = tempfile::tempdir().unwrap();
    for idea in ["", "   ", "\n\t"] {
        let refused = api().create_from_idea(tmp.path(), idea);
        assert!(
            matches!(&refused, Err(ApiError::BadIdea(IdeaProblem::Empty))),
            "{refused:?}"
        );
    }
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}

#[test]
fn a_project_from_an_idea_can_be_made_into_a_free_video_that_passes_its_checks() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let created = api
        .create_from_idea(tmp.path(), "A tea stall at dawn")
        .unwrap();
    let made = api.make_free_video(&created.dir).unwrap();
    assert!(made.passed, "the output checks failed");
    assert_eq!(made.spent, topslate_core::Micros::ZERO);
    assert!(
        made.video.is_file() && made.video.is_absolute(),
        "{:?}",
        made.video
    );
    let card = &api.projects(tmp.path()).unwrap()[0];
    assert!(card.rendered && card.thumbnail.is_some(), "{card:?}");
    assert!(card.made, "{card:?}");
    // The video is written in the preset `data/home.toml` names.
    let preset = topslate_data::load().unwrap().home.free_video_preset;
    assert!(
        made.video.to_string_lossy().contains(&preset),
        "{:?}",
        made.video
    );
}

#[test]
fn a_picture_is_handed_to_the_window_as_a_data_address() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("p.png");
    fs::write(&file, b"\x89PNG\r\n\x1a\nxyz").unwrap();
    let url = Api::picture_data_url(&file).unwrap();
    assert!(url.starts_with("data:image/png;base64,"), "{url}");
    assert!(Api::picture_data_url(&tmp.path().join("missing.png")).is_none());
}

#[test]
fn a_problem_says_which_scene_it_is_in_so_the_studio_can_show_it_there() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    let made = api
        .create_from_idea(tmp.path(), "Chai is made at dawn. The stall opens at six.")
        .unwrap();
    api.make_free_video(&made.dir).unwrap();
    assert!(
        api.project(&made.dir)
            .unwrap()
            .problems
            .iter()
            .all(|p| !p.blocking),
        "a fresh free video has nothing blocking"
    );
    // The words of scene 2 change by hand after its voice was made.
    let file = made.dir.join("video.spec.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("The stall opens at six.", "The stall opens at five."),
    )
    .unwrap();
    api.take_in_spec(&made.dir).unwrap();
    let problems = api.project(&made.dir).unwrap().problems;
    let stale = problems
        .iter()
        .find(|p| p.blocking)
        .unwrap_or_else(|| panic!("{problems:?}"));
    assert_eq!(stale.scene.as_deref(), Some("scene_02"), "{problems:?}");
    assert!(!stale.message.is_empty());
}
