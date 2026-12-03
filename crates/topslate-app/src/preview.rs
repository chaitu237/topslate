//! Frames for the preview.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Serialize;
use topslate_core::{Aspect, Flicks};
use topslate_render::{Compositor, Frame, FrameSize, RenderError, RenderInputs, Target};

/// The size a preview is drawn at: the long side is 960 and the short side follows the project's
/// shape (960×540 for 16:9, 540×960 for 9:16), as measured in phase 0.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PreviewSize;

impl PreviewSize {
    pub fn of(aspect: Aspect) -> FrameSize {
        match aspect {
            Aspect::Landscape => FrameSize::new(960, 540),
            Aspect::Vertical => FrameSize::new(540, 960),
        }
    }
}

/// What a run of playing measured.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Played {
    pub frames: u64,
    /// Seconds of work for the whole run, from the first request to the last frame handed over.
    pub seconds: f64,
    /// The longest any one frame took to draw, in milliseconds.
    pub slowest_ms: f64,
    /// The mean time to draw a frame, in milliseconds.
    pub mean_ms: f64,
}

impl Played {
    /// Frames handed over per second of work.
    pub fn rate(&self) -> f64 {
        self.frames as f64 / self.seconds.max(1e-9)
    }
}

pub struct Preview<'a> {
    compositor: &'a dyn Compositor,
    inputs: RenderInputs<'a>,
    target: Target,
}

impl<'a> Preview<'a> {
    /// `guides` draws the safe zones; they are for looking at, never written to a file.
    pub fn new(
        compositor: &'a dyn Compositor,
        inputs: RenderInputs<'a>,
        guides: bool,
    ) -> Preview<'a> {
        let aspect = inputs.project.aspect;
        let target = Target {
            size: PreviewSize::of(aspect),
            aspect,
            guides,
        };
        Preview {
            compositor,
            inputs,
            target,
        }
    }

    pub fn size(&self) -> FrameSize {
        self.target.size
    }

    /// The frame shown at `at`. A time before the start gives the first frame and one past the
    /// end gives the last, so a player that overshoots never meets an error.
    pub fn frame_at(&self, at: Flicks) -> Result<Frame, RenderError> {
        self.compositor
            .frame(&self.inputs, self.clamp(at), &self.target)
    }

    fn clamp(&self, at: Flicks) -> Flicks {
        let end = self.inputs.project.sequence.total_duration();
        Flicks(at.0.clamp(0, (end.0 - 1).max(0)))
    }

    /// Draws every frame from `from` up to (not including) `to` at the project's frame rate, on
    /// `threads` threads, and hands them to `on_frame` in order, however they were drawn.
    /// Stops at the first frame that cannot be drawn.
    pub fn play(
        &self,
        from: Flicks,
        to: Flicks,
        threads: usize,
        mut on_frame: impl FnMut(u64, Frame),
    ) -> Result<Played, RenderError> {
        let step = Flicks::from_frames(1, self.inputs.project.fps);
        let count = ((to.0 - from.0).max(0) / step.0.max(1)) as u64;
        let started = Instant::now();
        let next = Mutex::new(0_u64);
        let (sender, receiver) = mpsc::channel::<(u64, Duration, Result<Frame, RenderError>)>();
        let mut slowest = Duration::ZERO;
        let mut spent = Duration::ZERO;
        let mut failed = None;
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                let sender = sender.clone();
                let next = &next;
                scope.spawn(move || {
                    loop {
                        let index = {
                            let mut next = next.lock().unwrap_or_else(|e| e.into_inner());
                            if *next >= count {
                                return;
                            }
                            let index = *next;
                            *next += 1;
                            index
                        };
                        let at = Flicks(from.0 + index as i64 * step.0);
                        let drawing = Instant::now();
                        let frame = self.frame_at(at);
                        if sender.send((index, drawing.elapsed(), frame)).is_err() {
                            return;
                        }
                    }
                });
            }
            drop(sender);
            let mut waiting: BTreeMap<u64, Frame> = BTreeMap::new();
            let mut due = 0;
            for (index, took, frame) in receiver {
                slowest = slowest.max(took);
                spent += took;
                match frame {
                    Ok(frame) => {
                        waiting.insert(index, frame);
                    }
                    Err(e) => {
                        failed = Some(e);
                        // Stop the others: nothing more is wanted.
                        *next.lock().unwrap_or_else(|e| e.into_inner()) = count;
                        break;
                    }
                }
                while let Some(frame) = waiting.remove(&due) {
                    on_frame(due, frame);
                    due += 1;
                }
            }
        });
        if let Some(e) = failed {
            return Err(e);
        }
        Ok(Played {
            frames: count,
            seconds: started.elapsed().as_secs_f64(),
            slowest_ms: slowest.as_secs_f64() * 1000.0,
            mean_ms: if count == 0 {
                0.0
            } else {
                spent.as_secs_f64() * 1000.0 / count as f64
            },
        })
    }
}
