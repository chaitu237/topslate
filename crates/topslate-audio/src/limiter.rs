//! Turns the sound down for a few milliseconds around a peak that would pass
//! the ceiling, so one click does not decide how loud the whole video is.

use std::collections::VecDeque;

use crate::CHANNELS;

/// Applies one gain to a stream of interleaved frames and holds every sample
/// under a ceiling. The sound comes out `window` frames late; `finish` gives
/// the rest.
pub struct Limiter {
    gain: f32,
    ceiling: f32,
    window: usize,
    /// Frames read (already at the new gain) and not yet given back.
    held: VecDeque<[f32; CHANNELS]>,
    /// For those frames, in order: how far each would have to be turned down.
    needs: VecDeque<(u64, f32)>,
    /// The lowest need over each frame's window, for the last `window` frames.
    lows: VecDeque<f32>,
    lows_sum: f64,
    read: u64,
}

impl Limiter {
    /// `gain_db` is applied to everything; no sample leaves above `ceiling_db`
    /// (decibels relative to full scale). `window` is in frames.
    pub fn new(gain_db: f64, ceiling_db: f64, window: usize) -> Limiter {
        let window = window.max(1);
        Limiter {
            gain: 10_f64.powf(gain_db / 20.0) as f32,
            ceiling: 10_f64.powf(ceiling_db / 20.0) as f32,
            window,
            held: VecDeque::with_capacity(window + 1),
            needs: VecDeque::new(),
            lows: std::iter::repeat_n(1.0, window).collect(),
            lows_sum: window as f64,
            read: 0,
        }
    }

    /// Takes interleaved frames and appends what is ready to `out`.
    pub fn process(&mut self, frames: &[f32], out: &mut Vec<f32>) {
        for frame in frames.as_chunks::<CHANNELS>().0 {
            let frame = frame.map(|sample| sample * self.gain);
            let peak = frame[0].abs().max(frame[1].abs());
            let need = if peak > self.ceiling {
                self.ceiling / peak
            } else {
                1.0
            };
            self.held.push_back(frame);
            self.push(need, out);
        }
    }

    /// Gives back the frames still held.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        for _ in 0..self.window {
            self.push(1.0, out);
        }
    }

    /// Records the need of the newest frame and, once a frame has `window`
    /// frames after it, gives that frame back.
    fn push(&mut self, need: f32, out: &mut Vec<f32>) {
        // `needs` keeps only values that can still be the lowest of some window.
        while self.needs.back().is_some_and(|(_, n)| *n >= need) {
            self.needs.pop_back();
        }
        self.needs.push_back((self.read, need));
        self.read += 1;
        if self.read <= self.window as u64 {
            return;
        }
        let oldest = self.read - 1 - self.window as u64;
        while self.needs.front().is_some_and(|(at, _)| *at < oldest) {
            self.needs.pop_front();
        }
        let low = self.needs.front().map_or(1.0, |(_, n)| *n);
        // Averaging the lows over one window makes the turn-down a ramp, not a step,
        // and it is still deep enough at the peak itself.
        self.lows_sum += f64::from(low) - f64::from(self.lows.pop_front().unwrap_or(1.0));
        self.lows.push_back(low);
        let Some(frame) = self.held.pop_front() else {
            return;
        };
        let turn = (self.lows_sum / self.window as f64) as f32;
        for sample in frame {
            out.push((sample * turn).clamp(-self.ceiling, self.ceiling));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(limiter: &mut Limiter, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        // In uneven pieces, as a stream arrives.
        for piece in input.chunks(2 * 37) {
            limiter.process(piece, &mut out);
        }
        limiter.finish(&mut out);
        out
    }

    fn tone_with_a_click() -> Vec<f32> {
        (0..4_800)
            .flat_map(|i| {
                let level = if (2_000..2_040).contains(&i) {
                    0.9
                } else {
                    0.1
                };
                let v = level * (i as f32 * 0.2).sin();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn nothing_leaves_above_the_ceiling_and_nothing_is_lost() {
        let input = tone_with_a_click();
        let out = run(&mut Limiter::new(6.0, -1.0, 240), &input);
        assert_eq!(out.len(), input.len());
        let ceiling = 10_f32.powf(-1.0 / 20.0);
        let peak = out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(peak <= ceiling + 1e-6, "{peak}");
        // The click is still the loudest moment: it was turned down, not removed.
        assert!(peak > 0.8, "{peak}");
    }

    #[test]
    fn sound_away_from_a_peak_only_gets_the_gain() {
        let input = tone_with_a_click();
        let out = run(&mut Limiter::new(6.0, -1.0, 240), &input);
        let gain = 10_f32.powf(6.0 / 20.0);
        // More than two windows before or after the click, the sound is untouched.
        for i in (0..1_500 * 2).chain(2_600 * 2..4_800 * 2) {
            assert!((out[i] - input[i] * gain).abs() < 1e-5, "frame {}", i / 2);
        }
    }

    #[test]
    fn sound_that_never_reaches_the_ceiling_is_only_made_louder() {
        let input: Vec<f32> = (0..2_000).map(|i| 0.1 * (i as f32 * 0.1).sin()).collect();
        let out = run(&mut Limiter::new(3.0, -1.0, 240), &input);
        let gain = 10_f32.powf(3.0 / 20.0);
        assert_eq!(out.len(), input.len());
        assert!(
            out.iter()
                .zip(&input)
                .all(|(o, i)| (o - i * gain).abs() < 1e-5)
        );
    }
}
