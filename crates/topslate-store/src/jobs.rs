//! The record of every slow or paid piece of work: what was asked, what it
//! cost, how it ended. Behaviour (retries, spend caps) lives in `topslate-jobs`;
//! this is only the durable table.

use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use topslate_core::Micros;

use crate::error::StoreError;
use crate::store::ProjectStore;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    /// Stopped before spending, because a spend cap would be crossed.
    WaitingForApproval,
    /// Started at the provider, which is making it; waited for, never started again.
    Submitted,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::WaitingForApproval => "waiting_for_approval",
            JobState::Submitted => "submitted",
            JobState::Succeeded => "succeeded",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }

    fn parse(text: &str) -> Option<JobState> {
        [
            JobState::Queued,
            JobState::Running,
            JobState::WaitingForApproval,
            JobState::Submitted,
            JobState::Succeeded,
            JobState::Failed,
            JobState::Cancelled,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRow {
    pub id: String,
    pub kind: String,
    pub state: JobState,
    /// Two jobs with the same key ask for exactly the same thing.
    pub idempotency_key: String,
    pub request_json: String,
    pub result_json: Option<String>,
    pub error: Option<String>,
    pub attempts: u32,
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
    pub estimated: Micros,
    pub actual: Option<Micros>,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub finished_at_ms: Option<i64>,
    /// The provider's own id for the job, once it was started there.
    pub remote_id: Option<String>,
}

const COLUMNS: &str = "id, kind, state, idempotency_key, request_json, result_json, error, \
     attempts, provider, model, prompt_version, estimated_micros, actual_micros, \
     created_at_ms, started_at_ms, finished_at_ms, remote_id";

fn from_row(row: &Row<'_>) -> rusqlite::Result<(JobRow, String)> {
    let state: String = row.get(2)?;
    Ok((
        JobRow {
            id: row.get(0)?,
            kind: row.get(1)?,
            state: JobState::Queued,
            idempotency_key: row.get(3)?,
            request_json: row.get(4)?,
            result_json: row.get(5)?,
            error: row.get(6)?,
            attempts: row.get(7)?,
            provider: row.get(8)?,
            model: row.get(9)?,
            prompt_version: row.get(10)?,
            estimated: Micros(row.get(11)?),
            actual: row.get::<_, Option<i64>>(12)?.map(Micros),
            created_at_ms: row.get(13)?,
            started_at_ms: row.get(14)?,
            finished_at_ms: row.get(15)?,
            remote_id: row.get(16)?,
        },
        state,
    ))
}

fn with_state((mut row, state): (JobRow, String)) -> Result<JobRow, StoreError> {
    row.state = JobState::parse(&state)
        .ok_or_else(|| StoreError::Corrupt(format!("unknown job state `{state}`")))?;
    Ok(row)
}

impl ProjectStore {
    /// Saves a job, replacing any earlier row with the same id. Jobs are not
    /// edits: the project revision and the undo history are untouched.
    pub fn put_job(&mut self, row: &JobRow) -> Result<(), StoreError> {
        self.conn.execute(
            &format!(
                "INSERT OR REPLACE INTO jobs ({COLUMNS})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)"
            ),
            params![
                row.id,
                row.kind,
                row.state.as_str(),
                row.idempotency_key,
                row.request_json,
                row.result_json,
                row.error,
                row.attempts,
                row.provider,
                row.model,
                row.prompt_version,
                row.estimated.0,
                row.actual.map(|m| m.0),
                row.created_at_ms,
                row.started_at_ms,
                row.finished_at_ms,
                row.remote_id,
            ],
        )?;
        Ok(())
    }

    pub fn job(&self, id: &str) -> Result<Option<JobRow>, StoreError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM jobs WHERE id = ?1"),
                params![id],
                from_row,
            )
            .optional()?
            .map(with_state)
            .transpose()
    }

    /// Every job, oldest first.
    pub fn jobs(&self) -> Result<Vec<JobRow>, StoreError> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM jobs ORDER BY created_at_ms, rowid"
        ))?;
        let rows = statement.query_map([], from_row)?;
        rows.map(|row| with_state(row?)).collect()
    }

    /// The most recent finished job that asked for exactly this, if any. Its
    /// result can be used again instead of paying a second time.
    pub fn succeeded_job_with_key(&self, key: &str) -> Result<Option<JobRow>, StoreError> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM jobs
                     WHERE idempotency_key = ?1 AND state = 'succeeded'
                     ORDER BY finished_at_ms DESC, rowid DESC LIMIT 1"
                ),
                params![key],
                from_row,
            )
            .optional()?
            .map(with_state)
            .transpose()
    }

    /// Jobs that were running when the program last stopped go back in the
    /// queue. Returns how many.
    /// Jobs started at a provider and not yet collected, oldest first.
    pub fn submitted_jobs(&self) -> Result<Vec<JobRow>, StoreError> {
        Ok(self
            .jobs()?
            .into_iter()
            .filter(|j| j.state == JobState::Submitted)
            .collect())
    }

    pub fn requeue_interrupted_jobs(&mut self) -> Result<u32, StoreError> {
        let changed = self.conn.execute(
            "UPDATE jobs SET state = 'queued', started_at_ms = NULL WHERE state = 'running'",
            [],
        )?;
        Ok(changed as u32)
    }

    /// Money this project has spent or is in the middle of spending: the
    /// actual cost of finished jobs plus the estimate of running ones, and what
    /// a job that failed or was stopped after a provider started it was counted at.
    pub fn committed_spend(&self) -> Result<Micros, StoreError> {
        let total: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(CASE
                 WHEN state = 'succeeded' THEN COALESCE(actual_micros, estimated_micros)
                 WHEN state IN ('running', 'submitted') THEN estimated_micros
                 ELSE COALESCE(actual_micros, 0) END), 0)
             FROM jobs",
            [],
            |row| row.get(0),
        )?;
        Ok(Micros(total))
    }
}
