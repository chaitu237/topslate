//! Undo and redo.

use rusqlite::params;
use topslate_core::Command;

use crate::error::StoreError;
use crate::store::{HistoryChange, ProjectStore, Step};

impl ProjectStore {
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor < self.history_len
    }

    /// Takes back the most recent edit. Returns `false` when there is none.
    pub fn undo(&mut self) -> Result<bool, StoreError> {
        if !self.can_undo() {
            return Ok(false);
        }
        let inverse = self.history_command(self.cursor, "inverse_json")?;
        self.step_history(&inverse, self.cursor - 1)?;
        Ok(true)
    }

    /// Re-applies the most recently undone edit. Returns `false` when there is none.
    pub fn redo(&mut self) -> Result<bool, StoreError> {
        if !self.can_redo() {
            return Ok(false);
        }
        let command = self.history_command(self.cursor + 1, "command_json")?;
        self.step_history(&command, self.cursor + 1)?;
        Ok(true)
    }

    fn history_command(&self, seq: u64, column: &str) -> Result<Command, StoreError> {
        let sql = format!("SELECT {column} FROM history WHERE seq = ?1");
        let json: String = self
            .conn
            .query_row(&sql, params![seq as i64], |row| row.get(0))?;
        serde_json::from_str(&json)
            .map_err(|e| StoreError::Corrupt(format!("history entry {seq}: {e}")))
    }

    fn step_history(&mut self, command: &Command, cursor: u64) -> Result<(), StoreError> {
        let applied = topslate_core::apply(&self.project, command)?;
        let spec = applied.touches_script.then(|| {
            let mut spec = self.spec.clone();
            spec.update_from_project(&applied.project);
            spec
        });
        self.commit(
            self.revision,
            Step {
                project: applied.project,
                write_spec_file: spec.is_some(),
                spec,
                history: HistoryChange::MoveCursor { to: cursor },
            },
        )?;
        Ok(())
    }
}
