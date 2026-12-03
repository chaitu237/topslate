//! The database inside a project is SQLite, built into the program. It is built without the add-ons
//! nothing here uses (full-text search, map indexes, page statistics), which keeps the program and
//! the desktop app smaller. The setting is `LIBSQLITE3_FLAGS` in `.cargo/config.toml`.

use rusqlite::Connection;

fn compiled_with(conn: &Connection, option: &str) -> bool {
    conn.query_row("SELECT sqlite_compileoption_used(?1)", [option], |r| {
        r.get::<_, i64>(0)
    })
    .unwrap()
        == 1
}

#[test]
fn the_unused_add_ons_are_left_out() {
    let conn = Connection::open_in_memory().unwrap();
    for option in [
        "ENABLE_FTS3",
        "ENABLE_FTS5",
        "ENABLE_RTREE",
        "ENABLE_DBSTAT_VTAB",
    ] {
        assert!(
            !compiled_with(&conn, option),
            "SQLite was built with {option}"
        );
    }
}

#[test]
fn what_the_store_relies_on_is_still_there() {
    let conn = Connection::open_in_memory().unwrap();
    // The write-ahead log (two programs reading one project) and foreign keys.
    let journal: String = conn
        .query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        journal, "memory",
        "an in-memory database keeps its log in memory"
    );
    conn.execute_batch("PRAGMA foreign_keys = ON; CREATE TABLE a(id INTEGER PRIMARY KEY);")
        .unwrap();
    let on: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(on, 1);
}
