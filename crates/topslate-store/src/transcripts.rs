//! Word timings, kept per voice recording. They describe a sound file, not
//! an edit, so they stay out of the project state and the undo history.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use topslate_core::{AssetHash, WordCue};

use crate::error::StoreError;
use crate::store::{ProjectStore, to_json};

/// Where a recording's word timings came from.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptSource {
    /// Heard in the recording by a transcriber.
    Transcribed,
    /// Spread evenly over the recording's length from the script.
    Estimated,
}

impl TranscriptSource {
    fn as_str(self) -> &'static str {
        match self {
            TranscriptSource::Transcribed => "transcribed",
            TranscriptSource::Estimated => "estimated",
        }
    }
}

impl ProjectStore {
    pub fn put_transcript(
        &mut self,
        voice: &AssetHash,
        cues: &[WordCue],
        source: TranscriptSource,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO transcripts (asset_hash, cues_json, source) VALUES (?1, ?2, ?3)",
            params![voice.as_str(), to_json(&cues)?, source.as_str()],
        )?;
        Ok(())
    }

    pub fn transcript(
        &self,
        voice: &AssetHash,
    ) -> Result<Option<(Vec<WordCue>, TranscriptSource)>, StoreError> {
        let found: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT cues_json, source FROM transcripts WHERE asset_hash = ?1",
                params![voice.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((json, source)) = found else {
            return Ok(None);
        };
        let cues = serde_json::from_str(&json)
            .map_err(|e| StoreError::Corrupt(format!("word timings: {e}")))?;
        let source = match source.as_str() {
            "transcribed" => TranscriptSource::Transcribed,
            "estimated" => TranscriptSource::Estimated,
            other => {
                return Err(StoreError::Corrupt(format!(
                    "unknown transcript source `{other}`"
                )));
            }
        };
        Ok(Some((cues, source)))
    }
}
