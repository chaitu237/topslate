//! First run, keys, health and storage (E6a), through the real program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use topslate_api::{Api, ApiError, KeyProvider, KeyState};
use topslate_core::Micros;
use topslate_secrets::{MemoryStore, SecretStore};

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
/// Looks like a Gemini key: 39 characters, no spaces.
const GOOD_KEY: &str = "AIzaSyD-0123456789abcdefghijklmnopqrstu";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `topslate` program, built by cargo for this package's tests.
fn studio() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_topslate"))
}

/// A sidecars folder of this test run's own. `topslate doctor` starts each sidecar, and starting the
/// Indic voice writes its script there, never into the person's `~/Library/Application Support/...`.
fn own_sidecars() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

fn api() -> Api {
    Api::new(studio())
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &root().join("tools/ffmpeg/out/bin").to_string_lossy(),
        )
        .with_env("TOPSLATE_SIDECARS_DIR", &own_sidecars().to_string_lossy())
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

/// An api whose keys go to a memory store the test can look into.
fn api_with_keys() -> (Api, Arc<MemoryStore>) {
    let store = Arc::new(MemoryStore::default());
    (api().with_secrets(store.clone()), store)
}

fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("v.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let dir = tmp.path().join("p.topslate");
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
    (tmp, dir)
}

/// Every file below `dir` whose bytes contain `needle`.
fn files_containing(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_containing(&path, needle));
        } else if fs::read(&path)
            .is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle.as_bytes()))
        {
            found.push(path);
        }
    }
    found
}

#[test]
fn a_key_typed_in_is_stored_and_is_in_no_file_no_message_and_no_debug_text() {
    let (tmp, dir) = project();
    let (api, store) = api_with_keys();
    assert_eq!(
        api.key_state(KeyProvider::Gemini).unwrap(),
        KeyState::NotStored
    );
    api.set_key(KeyProvider::Gemini, GOOD_KEY).unwrap();
    assert_eq!(
        api.key_state(KeyProvider::Gemini).unwrap(),
        KeyState::Stored
    );
    let kept = store
        .get(topslate_providers::gemini::KEY_NAME)
        .unwrap()
        .unwrap();
    assert_eq!(kept.expose(), GOOD_KEY, "it is kept as typed");
    // Use the door for other things, then look everywhere a key could leak to.
    api.run("status", &[dir.to_string_lossy().into_owned()], None)
        .unwrap();
    let _ = api.health().unwrap();
    assert!(
        files_containing(tmp.path(), GOOD_KEY).is_empty(),
        "the key is in a file"
    );
    for text in [format!("{api:?}"), format!("{:?}", api.health().unwrap())] {
        assert!(!text.contains(GOOD_KEY), "{text}");
    }
}

#[test]
fn text_that_cannot_be_a_key_is_refused_in_a_sentence_that_does_not_repeat_it() {
    let (api, store) = api_with_keys();
    for typed in [
        "",
        "   ",
        "has spaces inside it so it is not a key",
        "abc12345",
        "line\nbreak-in-a-key-0123456789abcdefghijk",
    ] {
        let refused = api.set_key(KeyProvider::Gemini, typed);
        let Err(ApiError::BadKey(sentence)) = refused else {
            panic!("{typed:?} was not refused: {refused:?}");
        };
        assert!(
            !sentence.is_empty() && sentence.ends_with('.'),
            "{sentence}"
        );
        if typed.trim().len() > 3 {
            assert!(
                !sentence.contains(typed.trim()),
                "the sentence repeats the key: {sentence}"
            );
        }
    }
    assert!(
        store
            .get(topslate_providers::gemini::KEY_NAME)
            .unwrap()
            .is_none(),
        "something was stored"
    );
}

#[test]
fn a_stored_key_can_be_removed() {
    let (api, _) = api_with_keys();
    api.set_key(KeyProvider::Gemini, GOOD_KEY).unwrap();
    api.remove_key(KeyProvider::Gemini).unwrap();
    assert_eq!(
        api.key_state(KeyProvider::Gemini).unwrap(),
        KeyState::NotStored
    );
    // Removing what is not there is not an error.
    api.remove_key(KeyProvider::Gemini).unwrap();
}

#[test]
fn with_the_keychain_switched_off_nothing_is_stored_and_it_says_why() {
    let api = api(); // TOPSLATE_KEYCHAIN=off, and no store given
    let refused = api.set_key(KeyProvider::Gemini, GOOD_KEY);
    assert!(
        matches!(&refused, Err(ApiError::Store(why)) if why.contains("switched off")),
        "{refused:?}"
    );
    assert_eq!(
        api.key_state(KeyProvider::Gemini).unwrap(),
        KeyState::NotStored
    );
}

#[test]
fn health_says_each_check_in_words_and_the_stand_ins_are_fine_without_a_key() {
    let api = api();
    let health = api.health().unwrap();
    let ids: Vec<&str> = health.checks.iter().map(|c| c.id.as_str()).collect();
    for wanted in [
        "data_files",
        "fonts",
        "media_helper",
        "sidecar:stand-in-voice",
        "sidecar:stand-in-recogniser",
    ] {
        assert!(ids.contains(&wanted), "{wanted} is missing from {ids:?}");
    }
    for check in &health.checks {
        assert!(!check.detail.is_empty(), "{} says nothing", check.id);
        if check.id.starts_with("sidecar:stand-in")
            || ["data_files", "fonts", "media_helper"].contains(&check.id.as_str())
        {
            assert!(check.ok, "{}: {}", check.id, check.detail);
        }
    }
}

#[test]
fn clearing_the_cache_removes_only_what_can_be_made_again() {
    let (_tmp, dir) = project();
    let api = api();
    fs::create_dir_all(dir.join("cache/segments")).unwrap();
    fs::create_dir_all(dir.join("cache/work")).unwrap();
    fs::write(dir.join("cache/segments/a.mp4"), vec![1_u8; 1_000]).unwrap();
    fs::write(dir.join("cache/work/mix.f32"), vec![2_u8; 500]).unwrap();
    let spec = fs::read(dir.join("video.spec.md")).unwrap();
    let before = api.disk(&dir).unwrap();
    let freed = api.clear_cache(&dir).unwrap();
    assert_eq!(freed, 1_500);
    let after = api.disk(&dir).unwrap();
    assert_eq!(after.cache_bytes, 0);
    assert_eq!(before.project_bytes - after.project_bytes, 1_500);
    // The script, the database and the media are the person's and stay.
    assert_eq!(fs::read(dir.join("video.spec.md")).unwrap(), spec);
    assert!(dir.join("project.db").exists());
    assert!(api.project(&dir).is_ok());
}

#[test]
fn first_run_with_no_key_reaches_a_finished_video_that_passes_its_checks_and_spends_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api();
    assert_eq!(
        api.key_state(KeyProvider::Gemini).unwrap(),
        KeyState::NotStored
    );
    let first = api.first_video(tmp.path()).unwrap();
    assert!(first.passed, "the output checks failed");
    assert_eq!(first.spent, Micros::ZERO);
    assert!(
        first.video.is_absolute() && first.video.is_file(),
        "{:?}",
        first.video
    );
    assert!(fs::metadata(&first.video).unwrap().len() > 10_000);
    assert!(first.video.extension().is_some_and(|e| e == "mp4"));
}

#[test]
fn the_caps_are_shown_and_the_door_will_not_raise_them() {
    let (_tmp, dir) = project();
    let api = api();
    let caps = api.caps();
    assert_eq!(
        (caps.project, caps.day),
        (Micros(2_000_000), Micros(5_000_000))
    );
    for flag in ["--project-cap", "--day-cap"] {
        let args = [
            dir.to_string_lossy().into_owned(),
            "--stand-in".into(),
            flag.into(),
            "100".into(),
        ];
        let refused = api.run("generate", &args, None);
        assert!(
            matches!(&refused, Err(ApiError::Refused { rule, .. }) if *rule == "limits-are-the-persons"),
            "{flag}: {refused:?}"
        );
    }
}

#[test]
fn the_first_run_is_remembered_in_a_file_and_only_after_it_is_marked_done() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api().with_data_dir(tmp.path().join("app"));
    assert!(!api.first_run_done(), "a new app has not run before");
    api.mark_first_run_done().unwrap();
    assert!(api.first_run_done());
    // A second api over the same folder sees it: the state is in the file, not in the object.
    assert!(
        Api::new(studio())
            .with_data_dir(tmp.path().join("app"))
            .first_run_done()
    );
    assert!(
        !Api::new(studio())
            .with_data_dir(tmp.path().join("other"))
            .first_run_done()
    );
    // Marking twice is fine.
    api.mark_first_run_done().unwrap();
}

#[test]
fn the_free_space_of_this_mac_is_read_even_before_the_apps_folder_exists() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api().with_data_dir(tmp.path().join("not/made/yet"));
    assert!(api.free_bytes().unwrap() > 1_000_000);
}

#[test]
fn the_key_is_asked_for_once_and_never_again() {
    let tmp = tempfile::tempdir().unwrap();
    // A fresh app with no key: the welcome is shown.
    let (api, _) = api_with_keys();
    let api = api.with_data_dir(tmp.path().join("one"));
    assert!(api.needs_welcome());
    // Once the first run is over it is not shown again, with a key or without one.
    api.mark_first_run_done().unwrap();
    assert!(!api.needs_welcome());

    // A key that is already kept (a new app folder, a reinstall) means no asking, and the note is made.
    let (api, _) = api_with_keys();
    let api = api.with_data_dir(tmp.path().join("two"));
    api.set_key(KeyProvider::Gemini, GOOD_KEY).unwrap();
    assert!(!api.needs_welcome());
    assert!(api.first_run_done(), "the note was not written");

    // Removing the key later does not bring the welcome back: it was asked for once.
    api.remove_key(KeyProvider::Gemini).unwrap();
    assert!(!api.needs_welcome());
}

/// A key store that keeps whoever asks waiting: what the Keychain does while a permission dialog is
/// open and nobody has answered it.
struct WaitingStore;

impl SecretStore for WaitingStore {
    fn get(
        &self,
        _: &str,
    ) -> Result<Option<topslate_secrets::Secret>, topslate_secrets::SecretError> {
        std::thread::sleep(std::time::Duration::from_secs(8));
        Ok(None)
    }
    fn set(
        &self,
        _: &str,
        _: topslate_secrets::Secret,
    ) -> Result<(), topslate_secrets::SecretError> {
        Ok(())
    }
    fn delete(&self, _: &str) -> Result<(), topslate_secrets::SecretError> {
        Ok(())
    }
}

#[test]
fn a_keychain_that_is_waiting_for_an_answer_does_not_hold_up_the_health_checks() {
    // The health checks are about the program, not about keys: they must come back at once even when
    // macOS is asking whether this app may read the Keychain and nobody has answered yet.
    let api = api().with_secrets(Arc::new(WaitingStore));
    let started = std::time::Instant::now();
    let health = api.health().unwrap();
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
    assert!(health.checks.iter().any(|c| c.id == "fonts"));
}

#[test]
fn the_health_list_says_nothing_about_keys_or_the_provider() {
    // Health runs with the Keychain off, so a "no key is stored" line would be false. Keys have
    // their own section; the health list is about the program.
    let health = api().health().unwrap();
    assert!(
        health.checks.iter().all(|c| c.id != "models"),
        "{:?}",
        health.checks
    );
    assert!(
        health
            .checks
            .iter()
            .all(|c| !c.detail.contains("no key is stored")),
        "{:?}",
        health.checks
    );
}

#[test]
fn the_health_checks_never_touch_the_keychain_even_when_it_is_on() {
    // The program is started for the health checks with the Keychain switched off, whatever the
    // door's own setting, so `topslate doctor` cannot raise a permission prompt.
    let store = Arc::new(MemoryStore::default());
    store
        .set(
            topslate_providers::gemini::KEY_NAME,
            topslate_secrets::Secret::new(GOOD_KEY.to_string()),
        )
        .unwrap();
    let api = Api::new(studio())
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &root().join("tools/ffmpeg/out/bin").to_string_lossy(),
        )
        .with_env("TOPSLATE_SIDECARS_DIR", &own_sidecars().to_string_lossy())
        .with_secrets(store);
    let health = api.health().unwrap();
    assert!(!health.checks.is_empty());
    assert!(!format!("{health:?}").contains(GOOD_KEY));
}
