//! Voices the creator recorded: a folder with one recording for each scene. The provider only
//! chooses and copies; whether a file really is a recording is checked by what stores it.

use std::fs;
use std::path::{Path, PathBuf};

use topslate_core::Micros;
use topslate_media::Ffmpeg;
use topslate_providers::own::{SceneKey, VOICE_PROVIDER, own_voices};
use topslate_providers::{ProviderError, Providers, SpeechRequest, fake};

fn base() -> Providers {
    let ffmpeg = Ffmpeg::locate()
        .unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"));
    fake::providers(&ffmpeg)
}

fn scenes() -> Vec<SceneKey> {
    [
        ("hook", "Why batteries die", "एक फ़ोन एक प्रतिशत पर।"),
        ("cathode", "Inside the cathode", "Lithium ions move."),
        ("title-card", "Title card", ""),
        ("future", "What comes next", "Solid state cells."),
    ]
    .into_iter()
    .map(|(id, title, narration)| SceneKey {
        id: id.into(),
        title: title.into(),
        narration: narration.into(),
        style: "documentary".into(),
        footage: false,
    })
    .collect()
}

fn say(text: &str) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice: "Kore".into(),
        language: Some("hi".into()),
        prompt_version: "speech.v1".into(),
    }
}

fn folder(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("voices");
    fs::create_dir_all(&dir).unwrap();
    for (name, content) in files {
        fs::write(dir.join(name), content).unwrap();
    }
    (tmp, dir)
}

fn refused(folder: &Path) -> String {
    match own_voices(base(), folder, &scenes()) {
        Err(e) => {
            assert!(matches!(e, ProviderError::BadRequest(_)), "{e}");
            e.to_string()
        }
        Ok(_) => panic!("the folder was accepted"),
    }
}

#[tokio::test]
async fn each_scene_gets_its_own_recording_for_nothing_by_id_title_or_number() {
    // By id, by the title in lower case with dashes, and by its place (the fourth scene).
    let (tmp, dir) = folder(&[
        ("hook.wav", "recording of the hook"),
        ("Inside-The-Cathode.MP3", "recording of the cathode"),
        ("04-ending.m4a", "recording of the ending"),
        ("notes.txt", "not a recording"),
    ]);
    let providers = own_voices(base(), &dir, &scenes()).unwrap();
    assert!(
        providers.models.speech.starts_with("own-voices-"),
        "{}",
        providers.models.speech
    );
    // Nothing else is replaced.
    assert_eq!(providers.models.image, base().models.image);

    for (text, expected) in [
        ("एक फ़ोन एक प्रतिशत पर।", "recording of the hook"),
        ("Lithium ions move.", "recording of the cathode"),
        ("Solid state cells.", "recording of the ending"),
    ] {
        let request = say(text);
        let estimate = providers.speech.estimate(&request);
        assert_eq!((estimate.cost, estimate.seconds), (Micros::ZERO, 0));
        let out = tmp.path().join("out");
        let record = providers.speech.run(&request, &out).await.unwrap();
        assert_eq!(fs::read_to_string(&out).unwrap(), expected);
        assert_eq!(record.cost, Micros::ZERO);
        assert_eq!(record.provider, VOICE_PROVIDER);
        assert_eq!(record.model, providers.models.speech);
        assert_eq!(record.prompt_version, "speech.v1");
    }
    // The recordings themselves are untouched.
    assert_eq!(
        fs::read_to_string(dir.join("hook.wav")).unwrap(),
        "recording of the hook"
    );
}

#[tokio::test]
async fn words_that_are_no_scenes_narration_are_refused_and_nothing_is_written() {
    let (tmp, dir) = folder(&[("1.wav", "a"), ("2.wav", "b"), ("4.wav", "c")]);
    let providers = own_voices(base(), &dir, &scenes()).unwrap();
    let out = tmp.path().join("out");
    let error = providers
        .speech
        .run(&say("Words nobody recorded."), &out)
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::Rejected(_)), "{error}");
    assert!(
        error.to_string().contains("Words nobody recorded"),
        "{error}"
    );
    assert!(!error.retryable());
    assert!(!out.exists());
}

#[test]
fn a_folder_that_does_not_give_every_spoken_scene_one_recording_is_refused() {
    // The scene with no narration needs none; the others each need exactly one.
    let (_t, dir) = folder(&[("hook.wav", "a"), ("cathode.wav", "b")]);
    let said = refused(&dir);
    assert!(
        said.contains("future") && said.contains("no recording"),
        "{said}"
    );
    assert!(!said.contains("title-card"), "{said}");
    assert!(
        said.contains("hook.wav"),
        "what the folder holds is listed: {said}"
    );

    let (_t, dir) = folder(&[
        ("hook.wav", "a"),
        ("1.mp3", "a again"),
        ("cathode.wav", "b"),
        ("future.wav", "c"),
    ]);
    let said = refused(&dir);
    assert!(
        said.contains("hook") && said.contains("2 recordings"),
        "{said}"
    );

    let (_t, dir) = folder(&[("readme.txt", "x")]);
    assert!(refused(&dir).contains("holds no"), "{}", refused(&dir));
    let (tmp, _) = folder(&[]);
    assert!(refused(&tmp.path().join("missing")).contains("cannot be read"));
}

#[test]
fn a_recording_that_is_replaced_is_a_different_voice() {
    let files = [
        ("hook.wav", "take one"),
        ("cathode.wav", "b"),
        ("future.wav", "c"),
    ];
    let (_t, dir) = folder(&files);
    let first = own_voices(base(), &dir, &scenes()).unwrap().models.speech;
    assert_eq!(
        first,
        own_voices(base(), &dir, &scenes()).unwrap().models.speech
    );
    fs::write(dir.join("hook.wav"), "take two").unwrap();
    let second = own_voices(base(), &dir, &scenes()).unwrap().models.speech;
    assert_ne!(first, second);
}

#[tokio::test]
async fn two_scenes_that_say_the_same_words_with_different_recordings_cannot_be_told_apart() {
    let mut twins = scenes();
    twins[3].narration = twins[1].narration.clone();
    let (tmp, dir) = folder(&[("hook.wav", "a"), ("cathode.wav", "b"), ("future.wav", "c")]);
    let providers = own_voices(base(), &dir, &twins).unwrap();
    let error = providers
        .speech
        .run(&say("Lithium ions move."), &tmp.path().join("out"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("same words"), "{error}");
}

#[tokio::test]
async fn a_footage_scene_needs_no_recording_even_with_a_line_and_its_place_still_counts() {
    // The cathode scene plays the creator's own clip; its line is shown, not spoken. The ending
    // is named by its place, the fourth.
    let mut scenes = scenes();
    scenes[1].footage = true;
    let (tmp, dir) = folder(&[("hook.wav", "a"), ("4.wav", "the ending")]);
    let providers = own_voices(base(), &dir, &scenes)
        .unwrap_or_else(|e| panic!("a footage scene asked for a recording: {e}"));
    let out = tmp.path().join("out");
    providers
        .speech
        .run(&say("Solid state cells."), &out)
        .await
        .unwrap();
    assert_eq!(fs::read_to_string(&out).unwrap(), "the ending");
}
