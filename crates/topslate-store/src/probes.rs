//! Facts gathered around a project that are not edits: what the media helper
//! reported about each file, and the latest research result. Both are stored
//! as JSON text written by the crates that own those types.

use rusqlite::{OptionalExtension, params};
use topslate_core::AssetHash;

use crate::error::StoreError;
use crate::store::ProjectStore;

impl ProjectStore {
    pub fn put_probe_json(&mut self, asset: &AssetHash, json: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO asset_probe (hash, probe_json) VALUES (?1, ?2)",
            params![asset.as_str(), json],
        )?;
        Ok(())
    }

    pub fn probe_json(&self, asset: &AssetHash) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT probe_json FROM asset_probe WHERE hash = ?1",
                params![asset.as_str()],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Keeps the latest research result, replacing any earlier one.
    pub fn put_research_json(&mut self, json: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO research (id, research_json) VALUES (1, ?1)",
            params![json],
        )?;
        Ok(())
    }

    pub fn research_json(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT research_json FROM research WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }
}
