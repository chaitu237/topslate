//! Media files, stored once each under the hash of their bytes.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use topslate_core::AssetHash;
use ulid::Ulid;

use crate::error::StoreError;
use crate::store::{ProjectStore, now_ms, to_json};

/// Where a media file came from. Kept for licensing and AI disclosure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetOrigin {
    Imported {
        original_path: String,
    },
    Generated {
        provider: String,
        model: String,
        prompt_version: String,
    },
}

/// One stored file, as listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredAsset {
    pub hash: AssetHash,
    /// The name the file had when it was first added.
    pub original_name: String,
    pub byte_len: u64,
    /// Where it first came from.
    pub origin: AssetOrigin,
    pub added_at_ms: i64,
}

const CHUNK: usize = 64 * 1024;

impl ProjectStore {
    /// Copies `source` into the project and returns the hash it is stored
    /// under. The file is read in small pieces, so its size does not matter.
    /// Importing the same bytes twice stores them once.
    pub fn import_asset(
        &mut self,
        source: &Path,
        origin: AssetOrigin,
    ) -> Result<AssetHash, StoreError> {
        let mut input = File::open(source)?;
        let media = self.dir.join("media");
        let incoming = media.join(format!(".incoming-{}", Ulid::generate()));

        let copied = copy_and_hash(&mut input, &incoming).and_then(|(hex, byte_len)| {
            let hash = AssetHash::parse(&hex)
                .ok_or_else(|| StoreError::Corrupt("hashing produced a bad name".to_string()))?;
            let stored = asset_file(&self.dir, &hash);
            if stored.is_file() {
                fs::remove_file(&incoming)?;
            } else {
                if let Some(parent) = stored.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&incoming, &stored)?;
            }
            Ok((hash, byte_len))
        });
        let (hash, byte_len) = match copied {
            Ok(done) => done,
            Err(e) => {
                let _ = fs::remove_file(&incoming);
                return Err(e);
            }
        };

        let original_name = source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let origin_json = to_json(&origin)?;
        let now = now_ms();
        // One transaction: the file's row and its provenance record appear together.
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO assets (hash, original_name, byte_len, origin_json, added_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                hash.as_str(),
                original_name,
                byte_len as i64,
                origin_json,
                now
            ],
        )?;
        // Every different source is kept; the same source twice adds nothing.
        tx.execute(
            "INSERT OR IGNORE INTO asset_origins (hash, origin_json, original_name, added_at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            params![hash.as_str(), origin_json, original_name, now],
        )?;
        tx.commit()?;
        Ok(hash)
    }

    /// Every source this file was added from, oldest first.
    pub fn asset_origins(&self, hash: &AssetHash) -> Result<Vec<AssetOrigin>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT origin_json FROM asset_origins WHERE hash = ?1
                 ORDER BY added_at_ms, rowid",
        )?;
        let rows = statement.query_map(params![hash.as_str()], |row| row.get::<_, String>(0))?;
        rows.map(|text| {
            serde_json::from_str(&text?)
                .map_err(|e| StoreError::Corrupt(format!("a provenance record: {e}")))
        })
        .collect()
    }

    /// Every stored file, oldest first.
    pub fn assets(&self) -> Result<Vec<StoredAsset>, StoreError> {
        let mut statement = self.conn.prepare(
            "SELECT hash, original_name, byte_len, origin_json, added_at_ms FROM assets
                 ORDER BY added_at_ms, rowid",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (hash, original_name, byte_len, origin, added_at_ms) = row?;
            Ok(StoredAsset {
                hash: AssetHash::parse(&hash)
                    .ok_or_else(|| StoreError::Corrupt(format!("a stored file's name: {hash}")))?,
                original_name,
                byte_len: u64::try_from(byte_len).unwrap_or(0),
                origin: serde_json::from_str(&origin)
                    .map_err(|e| StoreError::Corrupt(format!("a provenance record: {e}")))?,
                added_at_ms,
            })
        })
        .collect()
    }

    /// Finds an imported video by the name a spec uses for it (the name it was
    /// imported under, or its hash), with its length. The newest wins when two
    /// imports share a name.
    pub fn footage_file(&self, name: &str) -> Result<(AssetHash, topslate_core::Flicks), String> {
        let found = self
            .assets()
            .map_err(|e| e.to_string())?
            .into_iter()
            .rev()
            .find(|a| {
                matches!(a.origin, AssetOrigin::Imported { .. })
                    && (a.original_name == name || a.hash.as_str() == name)
            })
            .ok_or_else(|| {
                format!("`{name}` is not in the project; add it with `topslate import`")
            })?;
        let probe: serde_json::Value = self
            .probe_json(&found.hash)
            .map_err(|e| e.to_string())?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        match (probe["kind"].as_str(), probe["duration"].as_i64()) {
            (Some("video"), Some(length)) => Ok((found.hash, topslate_core::Flicks(length))),
            _ => Err(format!(
                "`{name}` is in the project but is not a video; add the video with `topslate import`"
            )),
        }
    }

    /// Where an imported file lives, if the project has it.
    pub fn asset_path(&self, hash: &AssetHash) -> Option<PathBuf> {
        let known = self
            .conn
            .query_row(
                "SELECT 1 FROM assets WHERE hash = ?1",
                params![hash.as_str()],
                |_| Ok(()),
            )
            .optional()
            .ok()
            .flatten()
            .is_some();
        let path = asset_file(&self.dir, hash);
        (known && path.is_file()).then_some(path)
    }
}

/// `media/ab/cdef…`: the first two characters of the hash name the folder.
/// `AssetHash` guarantees 64 hexadecimal characters, so this cannot leave `media/`.
fn asset_file(dir: &Path, hash: &AssetHash) -> PathBuf {
    let (folder, file) = hash.as_str().split_at(2);
    dir.join("media").join(folder).join(file)
}

fn copy_and_hash(input: &mut File, destination: &Path) -> Result<(String, u64), StoreError> {
    let mut output = File::create(destination)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    let mut total = 0u64;
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
        total += read as u64;
    }
    output.sync_all()?;
    let hex = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((hex, total))
}
