//! Running jobs.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::future::Future;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use std::time::Duration;
use topslate_core::{AssetHash, Micros};

use tokio::sync::broadcast;
use topslate_providers::{Poll, ProviderError};
use topslate_secrets::Redactor;
use topslate_store::{JobRow, JobState, ProjectStore};
use ulid::Ulid;

use crate::gate::{Gate, Slot};
use crate::{
    Caps, DayLedger, Done, JobError, JobEvent, JobSpec, Outcome, Pause, Retry, Schedule,
    idempotency_key,
};

/// The first half of a job, done.
enum Begun {
    Reused(Outcome),
    Started {
        row: Box<JobRow>,
        gate: Arc<Gate>,
        slot: Slot,
        estimate: Micros,
    },
}

pub struct Runner {
    store: Arc<Mutex<ProjectStore>>,
    caps: Caps,
    ledger: Arc<dyn DayLedger>,
    pause: Arc<dyn Pause>,
    redactor: Redactor,
    retry: Retry,
    schedule: Schedule,
    /// One gate for each model of each provider.
    gates: Mutex<HashMap<(String, String), Arc<Gate>>>,
    /// Extra spending the person has approved during this run.
    extra: Mutex<Micros>,
    /// Estimates of jobs running now that the day ledger has not seen yet.
    in_flight: Mutex<Micros>,
    cancelled: AtomicBool,
    events: broadcast::Sender<JobEvent>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

impl Runner {
    pub fn new(
        store: Arc<Mutex<ProjectStore>>,
        caps: Caps,
        ledger: Arc<dyn DayLedger>,
        pause: Arc<dyn Pause>,
        redactor: Redactor,
        schedule: Schedule,
    ) -> Runner {
        Runner {
            store,
            caps,
            ledger,
            pause,
            redactor,
            retry: Retry::default(),
            schedule,
            gates: Mutex::new(HashMap::new()),
            extra: Mutex::new(Micros::ZERO),
            in_flight: Mutex::new(Micros::ZERO),
            cancelled: AtomicBool::new(false),
            events: broadcast::channel(1_024).0,
        }
    }

    pub fn events(&self) -> broadcast::Receiver<JobEvent> {
        self.events.subscribe()
    }

    /// Raises both caps by `amount` for the rest of this run.
    pub fn approve_extra(&self, amount: Micros) {
        *self.extra.lock().unwrap_or_else(|p| p.into_inner()) += amount;
    }

    /// Stops jobs that have not started their call yet.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Puts jobs a stopped program left running back in the queue.
    pub fn resume(&self) -> Result<u32, JobError> {
        Ok(self.lock_store().requeue_interrupted_jobs()?)
    }

    /// The first cap that spending `estimate` more would cross, as
    /// (spent so far, the cap, which one).
    fn over_a_cap(
        &self,
        store: &ProjectStore,
        in_flight: Micros,
        estimate: Micros,
    ) -> Result<Option<(Micros, Micros, &'static str)>, JobError> {
        let extra = *self.extra.lock().unwrap_or_else(|p| p.into_inner());
        let committed = store.committed_spend()?;
        let project_cap = self.caps.project + extra;
        if committed + estimate > project_cap {
            return Ok(Some((committed, project_cap, "project")));
        }
        let day_committed = self.ledger.spent_today()? + in_flight;
        let day_cap = self.caps.day + extra;
        if day_committed + estimate > day_cap {
            return Ok(Some((day_committed, day_cap, "day")));
        }
        Ok(None)
    }

    /// Whether `estimate` more could be spent without crossing a cap.
    /// Records nothing; used to stop before a whole batch of paid work.
    pub fn check_budget(&self, estimate: Micros) -> Result<(), JobError> {
        let store = self.lock_store();
        let in_flight = *self.in_flight.lock().unwrap_or_else(|p| p.into_inner());
        match self.over_a_cap(&store, in_flight, estimate)? {
            Some((committed, cap, which)) => Err(JobError::NeedsApproval {
                estimate,
                committed,
                cap,
                which,
            }),
            None => Ok(()),
        }
    }

    /// A result that names a stored file is usable only while the project still has that file.
    fn result_is_usable(&self, result: &serde_json::Value) -> bool {
        match result.get("asset") {
            None => true,
            Some(named) => named
                .as_str()
                .and_then(AssetHash::parse)
                .is_some_and(|hash| self.lock_store().asset_path(&hash).is_some()),
        }
    }

    fn lock_store(&self) -> std::sync::MutexGuard<'_, ProjectStore> {
        self.store.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn emit(&self, event: JobEvent) {
        let _ = self.events.send(event);
    }

    /// Appends one line to the job's log, with secrets removed.
    fn log(&self, id: &str, line: serde_json::Value) {
        let path = self.lock_store().logs_dir().join(format!("{id}.jsonl"));
        let text = self.redactor.redact(&line.to_string());
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{text}");
        }
    }

    fn save(&self, row: &JobRow) -> Result<(), JobError> {
        Ok(self.lock_store().put_job(row)?)
    }

    /// Each model has its own gate, so a slow or held-up model never keeps another waiting.
    fn gate_for(&self, provider: &str, model: &str) -> Arc<Gate> {
        self.gates
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry((provider.to_string(), model.to_string()))
            .or_insert_with(|| {
                let per_minute = self.schedule.per_minute.get(model).copied().unwrap_or(0);
                Arc::new(Gate::new(self.schedule.at_once, per_minute))
            })
            .clone()
    }

    /// Runs one job: reuses an earlier identical result, checks the caps,
    /// waits its turn, calls `work` with retries, and records the outcome.
    pub async fn run<F, Fut>(&self, spec: JobSpec, work: F) -> Result<Outcome, JobError>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Done, ProviderError>>,
    {
        let (mut row, gate, slot, estimate) = match self.begin(&spec).await? {
            Begun::Reused(outcome) => return Ok(outcome),
            Begun::Started {
                row,
                gate,
                slot,
                estimate,
            } => (*row, gate, slot, estimate),
        };
        let result = self.attempt(&mut row, &work, &gate, slot).await;
        self.finish(&mut row, result, estimate, false)
    }

    /// Runs one job that a provider makes slowly: `submit` starts it and answers the provider's own
    /// id, which is saved before any waiting, so the job is never started twice; `poll` is asked
    /// every `every` until it is ready, then `fetch` collects it. Stopped by `cancel`, failed after
    /// the start, or waited for longer than `give_up`, it is counted at its estimate, because the
    /// provider may have charged for it.
    #[allow(clippy::too_many_arguments)]
    pub async fn run_slow<S, SF, P, PF, G, GF>(
        &self,
        spec: JobSpec,
        submit: S,
        poll: P,
        fetch: G,
        every: Duration,
        give_up: Duration,
    ) -> Result<Outcome, JobError>
    where
        S: Fn() -> SF,
        SF: Future<Output = Result<String, ProviderError>>,
        P: Fn(String) -> PF,
        PF: Future<Output = Result<Poll, ProviderError>>,
        G: Fn(String) -> GF,
        GF: Future<Output = Result<Done, ProviderError>>,
    {
        let (mut row, gate, slot, estimate) = match self.begin(&spec).await? {
            Begun::Reused(outcome) => return Ok(outcome),
            Begun::Started {
                row,
                gate,
                slot,
                estimate,
            } => (*row, gate, slot, estimate),
        };
        let start = || async {
            submit().await.map(|remote| Done {
                result: serde_json::json!({ "remote": remote }),
                record: None,
            })
        };
        let started = self.attempt(&mut row, &start, &gate, slot).await;
        let remote = match started {
            Ok(done) => done.result["remote"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            // Not started: nothing was charged.
            Err(e) => return self.finish(&mut row, Err(e), estimate, false),
        };
        row.remote_id = Some(remote.clone());
        row.state = JobState::Submitted;
        self.save(&row)?;
        self.log(
            &row.id,
            serde_json::json!({ "at": now_ms(), "state": "submitted", "remote": remote }),
        );
        let result = self
            .wait_slow(&mut row, &remote, &poll, &fetch, every, give_up)
            .await;
        self.finish(&mut row, result, estimate, true)
    }

    /// Finishes a job a stopped program left started at the provider (`ProjectStore::submitted_jobs`):
    /// it is waited for and collected, never started again.
    pub async fn resume_slow<P, PF, G, GF>(
        &self,
        mut row: JobRow,
        poll: P,
        fetch: G,
        every: Duration,
        give_up: Duration,
    ) -> Result<Outcome, JobError>
    where
        P: Fn(String) -> PF,
        PF: Future<Output = Result<Poll, ProviderError>>,
        G: Fn(String) -> GF,
        GF: Future<Output = Result<Done, ProviderError>>,
    {
        let Some(remote) = row
            .remote_id
            .clone()
            .filter(|_| row.state == JobState::Submitted)
        else {
            return Err(JobError::Failed(format!(
                "job {} is not waiting at a provider",
                row.id
            )));
        };
        let estimate = row.estimated;
        *self.in_flight.lock().unwrap_or_else(|p| p.into_inner()) += estimate;
        self.log(
            &row.id,
            serde_json::json!({ "at": now_ms(), "state": "resumed", "remote": remote }),
        );
        let result = self
            .wait_slow(&mut row, &remote, &poll, &fetch, every, give_up)
            .await;
        self.finish(&mut row, result, estimate, true)
    }

    /// Checks until ready, then collects. `Err(None)` means cancelled.
    async fn wait_slow<P, PF, G, GF>(
        &self,
        row: &mut JobRow,
        remote: &str,
        poll: &P,
        fetch: &G,
        every: Duration,
        give_up: Duration,
    ) -> Result<Done, Option<ProviderError>>
    where
        P: Fn(String) -> PF,
        PF: Future<Output = Result<Poll, ProviderError>>,
        G: Fn(String) -> GF,
        GF: Future<Output = Result<Done, ProviderError>>,
    {
        let began = std::time::Instant::now();
        let mut blips = 0;
        loop {
            if self.is_cancelled() {
                return Err(None);
            }
            if began.elapsed() > give_up {
                return Err(Some(ProviderError::ServerBusy(format!(
                    "it was not ready after {} seconds of waiting",
                    give_up.as_secs()
                ))));
            }
            self.pause.wait(every).await;
            if self.is_cancelled() {
                return Err(None);
            }
            match poll(remote.to_string()).await {
                Ok(Poll::Waiting) => {}
                Ok(Poll::Ready) => break,
                Ok(Poll::Failed(why)) => return Err(Some(ProviderError::Rejected(why))),
                // A connection that drops while waiting is tried again, a few times.
                Err(e) if e.retryable() && blips < self.retry.attempts => blips += 1,
                Err(e) => return Err(Some(e)),
            }
        }
        let mut tries = 0;
        loop {
            tries += 1;
            row.attempts += 1;
            match fetch(remote.to_string()).await {
                Ok(done) => return Ok(done),
                Err(e) if e.retryable() && tries < self.retry.attempts => {
                    let wait =
                        self.retry.waits[(tries as usize - 1).min(self.retry.waits.len() - 1)];
                    self.pause.wait(wait).await;
                }
                Err(e) => return Err(Some(e)),
            }
        }
    }

    /// The first half of a job: an earlier result to reuse, or a new record that has passed the caps
    /// and holds its place in the model's gate.
    async fn begin(&self, spec: &JobSpec) -> Result<Begun, JobError> {
        let key = idempotency_key(spec);
        let earlier = self.lock_store().succeeded_job_with_key(&key)?;
        if let Some(row) = earlier {
            let result: serde_json::Value = row
                .result_json
                .as_deref()
                .and_then(|text| serde_json::from_str(text).ok())
                .unwrap_or(serde_json::Value::Null);
            // An earlier result is only worth reusing while the file it names is still there.
            if self.result_is_usable(&result) {
                self.emit(JobEvent::Reused { id: row.id.clone() });
                return Ok(Begun::Reused(Outcome {
                    id: row.id,
                    result,
                    cost: Micros::ZERO,
                    reused: true,
                }));
            }
        }

        let mut row = JobRow {
            id: Ulid::generate().to_string(),
            kind: spec.kind.as_str().to_string(),
            state: JobState::Queued,
            idempotency_key: key,
            request_json: spec.request.to_string(),
            result_json: None,
            error: None,
            attempts: 0,
            provider: spec.provider.clone(),
            model: spec.model.clone(),
            prompt_version: spec.prompt_version.clone(),
            estimated: spec.estimate.cost,
            actual: None,
            created_at_ms: now_ms(),
            started_at_ms: None,
            finished_at_ms: None,
            remote_id: None,
        };
        let id = row.id.clone();
        self.save(&row)?;
        self.emit(JobEvent::Queued {
            id: id.clone(),
            kind: spec.kind,
        });
        self.log(&id, serde_json::json!({ "at": now_ms(), "state": "queued", "kind": spec.kind.as_str(), "model": spec.model, "estimate": spec.estimate.cost }));

        let gate = self.gate_for(&spec.provider, &spec.model);
        let slot = gate.enter(self.pause.as_ref(), false).await;
        if self.is_cancelled() {
            drop(slot);
            return self.finish_cancelled(&mut row).map(Begun::Reused);
        }

        // The cap check and the switch to "running" happen together, so two
        // jobs cannot both squeeze under the same cap.
        let estimate = spec.estimate.cost;
        {
            let mut store = self.lock_store();
            let mut in_flight = self.in_flight.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((committed, cap, which)) = self.over_a_cap(&store, *in_flight, estimate)? {
                drop(in_flight);
                row.state = JobState::WaitingForApproval;
                drop(store);
                self.save(&row)?;
                self.emit(JobEvent::NeedsApproval {
                    id: id.clone(),
                    estimate,
                    committed,
                    cap,
                    which,
                });
                self.log(&id, serde_json::json!({ "at": now_ms(), "state": "waiting_for_approval", "which": which, "estimate": estimate, "committed": committed, "cap": cap }));
                return Err(JobError::NeedsApproval {
                    estimate,
                    committed,
                    cap,
                    which,
                });
            }
            // Saved as running while the caps are still held: the next job's check
            // then sees this one's estimate, never a gap between check and record.
            row.state = JobState::Running;
            row.started_at_ms = Some(now_ms());
            store.put_job(&row)?;
            *in_flight += estimate;
        }
        self.emit(JobEvent::Started { id: id.clone() });
        self.log(
            &id,
            serde_json::json!({ "at": now_ms(), "state": "running" }),
        );

        Ok(Begun::Started {
            row: Box::new(row),
            gate,
            slot,
            estimate,
        })
    }

    /// The second half: records how the job ended. `charged` says the provider may have charged
    /// even if it did not finish (a slow job after its start): then a failure or a cancel is
    /// counted at the estimate.
    fn finish(
        &self,
        row: &mut JobRow,
        result: Result<Done, Option<ProviderError>>,
        estimate: Micros,
        charged: bool,
    ) -> Result<Outcome, JobError> {
        let id = row.id.clone();
        row.finished_at_ms = Some(now_ms());
        let release = || *self.in_flight.lock().unwrap_or_else(|p| p.into_inner()) -= estimate;
        match result {
            Ok(done) => {
                let reported = done.record.as_ref().map_or(Micros::ZERO, |r| r.cost);
                // A slow job is counted at its estimate unless the provider reports more: many
                // report nothing, and an estimate is never low.
                let cost = if charged {
                    reported.max(estimate)
                } else {
                    reported
                };
                row.state = JobState::Succeeded;
                row.actual = Some(cost);
                row.result_json = Some(done.result.to_string());
                if let Some(record) = &done.record {
                    row.model = record.model.clone();
                }
                // Today's total is written before the in-flight estimate is dropped, so the
                // day cap never sees a moment when this job is counted nowhere.
                let added = self.ledger.add(cost);
                release();
                added?;
                self.save(row)?;
                self.emit(JobEvent::Succeeded {
                    id: id.clone(),
                    cost,
                });
                self.log(&id, serde_json::json!({ "at": now_ms(), "state": "succeeded", "cost": cost, "attempts": row.attempts }));
                Ok(Outcome {
                    id,
                    result: done.result,
                    cost,
                    reused: false,
                })
            }
            Err(None) => {
                if charged {
                    row.actual = Some(estimate);
                    let added = self.ledger.add(estimate);
                    release();
                    added?;
                } else {
                    release();
                }
                self.finish_cancelled(row)
            }
            Err(Some(error)) => {
                if charged {
                    row.actual = Some(estimate);
                    let added = self.ledger.add(estimate);
                    release();
                    added?;
                } else {
                    release();
                }
                let reason = self.redactor.redact(&error.to_string());
                row.state = JobState::Failed;
                row.error = Some(reason.clone());
                self.save(row)?;
                self.emit(JobEvent::Failed {
                    id: id.clone(),
                    reason: reason.clone(),
                });
                self.log(&id, serde_json::json!({ "at": now_ms(), "state": "failed", "reason": reason, "attempts": row.attempts }));
                Err(JobError::Failed(reason))
            }
        }
    }

    /// Calls `work`, retrying what is worth retrying. `Err(None)` means cancelled.
    /// The job's place in the gate is given back while it waits to try again.
    async fn attempt<F, Fut>(
        &self,
        row: &mut JobRow,
        work: &F,
        gate: &Arc<Gate>,
        mut slot: Slot,
    ) -> Result<Done, Option<ProviderError>>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Done, ProviderError>>,
    {
        loop {
            if self.is_cancelled() {
                return Err(None);
            }
            row.attempts += 1;
            let result = work().await;
            let wait = match &result {
                Err(ProviderError::RateLimited {
                    retry_after: Some(after),
                }) => (*after).min(self.retry.longest),
                _ => self.retry.waits[(row.attempts as usize - 1).min(self.retry.waits.len() - 1)],
            };
            match &result {
                Ok(_) => gate.clean(),
                Err(ProviderError::RateLimited { .. }) => gate.slow_down(slot.started, wait),
                Err(_) => {}
            }
            match result {
                Ok(done) => return Ok(done),
                Err(error) if error.retryable() && row.attempts < self.retry.attempts => {
                    let reason = self.redactor.redact(&error.to_string());
                    self.emit(JobEvent::Retrying {
                        id: row.id.clone(),
                        attempt: row.attempts,
                        wait_ms: wait.as_millis() as u64,
                    });
                    self.log(&row.id, serde_json::json!({ "at": now_ms(), "state": "retrying", "attempt": row.attempts, "wait_ms": wait.as_millis() as u64, "reason": reason }));
                    drop(slot);
                    self.pause.wait(wait).await;
                    slot = gate.enter(self.pause.as_ref(), true).await;
                }
                Err(error) => return Err(Some(error)),
            }
        }
    }

    fn finish_cancelled(&self, row: &mut JobRow) -> Result<Outcome, JobError> {
        row.state = JobState::Cancelled;
        row.finished_at_ms = Some(now_ms());
        self.save(row)?;
        self.emit(JobEvent::Cancelled { id: row.id.clone() });
        self.log(
            &row.id,
            serde_json::json!({ "at": now_ms(), "state": "cancelled" }),
        );
        Err(JobError::Cancelled)
    }
}
