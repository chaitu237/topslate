//! Jobs made slowly at a provider (F3): started, checked until ready, collected. The provider's own
//! id is saved before any waiting, so a job can be finished by the next program and is never started
//! twice; cancelling stops the checks; a job that fails after it was started is counted at its
//! estimate, because it may have been charged.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::BoxFuture;
use serde_json::json;
use topslate_core::Micros;
use topslate_jobs::{
    Caps, DayLedger, Done, JobError, JobKind, JobSpec, MemoryLedger, Pause, Runner, Schedule,
};
use topslate_providers::{CallRecord, Estimate, Poll, ProviderError};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::{JobRow, JobState, ProjectStore};

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

#[derive(Default)]
struct Waits(Mutex<Vec<Duration>>);

impl Pause for Waits {
    fn wait(&self, d: Duration) -> BoxFuture<'_, ()> {
        self.0.lock().unwrap().push(d);
        Box::pin(async {})
    }
}

struct Setup {
    _tmp: tempfile::TempDir,
    store: Arc<Mutex<ProjectStore>>,
    ledger: Arc<MemoryLedger>,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let store = ProjectStore::create(
        &tmp.path().join("p.topslate"),
        &VideoSpec::parse(PROTO).unwrap(),
    )
    .unwrap();
    Setup {
        _tmp: tmp,
        store: Arc::new(Mutex::new(store)),
        ledger: Arc::new(MemoryLedger::default()),
    }
}

fn runner(s: &Setup) -> Runner {
    Runner::new(
        s.store.clone(),
        Caps::default(),
        s.ledger.clone(),
        Arc::new(Waits::default()),
        Redactor::default(),
        Schedule::at_most(4),
    )
}

fn spec(cost: i64) -> JobSpec {
    JobSpec {
        kind: JobKind::Video,
        provider: "stand-in".into(),
        model: "stand-in-video".into(),
        prompt_version: "direct.v1".into(),
        request: json!({ "prompt": "steam rising" }),
        estimate: Estimate {
            cost: Micros(cost),
            seconds: 60,
        },
    }
}

fn collected(cost: i64) -> Result<Done, ProviderError> {
    Ok(Done {
        result: json!({ "asset": null, "made": true }),
        record: Some(CallRecord {
            provider: "stand-in".into(),
            model: "stand-in-video".into(),
            cost: Micros(cost),
            elapsed_ms: 0,
            prompt_version: "direct.v1".into(),
        }),
    })
}

const EVERY: Duration = Duration::from_millis(5);
const GIVE_UP: Duration = Duration::from_secs(60);

#[tokio::test]
async fn a_slow_job_is_started_once_checked_until_ready_and_collected() {
    let s = setup();
    let r = runner(&s);
    let starts = AtomicU32::new(0);
    let checks = AtomicU32::new(0);
    let store = s.store.clone();
    let outcome = r
        .run_slow(
            spec(70_000),
            || async {
                starts.fetch_add(1, Ordering::SeqCst);
                Ok("r1".to_string())
            },
            |remote| {
                // By the first check the provider's id is already saved, so a stop here loses nothing.
                let row = store.lock().unwrap().jobs().unwrap().pop().unwrap();
                assert_eq!(row.state, JobState::Submitted);
                assert_eq!(row.remote_id.as_deref(), Some("r1"));
                assert_eq!(remote, "r1");
                let n = checks.fetch_add(1, Ordering::SeqCst) + 1;
                async move { Ok(if n < 3 { Poll::Waiting } else { Poll::Ready }) }
            },
            |_| async { collected(70_000) },
            EVERY,
            GIVE_UP,
        )
        .await
        .unwrap();
    assert_eq!(outcome.cost, Micros(70_000));
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert_eq!(checks.load(Ordering::SeqCst), 3);
    let row = s.store.lock().unwrap().jobs().unwrap().pop().unwrap();
    assert_eq!(row.state, JobState::Succeeded);
    assert_eq!(s.ledger.spent_today().unwrap(), Micros(70_000));
}

#[tokio::test]
async fn a_job_left_submitted_by_a_stopped_program_is_finished_by_the_next_without_starting_again()
{
    let s = setup();
    // What a program that stopped while waiting left behind.
    let left = JobRow {
        id: "j1".into(),
        kind: "video".into(),
        state: JobState::Submitted,
        idempotency_key: topslate_jobs::idempotency_key(&spec(70_000)),
        request_json: spec(70_000).request.to_string(),
        result_json: None,
        error: None,
        attempts: 1,
        provider: "stand-in".into(),
        model: "stand-in-video".into(),
        prompt_version: "direct.v1".into(),
        estimated: Micros(70_000),
        actual: None,
        created_at_ms: 1,
        started_at_ms: Some(2),
        finished_at_ms: None,
        remote_id: Some("r1".into()),
    };
    s.store.lock().unwrap().put_job(&left).unwrap();
    let r = runner(&s);
    let waiting = s.store.lock().unwrap().submitted_jobs().unwrap();
    assert_eq!(waiting.len(), 1);
    let outcome = r
        .resume_slow(
            waiting[0].clone(),
            |remote| async move {
                assert_eq!(remote, "r1");
                Ok(Poll::Ready)
            },
            |_| async { collected(70_000) },
            EVERY,
            GIVE_UP,
        )
        .await
        .unwrap();
    assert_eq!(outcome.id, "j1");
    let row = s.store.lock().unwrap().job("j1").unwrap().unwrap();
    assert_eq!(row.state, JobState::Succeeded);
    assert_eq!(row.actual, Some(Micros(70_000)));
}

#[tokio::test]
async fn cancelling_stops_the_checks_and_the_job_is_counted_at_its_estimate() {
    let s = setup();
    let r = Arc::new(runner(&s));
    let checks = AtomicU32::new(0);
    let canceller = r.clone();
    let result = r
        .run_slow(
            spec(70_000),
            || async { Ok("r1".to_string()) },
            |_| {
                if checks.fetch_add(1, Ordering::SeqCst) == 1 {
                    canceller.cancel();
                }
                async { Ok(Poll::Waiting) }
            },
            |_| async { collected(70_000) },
            EVERY,
            GIVE_UP,
        )
        .await;
    assert!(matches!(result, Err(JobError::Cancelled)), "{result:?}");
    assert_eq!(
        checks.load(Ordering::SeqCst),
        2,
        "no check after the cancel"
    );
    let row = s.store.lock().unwrap().jobs().unwrap().pop().unwrap();
    assert_eq!(row.state, JobState::Cancelled);
    // It was started at the provider, which may have charged for it.
    assert_eq!(row.actual, Some(Micros(70_000)));
    assert_eq!(
        s.store.lock().unwrap().committed_spend().unwrap(),
        Micros(70_000)
    );
}

#[tokio::test]
async fn a_failure_after_the_start_is_counted_at_its_estimate_in_the_project_and_the_day() {
    let s = setup();
    let r = runner(&s);
    let result = r
        .run_slow(
            spec(70_000),
            || async { Ok("r1".to_string()) },
            |_| async { Ok(Poll::Failed("the provider gave up".into())) },
            |_| async { collected(70_000) },
            EVERY,
            GIVE_UP,
        )
        .await;
    assert!(
        matches!(&result, Err(JobError::Failed(why)) if why.contains("gave up")),
        "{result:?}"
    );
    let row = s.store.lock().unwrap().jobs().unwrap().pop().unwrap();
    assert_eq!(row.state, JobState::Failed);
    assert_eq!(row.actual, Some(Micros(70_000)));
    assert_eq!(
        s.store.lock().unwrap().committed_spend().unwrap(),
        Micros(70_000)
    );
    assert_eq!(s.ledger.spent_today().unwrap(), Micros(70_000));
}

#[tokio::test]
async fn a_start_that_fails_costs_nothing() {
    let s = setup();
    let r = runner(&s);
    let result = r
        .run_slow(
            spec(70_000),
            || async { Err(ProviderError::Rejected("not allowed".into())) },
            |_| async { Ok(Poll::Ready) },
            |_| async { collected(70_000) },
            EVERY,
            GIVE_UP,
        )
        .await;
    assert!(matches!(result, Err(JobError::Failed(_))), "{result:?}");
    assert_eq!(
        s.store.lock().unwrap().committed_spend().unwrap(),
        Micros::ZERO
    );
    assert_eq!(s.ledger.spent_today().unwrap(), Micros::ZERO);
}

#[tokio::test]
async fn a_slow_job_whose_provider_reports_no_cost_is_counted_at_its_estimate() {
    let s = setup();
    let r = runner(&s);
    let outcome = r
        .run_slow(
            spec(70_000),
            || async { Ok("r1".to_string()) },
            |_| async { Ok(Poll::Ready) },
            |_| async { collected(0) },
            EVERY,
            GIVE_UP,
        )
        .await
        .unwrap();
    assert_eq!(outcome.cost, Micros(70_000));
    let row = s.store.lock().unwrap().jobs().unwrap().pop().unwrap();
    assert_eq!(row.actual, Some(Micros(70_000)));
    assert_eq!(s.ledger.spent_today().unwrap(), Micros(70_000));
}
