//! Format 2: jobs, transcripts, probes and research live beside the project
//! state and never count as edits.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use topslate_core::testing::fake_hash;
use topslate_core::{Flicks, Micros, WordCue};
use topslate_store::{JobRow, JobState, ProjectStore, SCHEMA_VERSION, TranscriptSource};

fn job(id: &str, key: &str, state: JobState, estimated: i64, actual: Option<i64>) -> JobRow {
    JobRow {
        id: id.to_string(),
        kind: "image".to_string(),
        state,
        idempotency_key: key.to_string(),
        request_json: r#"{"prompt":"a lab"}"#.to_string(),
        result_json: actual.map(|_| r#"{"asset":"x"}"#.to_string()),
        error: None,
        attempts: 1,
        provider: "stand-in".to_string(),
        model: "m1".to_string(),
        prompt_version: "image.v1".to_string(),
        estimated: Micros(estimated),
        actual: actual.map(Micros),
        created_at_ms: 1_000,
        started_at_ms: Some(1_001),
        finished_at_ms: actual.map(|_| 1_002),
        remote_id: None,
    }
}

/// Copies the checked-in format-1 project (made by the phase 0 code) into a
/// temporary folder.
fn format_1_project(tmp: &Path) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/v1");
    let dir = tmp.join("old.topslate");
    fs::create_dir_all(&dir).unwrap();
    for sub in ["media", "cache", "renders", "logs"] {
        fs::create_dir(dir.join(sub)).unwrap();
    }
    for file in ["project.db", "video.spec.md"] {
        fs::copy(from.join(file), dir.join(file)).unwrap();
    }
    dir
}

#[test]
fn a_format_1_project_is_upgraded_with_a_backup_and_keeps_its_history() {
    assert_eq!(SCHEMA_VERSION, 4);
    let tmp = tempfile::tempdir().unwrap();
    let dir = format_1_project(tmp.path());
    let content_of = |file: PathBuf| {
        let conn = rusqlite::Connection::open(file).unwrap();
        let version: String = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let state: (i64, String) = conn
            .query_row("SELECT revision, state_json FROM project", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        (version, state)
    };
    let original = content_of(dir.join("project.db"));

    let mut store = ProjectStore::open(&dir).unwrap();
    // The backup is SQLite's own consistent copy: the same content, still format 1.
    assert_eq!(content_of(dir.join("project.db.backup-v1")), original);
    assert_eq!(original.0, "1");
    assert_eq!(store.revision(), 2);
    assert_eq!(
        store.project().sequence.scenes[1].narration,
        "Edited before the upgrade."
    );
    assert_eq!(store.jobs().unwrap(), vec![]);
    assert_eq!(store.transcript(&fake_hash(1)).unwrap(), None);

    // The edits made before the upgrade can still be undone.
    assert!(store.undo().unwrap());
    assert!(store.undo().unwrap());
    assert!(!store.can_undo());
    assert_eq!(
        store.project().sequence.scenes[0].duration,
        Flicks::from_millis(6_000)
    );
    drop(store);
    assert!(
        ProjectStore::open(&dir).is_ok(),
        "second open has nothing to do"
    );
}

#[test]
fn jobs_round_trip_and_are_found_by_key_only_when_succeeded() {
    let (_tmp, dir, mut store) = common::fresh();
    let done = job("j1", "key-a", JobState::Succeeded, 50_400, Some(50_400));
    let failed = job("j2", "key-b", JobState::Failed, 3_000, None);
    store.put_job(&done).unwrap();
    store.put_job(&failed).unwrap();

    assert_eq!(store.job("j1").unwrap(), Some(done.clone()));
    assert_eq!(store.job("nope").unwrap(), None);
    assert_eq!(store.jobs().unwrap(), vec![done.clone(), failed.clone()]);
    assert_eq!(store.succeeded_job_with_key("key-a").unwrap(), Some(done));
    assert_eq!(store.succeeded_job_with_key("key-b").unwrap(), None);

    // Putting the same id again replaces the row.
    let mut retried = failed.clone();
    retried.state = JobState::Succeeded;
    retried.actual = Some(Micros(2_900));
    retried.attempts = 2;
    store.put_job(&retried).unwrap();
    assert_eq!(store.jobs().unwrap().len(), 2);
    assert_eq!(
        store.succeeded_job_with_key("key-b").unwrap(),
        Some(retried.clone())
    );

    drop(store);
    let reopened = ProjectStore::open(&dir).unwrap();
    assert_eq!(reopened.job("j2").unwrap(), Some(retried));
}

#[test]
fn interrupted_jobs_are_requeued_and_committed_spend_counts_running_estimates() {
    let (_tmp, _dir, mut store) = common::fresh();
    store
        .put_job(&job("a", "k1", JobState::Succeeded, 60_000, Some(50_400)))
        .unwrap();
    store
        .put_job(&job("b", "k2", JobState::Running, 3_000, None))
        .unwrap();
    store
        .put_job(&job("c", "k3", JobState::Failed, 80_000, None))
        .unwrap();
    store
        .put_job(&job("d", "k4", JobState::WaitingForApproval, 900_000, None))
        .unwrap();
    assert_eq!(store.committed_spend().unwrap(), Micros(53_400));

    assert_eq!(store.requeue_interrupted_jobs().unwrap(), 1);
    assert_eq!(store.job("b").unwrap().unwrap().state, JobState::Queued);
    assert_eq!(store.committed_spend().unwrap(), Micros(50_400));
    assert_eq!(store.requeue_interrupted_jobs().unwrap(), 0);
}

#[test]
fn transcripts_probes_and_research_round_trip_and_do_not_change_the_revision() {
    let (_tmp, dir, mut store) = common::fresh();
    let before = store.revision();
    let cues = vec![
        WordCue {
            word: "Hello".into(),
            start: Flicks::ZERO,
            end: Flicks::from_millis(400),
        },
        WordCue {
            word: "नमस्ते".into(),
            start: Flicks::from_millis(400),
            end: Flicks::from_millis(900),
        },
    ];
    store
        .put_transcript(&fake_hash(1), &cues, TranscriptSource::Estimated)
        .unwrap();
    store
        .put_transcript(&fake_hash(1), &cues, TranscriptSource::Transcribed)
        .unwrap();
    store
        .put_probe_json(&fake_hash(2), r#"{"kind":"still"}"#)
        .unwrap();
    store.put_research_json(r#"{"claims":[]}"#).unwrap();
    store.put_research_json(r#"{"claims":[1]}"#).unwrap();
    store
        .put_job(&job("a", "k1", JobState::Queued, 1, None))
        .unwrap();

    assert_eq!(store.revision(), before);
    assert!(!store.can_undo());
    drop(store);

    let store = ProjectStore::open(&dir).unwrap();
    assert_eq!(store.revision(), before);
    assert_eq!(
        store.transcript(&fake_hash(1)).unwrap(),
        Some((cues, TranscriptSource::Transcribed))
    );
    assert_eq!(store.transcript(&fake_hash(9)).unwrap(), None);
    assert_eq!(
        store.probe_json(&fake_hash(2)).unwrap().as_deref(),
        Some(r#"{"kind":"still"}"#)
    );
    assert_eq!(store.probe_json(&fake_hash(3)).unwrap(), None);
    assert_eq!(
        store.research_json().unwrap().as_deref(),
        Some(r#"{"claims":[1]}"#)
    );
}

#[test]
fn the_working_folders_are_inside_the_project() {
    let (_tmp, dir, store) = common::fresh();
    assert_eq!(store.cache_dir(), dir.join("cache"));
    assert_eq!(store.renders_dir(), dir.join("renders"));
    assert_eq!(store.logs_dir(), dir.join("logs"));
}

#[test]
fn a_job_started_at_a_provider_keeps_its_id_is_never_queued_again_and_counts_toward_the_limits() {
    let (_tmp, _dir, mut store) = common::fresh();
    let mut waiting = job("j1", "key-a", JobState::Submitted, 70_000, None);
    waiting.remote_id = Some("provider-job-42".into());
    let running = job("j2", "key-b", JobState::Running, 5_000, None);
    store.put_job(&waiting).unwrap();
    store.put_job(&running).unwrap();
    assert_eq!(store.job("j1").unwrap(), Some(waiting.clone()));
    assert_eq!(store.submitted_jobs().unwrap(), vec![waiting.clone()]);
    // Both may be spending: the limits see both.
    assert_eq!(store.committed_spend().unwrap(), Micros(75_000));
    // A stopped program's running job is queued again; a submitted one is not, so it is never paid
    // for twice: it is waited for again instead.
    assert_eq!(store.requeue_interrupted_jobs().unwrap(), 1);
    assert_eq!(store.job("j1").unwrap().unwrap().state, JobState::Submitted);
}
