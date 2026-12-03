//! Creating, opening and editing a project folder.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use topslate_core::{Command, Project};
use topslate_spec::VideoSpec;

use crate::error::StoreError;
use crate::schema::{
    CREATE_V1, DB_FILE, META_BRIEF_DIGEST, META_HISTORY_CURSOR, META_SCHEMA_VERSION,
    META_SCRIPT_DIGEST, META_SPEC_MARKDOWN, SCHEMA_VERSION, SPEC_FILE, SUBFOLDERS, UPGRADE_TO_V2,
    UPGRADE_TO_V3, UPGRADE_TO_V4,
};
use crate::spec_sync::SpecStatus;

/// An open project. Holds the current state in memory and writes every edit
/// to disk before returning.
pub struct ProjectStore {
    pub(crate) dir: PathBuf,
    pub(crate) conn: Connection,
    pub(crate) project: Project,
    pub(crate) spec: VideoSpec,
    pub(crate) revision: u64,
    /// How many history entries are currently applied.
    pub(crate) cursor: u64,
    /// How many history entries exist, applied or undone.
    pub(crate) history_len: u64,
}

/// What one committed step changes.
pub(crate) struct Step {
    pub project: Project,
    /// The spec to hold from now on, when the step changes it.
    pub spec: Option<VideoSpec>,
    /// Whether the spec file on disk must be rewritten to match `spec`.
    pub write_spec_file: bool,
    pub history: HistoryChange,
}

pub(crate) enum HistoryChange {
    /// A new edit: drop anything undone, then append.
    Append {
        command: Box<Command>,
        inverse: Box<Command>,
    },
    /// Undo or redo: only the cursor moves.
    MoveCursor { to: u64 },
    /// Nothing about the edit history changes.
    Keep,
}

impl ProjectStore {
    /// Creates a new project folder at `dir`, which must not exist yet.
    pub fn create(dir: &Path, spec: &VideoSpec) -> Result<ProjectStore, StoreError> {
        if dir.exists() {
            return Err(StoreError::AlreadyExists(dir.to_path_buf()));
        }
        fs::create_dir_all(dir)?;
        for sub in SUBFOLDERS {
            fs::create_dir(dir.join(sub))?;
        }
        let markdown = spec.to_markdown();
        write_atomic(&dir.join(SPEC_FILE), markdown.as_bytes())?;

        // A new project has no imported videos yet, so a spec with footage is refused here.
        let project = spec.new_project(&topslate_spec::no_files)?;
        let mut conn = connect(&dir.join(DB_FILE))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let tx = conn.transaction()?;
        tx.execute_batch(CREATE_V1)?;
        tx.execute_batch(UPGRADE_TO_V2)?;
        tx.execute_batch(UPGRADE_TO_V3)?;
        tx.execute_batch(UPGRADE_TO_V4)?;
        set_meta(&tx, META_SCHEMA_VERSION, &SCHEMA_VERSION.to_string())?;
        set_meta(&tx, META_HISTORY_CURSOR, "0")?;
        write_spec_meta(&tx, spec, &markdown)?;
        tx.execute(
            "INSERT INTO project (id, revision, state_json) VALUES (1, 0, ?1)",
            params![to_json(&project)?],
        )?;
        tx.commit()?;

        Ok(ProjectStore {
            dir: dir.to_path_buf(),
            conn,
            project,
            spec: spec.clone(),
            revision: 0,
            cursor: 0,
            history_len: 0,
        })
    }

    pub(crate) fn from_connection(
        dir: &Path,
        conn: Connection,
    ) -> Result<ProjectStore, StoreError> {
        let (project, spec, revision, cursor, history_len) = load(&conn)?;
        Ok(ProjectStore {
            dir: dir.to_path_buf(),
            conn,
            project,
            spec,
            revision,
            cursor,
            history_len,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Thumbnails, proxies and files on their way in. Safe to delete.
    pub fn cache_dir(&self) -> PathBuf {
        self.dir.join("cache")
    }

    /// Finished exports.
    pub fn renders_dir(&self) -> PathBuf {
        self.dir.join("renders")
    }

    /// One log file per job.
    pub fn logs_dir(&self) -> PathBuf {
        self.dir.join("logs")
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Goes up by one with every edit, undo and redo.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The spec as the project last wrote or accepted it.
    pub fn spec(&self) -> &VideoSpec {
        &self.spec
    }

    /// Applies one edit. `base_revision` is the revision the caller based the
    /// edit on; if the project has moved on since, nothing is changed and the
    /// caller must [`reload`](Self::reload) first.
    pub fn apply(&mut self, command: Command, base_revision: u64) -> Result<u64, StoreError> {
        let applied = topslate_core::apply(&self.project, &command)?;
        let spec = applied.touches_script.then(|| {
            let mut spec = self.spec.clone();
            spec.update_from_project(&applied.project);
            spec
        });
        self.commit(
            base_revision,
            Step {
                project: applied.project,
                write_spec_file: spec.is_some(),
                spec,
                history: HistoryChange::Append {
                    command: Box::new(command),
                    inverse: Box::new(applied.inverse),
                },
            },
        )
    }

    /// A small named value kept with the project, outside the script and the edit history
    /// (for example the choices a video was made with).
    pub fn setting(&self, name: &str) -> Result<Option<String>, StoreError> {
        get_meta(&self.conn, &format!("setting.{name}"))
    }

    /// Stores a named value; see [`setting`](Self::setting).
    pub fn set_setting(&mut self, name: &str, value: &str) -> Result<(), StoreError> {
        set_meta(&self.conn, &format!("setting.{name}"), value)
    }

    /// Re-reads everything from disk. Use after a stale-revision error.
    pub fn reload(&mut self) -> Result<(), StoreError> {
        let (project, spec, revision, cursor, history_len) = load(&self.conn)?;
        self.project = project;
        self.spec = spec;
        self.revision = revision;
        self.cursor = cursor;
        self.history_len = history_len;
        Ok(())
    }

    /// Writes one step to disk, then to memory. If anything fails, memory is
    /// untouched and the database transaction is rolled back.
    pub(crate) fn commit(&mut self, base_revision: u64, step: Step) -> Result<u64, StoreError> {
        // Writing the spec file replaces whatever is in it. If a person changed it by hand
        // and nobody accepted that change, writing would silently throw their work away.
        if step.write_spec_file {
            match self.spec_status()? {
                SpecStatus::InSync | SpecStatus::Missing => {}
                SpecStatus::ChangedOnDisk | SpecStatus::InvalidOnDisk(_) => {
                    return Err(StoreError::SpecChangedOnDisk);
                }
            }
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let on_disk = read_revision(&tx)?;
        if on_disk != base_revision || on_disk != self.revision {
            return Err(StoreError::StaleRevision {
                expected: base_revision,
                actual: on_disk,
            });
        }

        let (cursor, history_len) = match &step.history {
            HistoryChange::Append { command, inverse } => {
                let seq = self.cursor + 1;
                tx.execute(
                    "DELETE FROM history WHERE seq > ?1",
                    params![self.cursor as i64],
                )?;
                tx.execute(
                    "INSERT INTO history (seq, command_json, inverse_json, applied_at_ms)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![seq as i64, to_json(command)?, to_json(inverse)?, now_ms()],
                )?;
                (seq, seq)
            }
            HistoryChange::MoveCursor { to } => (*to, self.history_len),
            HistoryChange::Keep => (self.cursor, self.history_len),
        };
        set_meta(&tx, META_HISTORY_CURSOR, &cursor.to_string())?;

        if let Some(spec) = &step.spec {
            let markdown = spec.to_markdown();
            write_spec_meta(&tx, spec, &markdown)?;
            if step.write_spec_file {
                // The file goes first: if the process dies between here and the
                // commit, the file holds the newer script and is offered back as
                // a change on next open, so no earlier work can be lost.
                write_atomic(&self.dir.join(SPEC_FILE), markdown.as_bytes())?;
            }
        }

        let revision = on_disk + 1;
        tx.execute(
            "UPDATE project SET revision = ?1, state_json = ?2 WHERE id = 1",
            params![revision as i64, to_json(&step.project)?],
        )?;
        tx.commit()?;

        self.project = step.project;
        if let Some(spec) = step.spec {
            self.spec = spec;
        }
        self.revision = revision;
        self.cursor = cursor;
        self.history_len = history_len;
        Ok(revision)
    }
}

pub(crate) fn connect(path: &Path) -> Result<Connection, StoreError> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

type Loaded = (Project, VideoSpec, u64, u64, u64);

fn load(conn: &Connection) -> Result<Loaded, StoreError> {
    let (revision, state_json): (i64, String) = conn.query_row(
        "SELECT revision, state_json FROM project WHERE id = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let project: Project = serde_json::from_str(&state_json)
        .map_err(|e| StoreError::Corrupt(format!("project state: {e}")))?;
    let markdown = get_meta(conn, META_SPEC_MARKDOWN)?
        .ok_or_else(|| StoreError::Corrupt("the stored spec is missing".to_string()))?;
    let spec = VideoSpec::parse(&markdown)
        .map_err(|e| StoreError::Corrupt(format!("the stored spec: {e}")))?;
    let cursor = get_meta(conn, META_HISTORY_CURSOR)?
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(|| StoreError::Corrupt("the history position is missing".to_string()))?;
    let history_len: i64 =
        conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM history", [], |row| {
            row.get(0)
        })?;
    Ok((project, spec, revision as u64, cursor, history_len as u64))
}

pub(crate) fn read_revision(tx: &Transaction<'_>) -> Result<u64, StoreError> {
    let revision: i64 = tx.query_row("SELECT revision FROM project WHERE id = 1", [], |row| {
        row.get(0)
    })?;
    Ok(revision as u64)
}

pub(crate) fn get_meta(conn: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn write_spec_meta(conn: &Connection, spec: &VideoSpec, markdown: &str) -> Result<(), StoreError> {
    set_meta(conn, META_SPEC_MARKDOWN, markdown)?;
    set_meta(conn, META_BRIEF_DIGEST, spec.brief_digest().as_str())?;
    set_meta(conn, META_SCRIPT_DIGEST, spec.script_digest().as_str())
}

pub(crate) fn to_json<T: serde::Serialize>(value: &T) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|e| StoreError::Corrupt(format!("cannot encode: {e}")))
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Replaces `path` in one step: write beside it, flush to disk, rename over it.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> Result<(), StoreError> {
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let temporary = path.with_file_name(format!(".{file_name}.writing"));
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(result?)
}
