//! What a project's frames and sound are made from: where each file is, and the words heard in each
//! voice. The export and the preview both read it from here, so what a person sees in the preview
//! is made from exactly what the export will use.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use topslate_core::{AssetHash, Flicks, Project, SceneId, WordCue};

use crate::{ProjectStore, StoreError};

/// The files and the captions' words of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectMedia {
    /// Every picture, voice, video and track sound the project uses that is in the store.
    pub files: HashMap<AssetHash, PathBuf>,
    /// The words of each scene, timed from the scene's start: those heard in its voice, or, for a
    /// clip of footage, those heard inside the clip.
    pub cues: BTreeMap<SceneId, Vec<WordCue>>,
}

impl ProjectStore {
    /// The media of `project` (normally this store's own project). Reads only.
    pub fn media(&self, project: &Project) -> Result<ProjectMedia, StoreError> {
        let mut files: HashMap<AssetHash, PathBuf> = HashMap::new();
        let mut cues = BTreeMap::new();
        let mut wanted: Vec<&AssetHash> = Vec::new();
        for scene in &project.sequence.scenes {
            wanted.extend(scene.picture.iter().chain(scene.voice.iter()));
            wanted.extend(scene.footage.iter().map(|f| &f.asset));
            if let Some(voice) = &scene.voice
                && let Some((words, _)) = self.transcript(voice)?
            {
                cues.insert(scene.id.clone(), words);
            }
            // A clip of footage is captioned with the words heard inside it, timed from the start
            // of the clip.
            if let Some(footage) = &scene.footage
                && let Some((words, _)) = self.transcript(&footage.asset)?
            {
                let (from, to) = (footage.source_in, footage.source_in + scene.duration);
                let inside: Vec<WordCue> = words
                    .into_iter()
                    .filter(|w| {
                        let middle = Flicks(w.start.0 + (w.end.0 - w.start.0) / 2);
                        middle >= from && middle < to
                    })
                    .map(|w| WordCue {
                        word: w.word,
                        start: Flicks(w.start.0.max(from.0) - from.0),
                        end: Flicks(w.end.0.min(to.0) - from.0),
                    })
                    .collect();
                if !inside.is_empty() {
                    cues.insert(scene.id.clone(), inside);
                }
            }
        }
        for track in &project.sequence.tracks {
            wanted.extend(track.clips.iter().map(|c| &c.asset));
        }
        for hash in wanted {
            if let Some(path) = self.asset_path(hash) {
                files.insert(hash.clone(), path);
            }
        }
        Ok(ProjectMedia { files, cues })
    }
}
