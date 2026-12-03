//! A project, ready to be looked at: its frames, its sound and its timeline.
//!
//! One object is handed to the window and nothing in it changes, so a frame can be drawn from any
//! thread. Frames come from the same function the export uses (through [`Preview`]); the sound is the
//! export's own mix; pictures and footage are read from the project's files the way the export reads
//! them. Opening a project changes nothing in it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use topslate_core::{AssetHash, Flicks, Project, SceneId, WordCue};
use topslate_export::{FileAudio, FootageFrames};
use topslate_media::Ffmpeg;
use topslate_render::{
    CpuCompositor, FootageSource, Frame, PictureCache, PictureSource, RenderError, RenderInputs,
};
use topslate_store::{ProjectMedia, ProjectStore, SpecStatus};

use crate::preview::Preview;
use crate::sound::mix_wav;
use crate::timeline::{Timeline, timeline, with_words};

/// How much decoded picture memory the preview may hold.
const PICTURE_BUDGET: usize = 256 * 1024 * 1024;
/// The longest edge a picture is decoded at: a little above the preview's own size.
const PICTURE_EDGE: u32 = 1_600;

/// Why a project could not be opened for looking at, in words a person can read.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("That folder is not a project: {0}")]
    NotAProject(String),
    #[error(
        "The pictures and voices of this project have not been made yet. Make the video first."
    )]
    NotMadeYet,
    #[error("The project could not be read: {0}")]
    Store(String),
    #[error("The preview could not be set up: {0}")]
    Setup(String),
}

/// How the script file in the project folder compares with what the preview shows. Looking never
/// takes a changed file in: that is the person's step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptOnDisk {
    Same,
    /// The file was changed outside the app; the preview shows the project before that change.
    Changed,
    /// The file cannot be read as a script; the reason, in words.
    Invalid(String),
    Missing,
}

/// Everything a frame needs.
pub struct ProjectSource {
    title: String,
    project: Project,
    cues: BTreeMap<SceneId, Vec<WordCue>>,
    pictures: Box<dyn PictureSource>,
    footage: Box<dyn FootageSource>,
    compositor: CpuCompositor,
    mix: Vec<u8>,
    script: ScriptOnDisk,
}

impl ProjectSource {
    /// Puts a source together from parts the caller already has (the window's built-in sample uses
    /// this; a real project goes through [`open`](Self::open)).
    pub fn from_parts(
        title: String,
        project: Project,
        cues: BTreeMap<SceneId, Vec<WordCue>>,
        pictures: Box<dyn PictureSource>,
        footage: Box<dyn FootageSource>,
        compositor: CpuCompositor,
        mix: Vec<u8>,
    ) -> ProjectSource {
        ProjectSource {
            title,
            project,
            cues,
            pictures,
            footage,
            compositor,
            mix,
            script: ScriptOnDisk::Same,
        }
    }

    /// Opens the project in `dir`. A project whose script is written but whose pictures and voices
    /// are not yet made is refused in words, not shown as a blank.
    pub fn open(dir: &Path, ffmpeg: Ffmpeg) -> Result<ProjectSource, SourceError> {
        let store = ProjectStore::open(dir).map_err(|e| match e {
            topslate_store::StoreError::NotAProject(path) => {
                SourceError::NotAProject(path.display().to_string())
            }
            other => SourceError::Store(other.to_string()),
        })?;
        let project = store.project().clone();
        let made = project
            .sequence
            .scenes
            .iter()
            .any(|s| s.picture.is_some() || s.voice.is_some() || s.footage.is_some());
        if !made {
            return Err(SourceError::NotMadeYet);
        }

        // The export's own gathering (`ProjectStore::media`), so the preview reads the same files
        // and the same captions' words.
        let ProjectMedia { files, cues } = store
            .media(&project)
            .map_err(|e| SourceError::Store(e.to_string()))?;
        let script = match store
            .spec_status()
            .map_err(|e| SourceError::Store(e.to_string()))?
        {
            SpecStatus::InSync => ScriptOnDisk::Same,
            SpecStatus::ChangedOnDisk => ScriptOnDisk::Changed,
            SpecStatus::InvalidOnDisk(why) => ScriptOnDisk::Invalid(why),
            SpecStatus::Missing => ScriptOnDisk::Missing,
        };
        drop(store);

        let data = topslate_data::load().map_err(|e| SourceError::Setup(e.to_string()))?;
        let files = Arc::new(files);
        let still_files = files.clone();
        let still_ffmpeg = ffmpeg.clone();
        let pictures = PictureCache::new(
            PICTURE_BUDGET,
            Box::new(move |hash: &AssetHash| {
                let path = still_files.get(hash).ok_or_else(|| {
                    RenderError::PictureUnavailable(hash.clone(), "it is not in the project".into())
                })?;
                still_ffmpeg
                    .decode_still(path, PICTURE_EDGE)
                    .map_err(|e| RenderError::PictureUnavailable(hash.clone(), e.to_string()))
            }),
        );
        let footage_files = files.clone();
        let footage = FootageFrames::new(
            ffmpeg.clone(),
            Box::new(move |hash: &AssetHash| footage_files.get(hash).cloned()),
        );
        let audio_files = files.clone();
        let audio = FileAudio::new(ffmpeg, move |hash: &AssetHash| {
            audio_files.get(hash).cloned()
        });
        let mix = mix_wav(&project, &data.audio, &audio)
            .map_err(|e| SourceError::Setup(e.to_string()))?;
        let compositor =
            CpuCompositor::new(&data).map_err(|e| SourceError::Setup(e.to_string()))?;
        Ok(ProjectSource {
            title: project.title.clone(),
            project,
            cues,
            pictures: Box::new(pictures),
            footage: Box::new(footage),
            compositor,
            mix,
            script,
        })
    }

    /// How the script file compares with what is shown.
    pub fn script(&self) -> &ScriptOnDisk {
        &self.script
    }

    /// The words of each scene the captions are drawn from.
    pub fn cues(&self) -> &BTreeMap<SceneId, Vec<WordCue>> {
        &self.cues
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn fps(&self) -> i64 {
        self.project.fps.as_i64()
    }

    /// How many frames the video has.
    pub fn frames(&self) -> u64 {
        let one = Flicks::from_frames(1, self.project.fps).0;
        (self.project.sequence.total_duration().0 / one).max(0) as u64
    }

    /// Frame number `number`; a number past the end gives the last frame.
    pub fn frame(&self, number: u64) -> Result<Frame, RenderError> {
        let preview = Preview::new(
            &self.compositor,
            RenderInputs {
                project: &self.project,
                cues: &self.cues,
                pictures: &*self.pictures,
                footage: &*self.footage,
            },
            false,
        );
        preview.frame_at(Flicks::from_frames(number as i64, self.project.fps))
    }

    /// The project's sound, as a WAV file.
    pub fn mix(&self) -> &[u8] {
        &self.mix
    }

    /// The timeline, with a captions row of the words heard in each voice.
    pub fn timeline(&self) -> Timeline {
        with_words(timeline(&self.project), &self.project, &self.cues)
    }
}
