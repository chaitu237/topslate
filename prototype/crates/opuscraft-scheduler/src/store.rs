//! Persistent `StateStore` abstraction for the OpusCraft `treadle` workflow engine.
//!
//! Mirrors the `treadle` crate's persistence model (`StateStore`, `MemoryStateStore`,
//! SQLite `rusqlite` schema DDL, and explicit `approve_review` / `reject_review` human
//! gate transitions) so multi-stage productions survive process restarts cleanly.

use crate::dag::{LifecycleStageId, NodeExecutionState, ProductionWorkItem, TreadleError};
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Canonical SQLite DDL used when compiling with the `rusqlite` persistence backend.
pub const SQLITE_TREADLE_SCHEMA_DDL: &str = r#"
CREATE TABLE IF NOT EXISTS treadle_work_items (
    run_id TEXT PRIMARY KEY,
    bound_spec_sha256 TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS treadle_review_decisions (
    run_id TEXT NOT NULL,
    spec_sha256 TEXT NOT NULL,
    decision TEXT NOT NULL CHECK (decision IN ('approved', 'rejected')),
    reviewer TEXT NOT NULL,
    decided_at TEXT NOT NULL,
    PRIMARY KEY (run_id, spec_sha256)
);
"#;

#[async_trait]
pub trait StateStore: Send + Sync {
    async fn load_work_item(&self, run_id: &str) -> Result<Option<ProductionWorkItem>, TreadleError>;
    async fn save_work_item(&self, item: &ProductionWorkItem) -> Result<(), TreadleError>;

    /// First-class `treadle` human review approval hook (`approve_review`).
    async fn approve_review(
        &self,
        run_id: &str,
        reviewer: &str,
        expected_spec_sha256: &str,
    ) -> Result<ProductionWorkItem, TreadleError>;

    /// First-class `treadle` human review rejection hook (`reject_review`).
    async fn reject_review(
        &self,
        run_id: &str,
        reviewer: &str,
        reason: &str,
    ) -> Result<ProductionWorkItem, TreadleError>;
}

/// Thread-safe in-memory `StateStore` for embedded local runs and deterministic unit tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryStateStore {
    items: Arc<RwLock<HashMap<String, ProductionWorkItem>>>,
}

impl MemoryStateStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl StateStore for MemoryStateStore {
    async fn load_work_item(&self, run_id: &str) -> Result<Option<ProductionWorkItem>, TreadleError> {
        let guard = self.items.read().await;
        Ok(guard.get(run_id).cloned())
    }

    async fn save_work_item(&self, item: &ProductionWorkItem) -> Result<(), TreadleError> {
        let mut guard = self.items.write().await;
        guard.insert(item.run_id.clone(), item.clone());
        Ok(())
    }

    async fn approve_review(
        &self,
        run_id: &str,
        reviewer: &str,
        expected_spec_sha256: &str,
    ) -> Result<ProductionWorkItem, TreadleError> {
        let mut guard = self.items.write().await;
        let item = guard.get_mut(run_id).ok_or_else(|| TreadleError::StageFailure {
            stage: "human_approval",
            reason: format!("unknown work item `{run_id}`"),
        })?;

        if item.bound_spec_sha256 != expected_spec_sha256 {
            return Err(TreadleError::StageFailure {
                stage: "human_approval",
                reason: format!(
                    "spec digest mismatch during approve_review: item bound to {}, got {}",
                    &item.bound_spec_sha256[..12],
                    &expected_spec_sha256[..12.min(expected_spec_sha256.len())]
                ),
            });
        }

        item.human_approved_by = Some(reviewer.to_string());
        item.node_states.insert(
            LifecycleStageId::HumanApproval,
            NodeExecutionState::Completed {
                completed_at: Utc::now(),
                spec_sha256: expected_spec_sha256.to_string(),
            },
        );
        item.audit_trail.push(format!(
            "[human_approval] APPROVED via StateStore::approve_review by {reviewer}"
        ));

        Ok(item.clone())
    }

    async fn reject_review(
        &self,
        run_id: &str,
        reviewer: &str,
        reason: &str,
    ) -> Result<ProductionWorkItem, TreadleError> {
        let mut guard = self.items.write().await;
        let item = guard.get_mut(run_id).ok_or_else(|| TreadleError::StageFailure {
            stage: "human_approval",
            reason: format!("unknown work item `{run_id}`"),
        })?;

        item.node_states.insert(
            LifecycleStageId::HumanApproval,
            NodeExecutionState::Failed {
                error: format!("Rejected by {reviewer}: {reason}"),
            },
        );
        item.audit_trail.push(format!(
            "[human_approval] REJECTED by {reviewer}: {reason}"
        ));

        Ok(item.clone())
    }
}
