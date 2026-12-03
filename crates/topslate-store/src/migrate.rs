//! Opening projects written by other versions.
//!
//! An older project is copied aside, then brought forward step by step in
//! one transaction. A newer project is refused before anything is written.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::error::StoreError;
use crate::schema::{
    DB_FILE, META_SCHEMA_VERSION, SCHEMA_VERSION, UPGRADE_TO_V2, UPGRADE_TO_V3, UPGRADE_TO_V4,
};
use crate::store::{ProjectStore, connect, get_meta, set_meta};

/// One step that brings the database from the version before to `to_version`.
pub struct Migration {
    pub to_version: u32,
    pub sql: &'static str,
}

/// Every migration this version knows, oldest first.
pub(crate) const MIGRATIONS: &[Migration] = &[
    Migration {
        to_version: 2,
        sql: UPGRADE_TO_V2,
    },
    Migration {
        to_version: 3,
        sql: UPGRADE_TO_V3,
    },
    Migration {
        to_version: 4,
        sql: UPGRADE_TO_V4,
    },
];

impl ProjectStore {
    /// Opens an existing project. Opening changes nothing, unless the
    /// project was written by an older version: then it is backed up and
    /// brought up to date.
    pub fn open(dir: &Path) -> Result<ProjectStore, StoreError> {
        ProjectStore::open_with(dir, MIGRATIONS, SCHEMA_VERSION)
    }

    pub(crate) fn open_with(
        dir: &Path,
        migrations: &[Migration],
        target: u32,
    ) -> Result<ProjectStore, StoreError> {
        let db = dir.join(DB_FILE);
        if !db.is_file() {
            return Err(StoreError::NotAProject(dir.to_path_buf()));
        }

        let stored = {
            let probe = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            get_meta(&probe, META_SCHEMA_VERSION)?
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or_else(|| StoreError::Corrupt("the format version is missing".to_string()))?
        };
        if stored > target {
            return Err(StoreError::NewerSchema {
                found: stored,
                supported: target,
            });
        }

        let mut conn = connect(&db)?;
        if stored < target {
            // A consistent copy made by SQLite itself: it includes every committed write,
            // even ones still in the write-ahead log that another reader stops folding
            // into the main file. It is built under another name and moved into place, so
            // an interrupted copy is never mistaken for a backup.
            let backup = dir.join(format!("{DB_FILE}.backup-v{stored}"));
            if !backup.exists() {
                let partial = dir.join(format!("{DB_FILE}.backup-v{stored}.writing"));
                let _ = fs::remove_file(&partial);
                let target = partial.to_str().ok_or_else(|| {
                    StoreError::Corrupt("the project folder name is not valid text".to_string())
                })?;
                conn.execute("VACUUM INTO ?1", [target])?;
                fs::rename(&partial, &backup)?;
            }
            let tx = conn.transaction()?;
            for step in migrations
                .iter()
                .filter(|m| m.to_version > stored && m.to_version <= target)
            {
                tx.execute_batch(step.sql)?;
            }
            set_meta(&tx, META_SCHEMA_VERSION, &target.to_string())?;
            tx.commit()?;
        }
        ProjectStore::from_connection(dir, conn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::StoreError;
    use crate::store::ProjectStore;
    use topslate_spec::VideoSpec;

    const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

    fn fresh() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p.topslate");
        drop(ProjectStore::create(&dir, &VideoSpec::parse(PROTO).unwrap()).unwrap());
        (tmp, dir)
    }

    fn set_schema_version(dir: &std::path::Path, version: u32) {
        let conn = rusqlite::Connection::open(dir.join("project.db")).unwrap();
        conn.execute(
            "UPDATE meta SET value = ?1 WHERE key = 'schema_version'",
            [version.to_string()],
        )
        .unwrap();
    }

    #[test]
    fn newer_project_is_refused_untouched() {
        let (_tmp, dir) = fresh();
        set_schema_version(&dir, 99);
        let bytes_before = std::fs::read(dir.join("project.db")).unwrap();
        assert!(matches!(
            ProjectStore::open(&dir),
            Err(StoreError::NewerSchema {
                found: 99,
                supported: SCHEMA_VERSION
            })
        ));
        assert_eq!(std::fs::read(dir.join("project.db")).unwrap(), bytes_before);
    }

    #[test]
    fn older_project_is_backed_up_then_migrated() {
        let (_tmp, dir) = fresh();
        let next = SCHEMA_VERSION + 1;
        let m = [Migration {
            to_version: next,
            sql: "ALTER TABLE assets ADD COLUMN note TEXT",
        }];
        let s = ProjectStore::open_with(&dir, &m, next).unwrap();
        assert!(
            dir.join(format!("project.db.backup-v{SCHEMA_VERSION}"))
                .is_file()
        );
        assert_eq!(s.project().sequence.scenes.len(), 4);
        drop(s);
        assert!(
            ProjectStore::open_with(&dir, &m, next).is_ok(),
            "second open has nothing to do"
        );
    }

    #[test]
    fn a_failed_migration_leaves_the_project_at_its_old_version() {
        let (_tmp, dir) = fresh();
        let bad = [Migration {
            to_version: SCHEMA_VERSION + 1,
            sql: "ALTER TABLE no_such_table ADD COLUMN x TEXT",
        }];
        assert!(matches!(
            ProjectStore::open_with(&dir, &bad, SCHEMA_VERSION + 1),
            Err(StoreError::Sqlite(_))
        ));
        let s = ProjectStore::open(&dir).unwrap();
        assert_eq!(s.project().sequence.scenes.len(), 4);
    }
    #[test]
    fn the_backup_holds_everything_committed_even_while_another_reader_is_open() {
        let (_tmp, dir) = fresh();
        let db = dir.join("project.db");
        // A reader pinned to an old snapshot stops pending writes being folded into the
        // main file, which is what a plain file copy would then miss.
        let reader = rusqlite::Connection::open(&db).unwrap();
        reader
            .execute_batch("BEGIN; SELECT count(*) FROM meta;")
            .unwrap();
        let writer = rusqlite::Connection::open(&db).unwrap();
        writer
            .execute(
                "INSERT INTO meta (key, value) VALUES ('marker', 'committed')",
                [],
            )
            .unwrap();
        let next = SCHEMA_VERSION + 1;
        let m = [Migration {
            to_version: next,
            sql: "ALTER TABLE assets ADD COLUMN note TEXT",
        }];
        drop(ProjectStore::open_with(&dir, &m, next).unwrap());
        let backup =
            rusqlite::Connection::open(dir.join(format!("project.db.backup-v{SCHEMA_VERSION}")))
                .unwrap();
        let marker: Option<String> = backup
            .query_row("SELECT value FROM meta WHERE key = 'marker'", [], |r| {
                r.get(0)
            })
            .ok();
        assert_eq!(marker.as_deref(), Some("committed"));
        drop((reader, writer));
    }
}
