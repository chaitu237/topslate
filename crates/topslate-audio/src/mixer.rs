//! Mixing as a stream.

use std::io::{ErrorKind, Read};

use topslate_core::{Flicks, SampleRate};
use topslate_data::AudioLevels;

use crate::plan::{MixPlan, Placed};
use crate::{AudioError, AudioSource, CHANNELS};

fn samples(t: Flicks) -> i64 {
    t.to_samples(SampleRate::Hz48000)
}

fn db_to_gain(millibel: f64) -> f32 {
    10f64.powf(millibel / 2_000.0) as f32
}

struct Item {
    placed: Placed,
    start: i64,
    end: i64,
    fade_in: i64,
    fade_out: i64,
    gain: f32,
    music: bool,
    reader: Option<Box<dyn Read + Send>>,
    /// The source has run out; the rest of the clip is silence.
    exhausted: bool,
}

/// Produces the mix a block at a time. At most one block per sound that is
/// playing is held in memory.
pub struct Mixer<'a> {
    source: &'a dyn AudioSource,
    items: Vec<Item>,
    /// Voice spans in samples, for ducking.
    voices: Vec<(i64, i64)>,
    duck_millibel: f64,
    attack: i64,
    release: i64,
    position: i64,
    total: i64,
    scratch: Vec<u8>,
}

impl<'a> Mixer<'a> {
    pub fn new(
        plan: &MixPlan,
        levels: &AudioLevels,
        source: &'a dyn AudioSource,
    ) -> Result<Mixer<'a>, AudioError> {
        let music_gain = db_to_gain(f64::from(levels.music_millibel));
        let item = |placed: &Placed, music: bool| {
            let start = samples(placed.start);
            Item {
                placed: placed.clone(),
                start,
                end: start + samples(placed.length),
                fade_in: samples(placed.fade_in),
                fade_out: samples(placed.fade_out),
                gain: db_to_gain(f64::from(placed.gain_millibel))
                    * if music { music_gain } else { 1.0 },
                music,
                reader: None,
                exhausted: false,
            }
        };
        let mut items: Vec<Item> = plan.voices.iter().map(|p| item(p, false)).collect();
        items.extend(plan.music.iter().map(|p| item(p, true)));
        let voices = items
            .iter()
            .filter(|i| !i.music)
            .map(|i| (i.start, i.end))
            .collect();
        Ok(Mixer {
            source,
            items,
            voices,
            duck_millibel: f64::from(levels.duck_millibel),
            attack: samples(levels.attack),
            release: samples(levels.release),
            position: 0,
            total: samples(plan.total),
            scratch: Vec::new(),
        })
    }

    /// Fills `out` (two values per frame) with the next frames of the mix and
    /// returns how many frames were written; 0 means the end.
    pub fn read(&mut self, out: &mut [f32]) -> Result<usize, AudioError> {
        let frames = ((out.len() / CHANNELS) as i64).min(self.total - self.position);
        if frames <= 0 {
            return Ok(0);
        }
        let frames_usize = frames as usize;
        let out = &mut out[..frames_usize * CHANNELS];
        out.fill(0.0);
        let (from, to) = (self.position, self.position + frames);

        let mut block = vec![0.0_f32; frames_usize * CHANNELS];
        for index in 0..self.items.len() {
            let (start, end) = (self.items[index].start, self.items[index].end);
            if end <= from || start >= to {
                if end <= from {
                    self.items[index].reader = None;
                }
                continue;
            }
            let a = from.max(start);
            let b = to.min(end);
            let count = (b - a) as usize;
            self.fill(index, &mut block[..count * CHANNELS])?;
            let item = &self.items[index];
            for k in 0..count {
                let t = a + k as i64;
                let mut gain = item.gain;
                if item.fade_in > 0 && t - item.start < item.fade_in {
                    gain *= (t - item.start) as f32 / item.fade_in as f32;
                }
                let remaining = item.end - 1 - t;
                if item.fade_out > 0 && remaining < item.fade_out {
                    gain *= remaining.max(0) as f32 / item.fade_out as f32;
                }
                if item.music {
                    gain *= self.duck_gain(t);
                }
                let at = ((t - from) as usize) * CHANNELS;
                for c in 0..CHANNELS {
                    out[at + c] += block[k * CHANNELS + c] * gain;
                }
            }
            if end <= to {
                self.items[index].reader = None;
            }
        }
        self.position = to;
        Ok(frames_usize)
    }

    /// Reads the next frames of one source into `into`, opening it the first
    /// time and padding with silence once it runs out.
    fn fill(&mut self, index: usize, into: &mut [f32]) -> Result<(), AudioError> {
        into.fill(0.0);
        let item = &mut self.items[index];
        if item.exhausted {
            return Ok(());
        }
        if item.reader.is_none() {
            let mut reader = self.source.open(&item.placed.asset)?;
            // Skip to the in-point, and past the part of the clip that lies
            // before this block (a mix may start part-way into a clip).
            let skip = (samples(item.placed.source_in) + (self.position - item.start).max(0))
                as u64
                * (CHANNELS as u64 * 4);
            let skipped = std::io::copy(&mut (&mut reader).take(skip), &mut std::io::sink())?;
            if skipped < skip {
                item.exhausted = true;
                return Ok(());
            }
            item.reader = Some(reader);
        }
        let reader = item.reader.as_mut().expect("opened above");
        self.scratch.resize(into.len() * 4, 0);
        let mut filled = 0;
        while filled < self.scratch.len() {
            match reader.read(&mut self.scratch[filled..]) {
                Ok(0) => {
                    item.exhausted = true;
                    break;
                }
                Ok(n) => filled += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => {
                    return Err(AudioError::Source(item.placed.asset.clone(), e.to_string()));
                }
            }
        }
        for (value, bytes) in into
            .iter_mut()
            .zip(self.scratch[..filled - filled % 4].as_chunks::<4>().0)
        {
            *value = f32::from_le_bytes(*bytes);
        }
        Ok(())
    }

    /// How far music is turned down at sample `t`: fully inside a voice,
    /// ramping down over the attack before it and back up over the release.
    fn duck_gain(&self, t: i64) -> f32 {
        let mut depth = 0.0_f64;
        for &(start, end) in &self.voices {
            let amount = if t >= start && t < end {
                1.0
            } else if t < start && t >= start - self.attack && self.attack > 0 {
                (t - (start - self.attack)) as f64 / self.attack as f64
            } else if t >= end && t < end + self.release && self.release > 0 {
                1.0 - (t - end) as f64 / self.release as f64
            } else {
                0.0
            };
            depth = depth.max(amount);
            if depth >= 1.0 {
                break;
            }
        }
        db_to_gain(self.duck_millibel * depth)
    }
}
