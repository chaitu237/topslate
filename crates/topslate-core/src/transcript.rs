//! Cutting footage by the words heard in it.
//!
//! The words of a video are kept with their times in the file. A scene that
//! is a clip of that video holds the words whose middle falls inside it, so
//! the words of a project can be numbered along the timeline. A cut names
//! words, pauses or fillers; what is removed is worked out in the file's own
//! time, each clip is divided at the word boundaries that remain, and the
//! whole cut is one edit, so one undo takes it back.

use std::collections::{HashMap, HashSet};

use crate::captions::WordCue;
use crate::command::Command;
use crate::ids::{AssetHash, SceneId};
use crate::model::{MIN_SCENE_DURATION, Project, Scene};
use crate::time::Flicks;

/// A word heard in a clip, placed on the timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeardWord {
    /// Its place among the project's heard words, from 1.
    pub number: usize,
    pub scene: SceneId,
    /// The position of its scene in the sequence.
    pub scene_index: usize,
    pub word: String,
    /// When it is spoken in the finished video.
    pub start: Flicks,
    pub end: Flicks,
    /// When it is spoken in the file it comes from.
    pub source_start: Flicks,
    pub source_end: Flicks,
}

/// How cuts are made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutRules {
    /// The sound kept after the word before a cut and before the word after
    /// it, so that a cut never clips a word.
    pub handle: Flicks,
    /// The silence a word of `alone` needs on both sides to count as a filler.
    pub alone_gap: Flicks,
    /// Words that are always fillers ("um").
    pub always: Vec<String>,
    /// Words that are fillers only when they stand alone ("तो").
    pub alone: Vec<String>,
}

/// What to cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Select {
    /// The words with these numbers, both ends included.
    Words { from: usize, to: usize },
    /// Every silence longer than this, shortened to the two handles.
    PausesOver(Flicks),
    /// Filler words, by the rules' two lists.
    Fillers,
}

/// One stretch of a video that a cut takes out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    /// The scene it was taken from, as it was before the cut.
    pub scene: SceneId,
    pub source_from: Flicks,
    pub source_to: Flicks,
    /// The numbers of the words inside it; empty for a pause.
    pub words: Vec<usize>,
}

/// A cut, ready to be applied as one edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutPlan {
    pub command: Command,
    pub removed: Vec<Removed>,
    pub removed_total: Flicks,
    /// Cuts that were not made because a piece shorter than the shortest
    /// allowed scene would have been left beside them.
    pub kept_back: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CutError {
    #[error("no words have been heard in this project's footage yet")]
    NoWords,
    #[error("the words are numbered 1 to {last}")]
    NoSuchWords { last: usize },
    #[error("there is nothing to cut")]
    NothingToCut,
    #[error("the cut would remove every scene")]
    WouldRemoveEverything,
}

/// The heard words of every footage scene, in timeline order. `transcript`
/// gives the words of a video with their times in the file.
pub fn heard_words(
    project: &Project,
    transcript: &dyn Fn(&AssetHash) -> Option<Vec<WordCue>>,
) -> Vec<HeardWord> {
    let mut known: HashMap<AssetHash, Option<Vec<WordCue>>> = HashMap::new();
    let mut heard = Vec::new();
    let mut scene_start = Flicks::ZERO;
    for (scene_index, scene) in project.sequence.scenes.iter().enumerate() {
        if let Some(footage) = &scene.footage {
            let cues = known
                .entry(footage.asset.clone())
                .or_insert_with(|| transcript(&footage.asset));
            let (from, to) = (footage.source_in.0, footage.source_in.0 + scene.duration.0);
            for cue in cues.iter().flatten() {
                let middle = cue.start.0 + (cue.end.0 - cue.start.0) / 2;
                if middle < from || middle >= to {
                    continue;
                }
                heard.push(HeardWord {
                    number: heard.len() + 1,
                    scene: scene.id.clone(),
                    scene_index,
                    word: cue.word.clone(),
                    start: Flicks(scene_start.0 + cue.start.0.max(from) - from),
                    end: Flicks(scene_start.0 + cue.end.0.min(to) - from),
                    source_start: cue.start,
                    source_end: cue.end,
                });
            }
        }
        scene_start += scene.duration;
    }
    heard
}

/// A word without the punctuation around it, in lower case.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| {
        c.is_whitespace()
            || c.is_ascii_punctuation()
            || matches!(c, '।' | '॥' | '…' | '“' | '”' | '‘' | '’' | '—' | '–')
    })
    .to_lowercase()
}

/// A stretch to remove, in the file's time, while it is being worked out.
#[derive(Clone, Debug)]
struct Span {
    from: i64,
    to: i64,
    words: Vec<usize>,
}

/// What to remove from one clip, before overlapping stretches are joined.
fn spans_in_clip(
    words: &[&HeardWord],
    (clip_from, clip_to): (i64, i64),
    selects: &[Select],
    rules: &CutRules,
) -> Vec<Span> {
    let handle = rules.handle.0.max(0);
    let last = words.len() - 1;
    // The silence between word `k` and the one after it.
    let gap_after = |k: usize| (words[k + 1].source_start.0 - words[k].source_end.0).max(0);
    // Where a cut that starts with word `k` begins, and where one that ends with it stops:
    // a handle away from the neighbouring word, or half-way when there is less room.
    let left = |k: usize| match k {
        0 => clip_from,
        _ => words[k - 1].source_end.0 + handle.min(gap_after(k - 1) / 2),
    };
    let right = |k: usize| {
        if k == last {
            clip_to
        } else {
            words[k + 1].source_start.0 - handle.min(gap_after(k) / 2)
        }
    };
    let mut chosen = vec![false; words.len()];
    let mut spans = Vec::new();
    for select in selects {
        match select {
            Select::Words { from, to } => {
                for (k, word) in words.iter().enumerate() {
                    chosen[k] |= (*from..=*to).contains(&word.number);
                }
            }
            Select::Fillers => {
                for (k, word) in words.iter().enumerate() {
                    let said = bare(&word.word);
                    let alone = (k == 0 || gap_after(k - 1) >= rules.alone_gap.0)
                        && (k == last || gap_after(k) >= rules.alone_gap.0);
                    chosen[k] |= rules.always.iter().any(|f| bare(f) == said)
                        || (alone && rules.alone.iter().any(|f| bare(f) == said));
                }
            }
            Select::PausesOver(longest) => {
                let long = |silence: i64| silence > longest.0 && silence > 2 * handle;
                if long(words[0].source_start.0 - clip_from) {
                    spans.push(Span {
                        from: clip_from,
                        to: words[0].source_start.0 - handle,
                        words: Vec::new(),
                    });
                }
                for k in 0..last {
                    if long(gap_after(k)) {
                        spans.push(Span {
                            from: words[k].source_end.0 + handle,
                            to: words[k + 1].source_start.0 - handle,
                            words: Vec::new(),
                        });
                    }
                }
                if long(clip_to - words[last].source_end.0) {
                    spans.push(Span {
                        from: words[last].source_end.0 + handle,
                        to: clip_to,
                        words: Vec::new(),
                    });
                }
            }
        }
    }
    // Chosen words next to each other go in one cut.
    let mut k = 0;
    while k < words.len() {
        if !chosen[k] {
            k += 1;
            continue;
        }
        let first = k;
        while k < last && chosen[k + 1] {
            k += 1;
        }
        spans.push(Span {
            from: left(first),
            to: right(k),
            words: words[first..=k].iter().map(|w| w.number).collect(),
        });
        k += 1;
    }
    spans
}

/// Joins stretches that overlap or touch, in order.
fn joined(mut spans: Vec<Span>, (clip_from, clip_to): (i64, i64)) -> Vec<Span> {
    for span in &mut spans {
        span.from = span.from.clamp(clip_from, clip_to);
        span.to = span.to.clamp(clip_from, clip_to);
    }
    spans.retain(|s| s.to > s.from);
    spans.sort_by_key(|s| (s.from, s.to));
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        match out.last_mut() {
            Some(last) if span.from <= last.to => {
                last.to = last.to.max(span.to);
                last.words.extend(span.words);
            }
            _ => out.push(span),
        }
    }
    for span in &mut out {
        span.words.sort_unstable();
        span.words.dedup();
    }
    out
}

/// What is left of a clip around the stretches removed from it.
fn kept(spans: &[Span], (clip_from, clip_to): (i64, i64)) -> Vec<(i64, i64)> {
    let mut pieces = Vec::new();
    let mut at = clip_from;
    for span in spans {
        if span.from > at {
            pieces.push((at, span.from));
        }
        at = span.to;
    }
    if clip_to > at {
        pieces.push((at, clip_to));
    }
    pieces
}

/// Works out a cut. Only scenes that are clips of footage are cut.
pub fn plan_cut(
    project: &Project,
    words: &[HeardWord],
    selects: &[Select],
    rules: &CutRules,
) -> Result<CutPlan, CutError> {
    if words.is_empty() {
        return Err(CutError::NoWords);
    }
    for select in selects {
        if let Select::Words { from, to } = select
            && (*from < 1 || from > to || *to > words.len())
        {
            return Err(CutError::NoSuchWords { last: words.len() });
        }
    }

    let mut taken: HashSet<String> = project
        .sequence
        .scenes
        .iter()
        .map(|s| s.id.as_str().to_string())
        .collect();
    let mut scenes: Vec<Scene> = Vec::new();
    let mut removed = Vec::new();
    let mut kept_back = 0;
    for (index, scene) in project.sequence.scenes.iter().enumerate() {
        let in_clip: Vec<&HeardWord> = words.iter().filter(|w| w.scene_index == index).collect();
        let Some(footage) = scene.footage.as_ref().filter(|_| !in_clip.is_empty()) else {
            scenes.push(scene.clone());
            continue;
        };
        let clip = (footage.source_in.0, footage.source_in.0 + scene.duration.0);
        let mut spans = joined(spans_in_clip(&in_clip, clip, selects, rules), clip);
        // A piece shorter than the shortest scene cannot stand: the smaller cut beside it is
        // not made, until every piece is long enough.
        while let Some(short) = kept(&spans, clip)
            .into_iter()
            .find(|(from, to)| to - from < MIN_SCENE_DURATION.0)
        {
            let beside = spans
                .iter()
                .enumerate()
                .filter(|(_, s)| s.to == short.0 || s.from == short.1)
                .min_by_key(|(_, s)| s.to - s.from)
                .map(|(at, _)| at);
            let Some(at) = beside else { break };
            spans.remove(at);
            kept_back += 1;
        }
        if spans.is_empty() {
            scenes.push(scene.clone());
            continue;
        }
        let pieces = kept(&spans, clip);
        for (number, (from, to)) in pieces.iter().enumerate() {
            let mut piece = scene.clone();
            if pieces.len() > 1 {
                let mut round = number + 1;
                let id = loop {
                    let id = format!("{}_c{round}", scene.id.as_str());
                    if taken.insert(id.clone()) {
                        break id;
                    }
                    round += pieces.len();
                };
                piece.id = SceneId::new(id);
                // The words differ from piece to piece; the captions come from what is heard.
                piece.narration = String::new();
                if number > 0 {
                    piece.callout = None;
                }
            }
            piece.duration = Flicks(to - from);
            piece.target_duration = piece.duration;
            if let Some(footage) = &mut piece.footage {
                footage.move_in(Flicks(*from - clip.0));
            }
            scenes.push(piece);
        }
        removed.extend(spans.into_iter().map(|span| Removed {
            scene: scene.id.clone(),
            source_from: Flicks(span.from),
            source_to: Flicks(span.to),
            words: span.words,
        }));
    }
    if removed.is_empty() {
        return Err(CutError::NothingToCut);
    }
    if scenes.is_empty() {
        return Err(CutError::WouldRemoveEverything);
    }
    let removed_total = Flicks(
        removed
            .iter()
            .map(|r| r.source_to.0 - r.source_from.0)
            .sum(),
    );
    Ok(CutPlan {
        command: Command::ReplaceScript {
            title: project.title.clone(),
            fps: project.fps,
            aspect: project.aspect,
            scenes,
        },
        removed,
        removed_total,
        kept_back,
    })
}
