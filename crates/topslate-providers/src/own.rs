//! Pictures the creator supplies: a folder of images, one for each scene. Free, offline, and a
//! test that the capability traits are enough on their own: nothing else in the program knows
//! the difference between this and a provider that draws.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use topslate_core::Micros;

use crate::{
    CallRecord, Estimate, ImageGenerator, ImageRequest, ProviderError, Providers, SpeechRequest,
    SpeechSynthesizer,
};

/// The name a picture made this way carries in the project's records.
pub const PROVIDER: &str = "own-pictures";

/// What identifies a scene in the request the program sends: its text, in the wording of the
/// picture prompt, and its name in the spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneKey {
    pub id: String,
    pub title: String,
    pub narration: String,
    pub style: String,
    /// The scene plays a clip of the creator's own video, which brings its own picture and sound.
    pub footage: bool,
}

/// The kinds of file taken as pictures. The program that stores a picture checks it is one.
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// A scene as lower-case words joined by dashes: "Inside the cathode" is `inside-the-cathode`.
fn slug(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// The number a file name starts with, when the number is the whole first word: `03-hook` is 3,
/// `3` is 3, `3d-model` is none.
fn leading_number(stem: &str) -> Option<usize> {
    let digits = stem.chars().take_while(char::is_ascii_digit).count();
    let (number, rest) = stem.split_at(digits);
    let whole = rest.is_empty() || rest.starts_with(['-', '_', ' ']);
    if digits == 0 || !whole {
        return None;
    }
    number.parse().ok()
}

struct Picture {
    /// The file name as it is on disk.
    name: String,
    path: PathBuf,
}

/// The images in `folder` (no sub-folders), sorted by name.
fn pictures_in(folder: &Path) -> Result<Vec<Picture>, ProviderError> {
    files_in(folder, &EXTENSIONS, "pictures")
}

/// The files in `folder` (no sub-folders) with one of these endings, sorted by name. `what` names
/// the folder in an error ("pictures", "voices").
fn files_in(folder: &Path, endings: &[&str], what: &str) -> Result<Vec<Picture>, ProviderError> {
    let bad = |why: String| {
        ProviderError::BadRequest(format!("the {what} folder `{}`: {why}", folder.display()))
    };
    let entries = std::fs::read_dir(folder).map_err(|e| bad(format!("it cannot be read ({e})")))?;
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| bad(e.to_string()))?.path();
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        if path.is_file() && endings.contains(&extension.as_str()) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            found.push(Picture { name, path });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// The files that are meant for scene number `place` (counting from 1).
fn files_for<'a>(scene: &SceneKey, place: usize, pictures: &'a [Picture]) -> Vec<&'a Picture> {
    let (id, title) = (scene.id.to_lowercase(), slug(&scene.title));
    pictures
        .iter()
        .filter(|picture| {
            let stem = Path::new(&picture.name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_lowercase();
            stem == id
                || (!title.is_empty() && stem == title)
                || leading_number(&stem) == Some(place)
        })
        .collect()
}

struct Own {
    model: String,
    /// Each scene with the file chosen for it.
    scenes: Vec<(SceneKey, PathBuf)>,
}

impl Own {
    fn scene_for(&self, prompt: &str) -> Option<&PathBuf> {
        let mentions = |text: &str| text.trim().is_empty() || prompt.contains(text.trim());
        let mut chosen = self
            .scenes
            .iter()
            .filter(|(scene, _)| {
                mentions(&scene.title) && mentions(&scene.narration) && mentions(&scene.style)
            })
            .map(|(_, path)| path);
        let first = chosen.next()?;
        // Two scenes whose words are the same make the same request; they cannot be told apart.
        chosen.all(|other| other == first).then_some(first)
    }
}

#[async_trait]
impl ImageGenerator for Own {
    fn estimate(&self, _request: &ImageRequest) -> Estimate {
        Estimate {
            cost: Micros::ZERO,
            seconds: 0,
        }
    }

    async fn run(&self, request: &ImageRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        let first_line = request
            .prompt
            .lines()
            .find(|line| line.contains("This scene:"))
            .unwrap_or(&request.prompt)
            .to_string();
        let path = self.scene_for(&request.prompt).ok_or_else(|| {
            ProviderError::Rejected(format!(
                "no scene given to the pictures provider matches this request ({first_line})"
            ))
        })?;
        tokio::fs::copy(path, out).await.map_err(|e| {
            ProviderError::BadResponse(format!("`{}` could not be copied: {e}", path.display()))
        })?;
        Ok(CallRecord {
            provider: PROVIDER.to_string(),
            model: self.model.clone(),
            cost: Micros::ZERO,
            elapsed_ms: 0,
            prompt_version: request.prompt_version.clone(),
        })
    }
}

/// `base`, with the pictures taken from `folder` instead of drawn. Every scene must have exactly
/// one picture there (a footage scene none: it plays its clip), or nothing is changed and the error says which. A scene's picture is the
/// image whose name (without its ending) is the scene's id, or its title in lower case with dashes,
/// or that begins with the scene's place in the video as a number (`2`, `02-hook`).
///
/// The model name carries a digest of the images, so a picture that is replaced is a different
/// request and nothing made from the old one is reused.
pub fn own_pictures(
    base: Providers,
    folder: &Path,
    scenes: &[SceneKey],
) -> Result<Providers, ProviderError> {
    let pictures = pictures_in(folder)?;
    let held = || {
        if pictures.is_empty() {
            "it holds no .png, .jpg, .jpeg or .webp files".to_string()
        } else {
            format!(
                "it holds: {}",
                pictures
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    };
    let mut chosen = Vec::new();
    let mut problems = Vec::new();
    for (index, scene) in scenes.iter().enumerate() {
        // A scene that plays the creator's own clip shows that clip, not a picture.
        if scene.footage {
            continue;
        }
        match files_for(scene, index + 1, &pictures).as_slice() {
            [one] => chosen.push((scene.clone(), one.path.clone())),
            [] => problems.push(format!(
                "scene `{}` has no picture (name one `{}`, `{}` or `{}-...`)",
                scene.id,
                scene.id,
                slug(&scene.title),
                index + 1
            )),
            many => problems.push(format!(
                "scene `{}` has {} pictures ({}); keep one",
                scene.id,
                many.len(),
                many.iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
    if !problems.is_empty() {
        return Err(ProviderError::BadRequest(format!(
            "the pictures folder `{}` does not fit the script: {}; {}",
            folder.display(),
            problems.join("; "),
            held()
        )));
    }
    let mut digest = Sha256::new();
    for (scene, path) in &chosen {
        let bytes = std::fs::read(path).map_err(|e| {
            ProviderError::BadRequest(format!("`{}` cannot be read: {e}", path.display()))
        })?;
        digest.update(scene.id.as_bytes());
        digest.update(Sha256::digest(&bytes));
    }
    let short: String = digest
        .finalize()
        .iter()
        .take(4)
        .map(|b| format!("{b:02x}"))
        .collect();
    let model = format!("{PROVIDER}-{short}");
    let mut providers = base;
    providers.models.image = model.clone();
    providers.image = Arc::new(Own {
        model,
        scenes: chosen,
    });
    Ok(providers)
}

/// The name a voice supplied this way carries in the project's records.
pub const VOICE_PROVIDER: &str = "own-voices";

/// `base`, with the voices taken from `folder` instead of made: one recording for each scene that
/// has narration and is not footage, named like a scene's picture (its id, its title in lower case with dashes, or its
/// place as a number), as `.wav`, `.mp3`, `.m4a` or `.aac`. Every such scene must have exactly one,
/// or nothing is changed and the error says which. The model name carries a digest of the
/// recordings, so a recording that is replaced is a different request.
pub fn own_voices(
    base: Providers,
    folder: &Path,
    scenes: &[SceneKey],
) -> Result<Providers, ProviderError> {
    let recordings = files_in(folder, &VOICE_ENDINGS, "voices")?;
    let held = || {
        if recordings.is_empty() {
            "it holds no .wav, .mp3, .m4a or .aac files".to_string()
        } else {
            format!(
                "it holds: {}",
                recordings
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    };
    let mut chosen = Vec::new();
    let mut problems = Vec::new();
    for (index, scene) in scenes.iter().enumerate() {
        // A scene nobody speaks in needs no recording, nor one that plays the creator's own clip
        // with its own sound (its line is shown, not spoken).
        if scene.narration.trim().is_empty() || scene.footage {
            continue;
        }
        match files_for(scene, index + 1, &recordings).as_slice() {
            [one] => chosen.push((scene.clone(), one.path.clone())),
            [] => problems.push(format!(
                "scene `{}` has no recording (name one `{}`, `{}` or `{}-...`)",
                scene.id,
                scene.id,
                slug(&scene.title),
                index + 1
            )),
            many => problems.push(format!(
                "scene `{}` has {} recordings ({})",
                scene.id,
                many.len(),
                many.iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
    if !problems.is_empty() {
        return Err(ProviderError::BadRequest(format!(
            "the voices folder `{}` does not fit the script: {}; {}",
            folder.display(),
            problems.join("; "),
            held()
        )));
    }
    let mut digest = Sha256::new();
    for (scene, path) in &chosen {
        let bytes = std::fs::read(path).map_err(|e| {
            ProviderError::BadRequest(format!("`{}` cannot be read: {e}", path.display()))
        })?;
        digest.update(scene.id.as_bytes());
        digest.update(Sha256::digest(&bytes));
    }
    let short: String = digest
        .finalize()
        .iter()
        .take(4)
        .map(|b| format!("{b:02x}"))
        .collect();
    let model = format!("{VOICE_PROVIDER}-{short}");
    let mut providers = base;
    providers.models.speech = model.clone();
    providers.speech = Arc::new(OwnVoices {
        model,
        scenes: chosen,
    });
    Ok(providers)
}

/// The kinds of file taken as recordings. What stores a recording checks it is one.
const VOICE_ENDINGS: [&str; 4] = ["wav", "mp3", "m4a", "aac"];

struct OwnVoices {
    model: String,
    /// Each spoken scene with the recording chosen for it.
    scenes: Vec<(SceneKey, PathBuf)>,
}

#[async_trait]
impl SpeechSynthesizer for OwnVoices {
    fn estimate(&self, _request: &SpeechRequest) -> Estimate {
        Estimate {
            cost: Micros::ZERO,
            seconds: 0,
        }
    }

    async fn run(&self, request: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        // A request for a voice carries the scene's narration and nothing else to tell scenes apart.
        let said: Vec<&PathBuf> = self
            .scenes
            .iter()
            .filter(|(scene, _)| scene.narration.trim() == request.text.trim())
            .map(|(_, path)| path)
            .collect();
        let short: String = request.text.chars().take(60).collect();
        let path = match said.as_slice() {
            [] => {
                return Err(ProviderError::Rejected(format!(
                    "no scene given to the voices provider says this ({short})"
                )));
            }
            [first, rest @ ..] if rest.iter().all(|other| other == first) => *first,
            _ => {
                return Err(ProviderError::Rejected(format!(
                    "two scenes say the same words ({short}) and have different recordings, so they cannot be told apart; change one scene's words a little, or use one recording for both"
                )));
            }
        };
        tokio::fs::copy(path, out).await.map_err(|e| {
            ProviderError::BadResponse(format!("`{}` could not be copied: {e}", path.display()))
        })?;
        Ok(CallRecord {
            provider: VOICE_PROVIDER.to_string(),
            model: self.model.clone(),
            cost: Micros::ZERO,
            elapsed_ms: 0,
            prompt_version: request.prompt_version.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use topslate_core::Aspect;
    use topslate_media::Ffmpeg;

    use super::*;
    use crate::{ImageRequest, ImageSize, fake};

    fn ffmpeg() -> Ffmpeg {
        Ffmpeg::locate()
            .unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
    }

    fn scenes() -> Vec<SceneKey> {
        [
            (
                "hook",
                "Why batteries die",
                "A phone at one percent.",
                "documentary",
            ),
            (
                "cathode",
                "Inside the cathode",
                "Lithium ions move.",
                "macro",
            ),
            (
                "future",
                "What comes next",
                "Solid state cells.",
                "documentary",
            ),
        ]
        .into_iter()
        .map(|(id, title, narration, style)| SceneKey {
            id: id.into(),
            title: title.into(),
            narration: narration.into(),
            style: style.into(),
            footage: false,
        })
        .collect()
    }

    /// The wording the program sends for a scene (the real template is in `data/prompts`).
    fn request(scene: &SceneKey) -> ImageRequest {
        ImageRequest {
            prompt: format!(
                "The video's argument: x\nThis scene: {}\nWhat the narrator says over this picture: {}\nVisual style: {}.\n",
                scene.title, scene.narration, scene.style
            ),
            aspect: Aspect::Landscape,
            size: ImageSize::K1,
            prompt_version: "image.v2".into(),
        }
    }

    /// A real picture, different for each seed, made by the stand-in.
    async fn picture(seed: &str) -> Vec<u8> {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("p.png");
        let base = fake::providers(&ffmpeg());
        let mut request = request(&scenes()[0]);
        request.prompt.push_str(seed);
        base.image.run(&request, &out).await.unwrap();
        fs::read(out).unwrap()
    }

    async fn folder(names: &[&str]) -> (tempfile::TempDir, Vec<Vec<u8>>) {
        let dir = tempfile::tempdir().unwrap();
        let mut contents = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let bytes = picture(&format!("seed {i}")).await;
            fs::write(dir.path().join(name), &bytes).unwrap();
            contents.push(bytes);
        }
        (dir, contents)
    }

    #[tokio::test]
    async fn each_scene_gets_the_file_named_by_its_id_its_title_or_its_place() {
        // Scene 1 by id, scene 2 by the title in lower case with dashes, scene 3 by its number.
        let (dir, files) = folder(&["HOOK.PNG", "inside-the-cathode.png", "03-anything.png"]).await;
        let providers = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes()).unwrap();
        assert!(
            providers.models.image.starts_with("own-pictures"),
            "{}",
            providers.models.image
        );
        for (scene, expected) in scenes().iter().zip(&files) {
            let out = dir.path().join("out.png");
            let request = request(scene);
            let estimate = providers.image.estimate(&request);
            assert_eq!((estimate.cost.0, estimate.seconds), (0, 0));
            let record = providers.image.run(&request, &out).await.unwrap();
            assert_eq!(&fs::read(&out).unwrap(), expected, "{}", scene.id);
            assert_eq!(record.cost.0, 0);
            assert_eq!(record.provider, PROVIDER);
            assert_eq!(record.model, providers.models.image);
        }
    }

    #[tokio::test]
    async fn the_other_capabilities_are_the_base_providers_own() {
        let base = fake::providers(&ffmpeg());
        let (dir, _) = folder(&["hook.png", "cathode.png", "future.png"]).await;
        let providers = own_pictures(base.clone(), dir.path(), &scenes()).unwrap();
        assert_eq!(providers.name, base.name);
        assert_eq!(providers.models.speech, base.models.speech);
        assert_eq!(providers.models.text, base.models.text);
    }

    #[tokio::test]
    async fn a_scene_without_a_picture_or_with_two_is_refused_before_anything_runs() {
        let (dir, _) = folder(&["hook.png", "cathode.png", "notes.txt"]).await;
        let error = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes())
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains("future") && error.contains("hook.png") && error.contains("cathode.png"),
            "names the scene with nothing and what the folder holds: {error}"
        );

        let (dir, _) = folder(&["hook.png", "1.png", "cathode.png", "future.png"]).await;
        let error = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes())
            .err()
            .unwrap()
            .to_string();
        assert!(
            error.contains("hook") && error.contains("hook.png") && error.contains("1.png"),
            "names the scene with two and both files: {error}"
        );

        let missing = tempfile::tempdir().unwrap().path().join("nowhere");
        let error = own_pictures(fake::providers(&ffmpeg()), &missing, &scenes())
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("nowhere"), "{error}");
    }

    #[tokio::test]
    async fn a_footage_scene_needs_no_picture_and_its_place_still_counts() {
        // The second scene plays the creator's own clip; the third is named by its place.
        let mut scenes = scenes();
        scenes[1].footage = true;
        let (dir, _) = folder(&["hook.png", "3-future.png"]).await;
        let providers = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes)
            .unwrap_or_else(|e| panic!("a footage scene asked for a picture: {e}"));
        let out = dir.path().join("out.png");
        providers
            .image
            .run(&request(&scenes[2]), &out)
            .await
            .unwrap();
        assert_eq!(
            fs::read(&out).unwrap(),
            fs::read(dir.path().join("3-future.png")).unwrap()
        );
    }

    #[tokio::test]
    async fn changing_a_picture_changes_the_model_so_that_nothing_old_is_reused() {
        let (dir, _) = folder(&["hook.png", "cathode.png", "future.png"]).await;
        let first = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes()).unwrap();
        let again = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes()).unwrap();
        assert_eq!(first.models.image, again.models.image);
        fs::write(dir.path().join("cathode.png"), picture("another").await).unwrap();
        let changed = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes()).unwrap();
        assert_ne!(first.models.image, changed.models.image);
    }

    #[tokio::test]
    async fn a_request_for_a_scene_the_program_was_not_told_about_is_refused() {
        let (dir, _) = folder(&["hook.png", "cathode.png", "future.png"]).await;
        let providers = own_pictures(fake::providers(&ffmpeg()), dir.path(), &scenes()).unwrap();
        let stranger = SceneKey {
            id: "x".into(),
            title: "Something else".into(),
            narration: "Not in the list.".into(),
            style: "documentary".into(),
            footage: false,
        };
        let out = dir.path().join("out.png");
        let error = providers
            .image
            .run(&request(&stranger), &out)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("Something else"), "{error}");
        assert!(!out.exists());
    }
}
