//! Caption files.

use topslate_core::{Flicks, Project, SceneId, WordCue};
use topslate_render::caption_lines;

use std::collections::BTreeMap;

fn stamp(t: Flicks, separator: char) -> String {
    let ms = t.to_millis().max(0);
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1_000 % 60,
        ms % 1_000
    )
}

/// SubRip text: numbered entries separated by a blank line.
pub fn srt(lines: &[(Flicks, Flicks, String)]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(i, (start, end, text))| {
            format!(
                "{}\n{} --> {}\n{text}\n",
                i + 1,
                stamp(*start, ','),
                stamp(*end, ',')
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// WebVTT text.
pub fn vtt(lines: &[(Flicks, Flicks, String)]) -> String {
    let mut out = String::from("WEBVTT\n");
    for (start, end, text) in lines {
        out.push_str(&format!(
            "\n{} --> {}\n{text}\n",
            stamp(*start, '.'),
            stamp(*end, '.')
        ));
    }
    out
}

/// Every caption phrase of the video, on the video's own clock. A phrase
/// never runs past the end of its scene.
pub(crate) fn caption_entries(
    project: &Project,
    cues: &BTreeMap<SceneId, Vec<WordCue>>,
    max_chars: usize,
) -> Vec<(Flicks, Flicks, String)> {
    let mut entries = Vec::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        let Some(words) = cues.get(&scene.id) else {
            continue;
        };
        let start = project.sequence.scene_start(i);
        let end = start + scene.duration;
        for line in caption_lines(words, max_chars) {
            let (a, b) = (start + line.start, (start + line.end).min(end));
            if a < b {
                entries.push((a, b, line.text()));
            }
        }
    }
    entries
}
