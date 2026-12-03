//! Where the 9:16 window sits over a wider clip (D8).
//!
//! The person's own keys in the spec always win. Without them the window
//! follows an estimate: a small copy of the picture is looked at a few times a
//! second, and the window is wanted where the picture moves and has detail.
//! That wish is then smoothed (a speed limit and a dead zone), so the window
//! moves slowly and never jumps. No model is used; the estimate is rough.

use std::collections::BTreeMap;
use std::path::Path;

use topslate_core::reframe::{ReframeKey, keys_of, smooth};
use topslate_core::{Flicks, Project};
use topslate_data::ReframeSettings;
use topslate_media::Ffmpeg;

use crate::{Engine, PipelineError};

/// How much more a change between two looks counts than detail within one.
const MOTION_WEIGHT: u64 = 4;
/// Looks averaged together before the path is smoothed (one second at five a second).
const AVERAGED: usize = 5;

/// Where the subject seems to be in each look, in thousandths of the width.
fn wanted_positions(
    ffmpeg: &Ffmpeg,
    file: &Path,
    start: Flicks,
    length: Flicks,
    settings: &ReframeSettings,
) -> Result<Vec<u16>, PipelineError> {
    let probe = ffmpeg.probe(file)?;
    let Some((shown_w, shown_h)) = probe.display_size() else {
        return Ok(Vec::new());
    };
    let width = settings.sample_width;
    let height =
        ((u64::from(width) * u64::from(shown_h) / u64::from(shown_w.max(1))) as u32 & !1).max(2);
    let (w, h) = (width as usize, height as usize);
    let looks = (length.to_millis().max(0) as u64 * u64::from(settings.samples_per_second))
        .div_ceil(1_000)
        .max(1) as usize;
    let mut stream =
        ffmpeg.decode_video(file, start, settings.samples_per_second, width, height)?;
    let mut frame = Vec::new();
    let mut before: Option<Vec<u8>> = None;
    let mut wanted: Vec<u16> = Vec::with_capacity(looks);
    while wanted.len() < looks && stream.next_frame(&mut frame)? {
        // Brightness only.
        let light: Vec<u8> = frame
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((u32::from(p[0]) * 2 + u32::from(p[1]) * 5 + u32::from(p[2])) / 8) as u8)
            .collect();
        let mut columns = vec![0_u64; w];
        for y in 0..h {
            let row = &light[y * w..(y + 1) * w];
            for x in 0..w {
                let detail = if x > 0 {
                    row[x].abs_diff(row[x - 1])
                } else {
                    0
                };
                let motion = before.as_ref().map_or(0, |b| row[x].abs_diff(b[y * w + x]));
                columns[x] += u64::from(detail) + MOTION_WEIGHT * u64::from(motion);
            }
        }
        // What every column has (texture, encoding noise) says nothing about where to look.
        let mut sorted = columns.clone();
        sorted.sort_unstable();
        let usual = sorted[w / 2];
        let (mut weight, mut moment) = (0_u64, 0_u64);
        for (x, score) in columns.iter().enumerate() {
            let above = score.saturating_sub(usual);
            weight += above;
            moment += above * (2 * x as u64 + 1);
        }
        // Too little to go on: stay where the subject last was, or the middle.
        let enough = weight > (w * h) as u64 / 4;
        let position = if enough {
            (moment * 500 / (weight * w as u64)).min(1_000) as u16
        } else {
            wanted.last().copied().unwrap_or(500)
        };
        wanted.push(position);
        before = Some(light);
    }
    // One odd look should not pull the window: each wish is the average of those around it.
    let averaged = (0..wanted.len())
        .map(|n| {
            let from = n.saturating_sub(AVERAGED / 2);
            let to = (n + AVERAGED / 2 + 1).min(wanted.len());
            let sum: u32 = wanted[from..to].iter().map(|x| u32::from(*x)).sum();
            (sum / (to - from) as u32) as u16
        })
        .collect();
    Ok(averaged)
}

impl Engine {
    /// The window's path for every footage scene that is wider than a frame of
    /// this shape (`(9, 16)` for vertical): the person's keys where there are
    /// any, else the smoothed estimate. A scene that already fits has none.
    pub fn crop_paths(
        &self,
        shape: (u32, u32),
    ) -> Result<BTreeMap<String, Vec<ReframeKey>>, PipelineError> {
        let project = self.lock().project().clone();
        self.crop_paths_of(&project, shape)
    }

    pub(crate) fn crop_paths_of(
        &self,
        project: &Project,
        (shape_w, shape_h): (u32, u32),
    ) -> Result<BTreeMap<String, Vec<ReframeKey>>, PipelineError> {
        let settings = &self.data.footage.reframe;
        let step =
            Flicks(topslate_core::FLICKS_PER_SECOND / i64::from(settings.samples_per_second));
        let mut paths = BTreeMap::new();
        for scene in &project.sequence.scenes {
            let Some(footage) = &scene.footage else {
                continue;
            };
            if !footage.reframe.is_empty() {
                paths.insert(scene.id.as_str().to_string(), footage.reframe.clone());
                continue;
            }
            let (file, wider) = {
                let store = self.lock();
                let Some(original) = store.asset_path(&footage.asset) else {
                    continue;
                };
                // The small steady copy made at import is looked at when there is one.
                let proxy = store
                    .dir()
                    .join("proxies")
                    .join(format!("{}.mp4", footage.asset));
                let file = if proxy.is_file() { proxy } else { original };
                drop(store);
                let wider = self
                    .probe_asset(&footage.asset)?
                    .display_size()
                    .is_some_and(|(w, h)| {
                        u64::from(w) * u64::from(shape_h) > u64::from(h) * u64::from(shape_w)
                    });
                (file, wider)
            };
            if !wider {
                continue;
            }
            let wanted = wanted_positions(
                &self.ffmpeg,
                &file,
                footage.source_in,
                scene.duration,
                settings,
            )?;
            let path = smooth(&wanted, step, &settings.rules);
            paths.insert(scene.id.as_str().to_string(), keys_of(&path, step));
        }
        Ok(paths)
    }

    /// The project as it is drawn for a frame of this shape: each clip carries its window's path.
    pub(crate) fn reframed(
        &self,
        project: &Project,
        shape: (u32, u32),
    ) -> Result<Project, PipelineError> {
        let mut paths = self.crop_paths_of(project, shape)?;
        let mut drawn = project.clone();
        for scene in &mut drawn.sequence.scenes {
            if let (Some(footage), Some(path)) =
                (&mut scene.footage, paths.remove(scene.id.as_str()))
            {
                footage.reframe = path;
            }
        }
        Ok(drawn)
    }
}
