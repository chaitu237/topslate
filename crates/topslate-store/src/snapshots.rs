//! Named points a project can be taken back to.

use rusqlite::{OptionalExtension, params};
use topslate_core::{Command, EditError, Project, diff};
use ulid::Ulid;

use crate::error::StoreError;
use crate::store::{ProjectStore, now_ms, to_json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub id: String,
    pub name: String,
    pub revision: u64,
    pub created_at_ms: i64,
    /// What has changed since the snapshot, in one line.
    pub summary: String,
}

impl ProjectStore {
    /// Records the project as it is now under `name`.
    pub fn create_snapshot(&mut self, name: &str) -> Result<SnapshotInfo, StoreError> {
        let info = SnapshotInfo {
            id: Ulid::generate().to_string(),
            name: name.trim().to_string(),
            revision: self.revision,
            created_at_ms: now_ms(),
            summary: diff(&self.project, &self.project).summary(),
        };
        self.conn.execute(
            "INSERT INTO snapshots (id, name, revision, state_json, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                info.id,
                info.name,
                info.revision as i64,
                to_json(&self.project)?,
                info.created_at_ms
            ],
        )?;
        Ok(info)
    }

    /// All snapshots, newest first, each with what has changed since.
    pub fn snapshots(&self) -> Result<Vec<SnapshotInfo>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT id, name, revision, created_at_ms, state_json FROM snapshots
             ORDER BY created_at_ms DESC, id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, revision, created_at_ms, state_json) = row?;
            let then = parse_state(&id, &state_json)?;
            out.push(SnapshotInfo {
                id,
                name,
                revision: revision as u64,
                created_at_ms,
                summary: diff(&then, &self.project).summary(),
            });
        }
        Ok(out)
    }

    /// Puts the script back as it was at the snapshot, as one undoable edit.
    /// Markers and free tracks are left as they are now.
    pub fn restore_snapshot(&mut self, id: &str) -> Result<u64, StoreError> {
        let state_json: Option<String> = self
            .conn
            .query_row(
                "SELECT state_json FROM snapshots WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let state_json = state_json.ok_or_else(|| StoreError::SnapshotNotFound(id.to_string()))?;
        let then = parse_state(id, &state_json)?;
        let command = Command::ReplaceScript {
            title: then.title,
            fps: then.fps,
            aspect: then.aspect,
            scenes: then.sequence.scenes,
        };
        match self.apply(command, self.revision) {
            Err(StoreError::Edit(EditError::NoChange)) => Ok(self.revision),
            other => other,
        }
    }
}

fn parse_state(id: &str, state_json: &str) -> Result<Project, StoreError> {
    serde_json::from_str(state_json).map_err(|e| StoreError::Corrupt(format!("snapshot {id}: {e}")))
}
