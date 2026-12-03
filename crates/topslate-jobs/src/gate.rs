//! One gate per model: how many calls may run at once, how far apart they
//! start, and how long to hold off after the provider says "slow down".

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

use crate::Pause;

/// Clean calls needed before one more call is allowed to run at once.
const CLEAN_CALLS_TO_RAISE: u32 = 10;

pub(crate) struct Gate {
    state: Mutex<State>,
    freed: Notify,
    most: usize,
    /// Time between two starts; zero when the model's limit is not known.
    spacing: Duration,
}

struct State {
    allowed: usize,
    running: usize,
    clean: u32,
    /// The earliest moment the next call may start, from the spacing.
    next_start: Instant,
    /// No call starts before this: the provider asked for a wait.
    hold_until: Instant,
    /// When `allowed` was last cut. Calls begun before it are the same burst
    /// and do not cut it again.
    last_cut: Option<Instant>,
}

/// A place in a gate. Gives it back when dropped.
pub(crate) struct Slot {
    gate: Arc<Gate>,
    pub started: Instant,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.gate.lock().running -= 1;
        self.gate.freed.notify_waiters();
    }
}

impl Gate {
    pub fn new(most: usize, per_minute: u32) -> Gate {
        let most = most.max(1);
        let now = Instant::now();
        Gate {
            state: Mutex::new(State {
                allowed: most,
                running: 0,
                clean: 0,
                next_start: now,
                hold_until: now,
                last_cut: None,
            }),
            freed: Notify::new(),
            most,
            spacing: match per_minute {
                0 => Duration::ZERO,
                n => Duration::from_secs(60) / n,
            },
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Waits for a place, then for the call's turn. `waited` is true for a job
    /// that has just sat out the provider's wait itself and need not sit it out twice.
    pub async fn enter(self: &Arc<Gate>, pause: &dyn Pause, waited: bool) -> Slot {
        loop {
            let freed = self.freed.notified();
            tokio::pin!(freed);
            // Listening starts before the look, so a place freed in between is not missed.
            freed.as_mut().enable();
            let turn = {
                let mut state = self.lock();
                if state.running < state.allowed {
                    state.running += 1;
                    let now = Instant::now();
                    let mut at = now.max(state.next_start);
                    if !waited {
                        at = at.max(state.hold_until);
                    }
                    state.next_start = at + self.spacing;
                    Some((at, at - now))
                } else {
                    None
                }
            };
            match turn {
                Some((started, wait)) => {
                    let slot = Slot {
                        gate: self.clone(),
                        started,
                    };
                    if !wait.is_zero() {
                        pause.wait(wait).await;
                    }
                    return slot;
                }
                None => freed.await,
            }
        }
    }

    /// The provider said "slow down" to a call that started at `started`:
    /// half as many may run at once, and none starts before `wait` is over.
    pub fn slow_down(&self, started: Instant, wait: Duration) {
        let mut state = self.lock();
        let now = Instant::now();
        if state.last_cut.is_none_or(|cut| started >= cut) {
            state.allowed = (state.allowed / 2).max(1);
            state.last_cut = Some(now);
        }
        state.clean = 0;
        state.hold_until = state.hold_until.max(now + wait);
    }

    /// A call finished without being told to slow down.
    pub fn clean(&self) {
        let mut state = self.lock();
        state.clean += 1;
        if state.clean >= CLEAN_CALLS_TO_RAISE && state.allowed < self.most {
            state.allowed += 1;
            state.clean = 0;
            drop(state);
            self.freed.notify_waiters();
        }
    }
}
