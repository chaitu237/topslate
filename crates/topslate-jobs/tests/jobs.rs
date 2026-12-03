//! The job runner, with closures standing in for provider calls.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::{BoxFuture, join_all};
use serde_json::json;
use topslate_core::Micros;
use topslate_jobs::{
    Caps, DayLedger, Done, FileLedger, JobError, JobKind, JobSpec, MemoryLedger, Pause, Runner,
    Schedule, idempotency_key,
};
use topslate_providers::{CallRecord, Estimate, ProviderError};
use topslate_secrets::{Redactor, Secret};
use topslate_spec::VideoSpec;
use topslate_store::{JobState, ProjectStore};

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

/// Records each wait and returns at once.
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
    waits: Arc<Waits>,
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
        waits: Arc::new(Waits::default()),
    }
}

fn runner(s: &Setup, caps: Caps, redactor: Redactor, per_provider: usize) -> Runner {
    Runner::new(
        s.store.clone(),
        caps,
        s.ledger.clone(),
        s.waits.clone(),
        redactor,
        Schedule::at_most(per_provider),
    )
}

fn spec(prompt: &str, cost: i64) -> JobSpec {
    JobSpec {
        kind: JobKind::Image,
        provider: "stand-in".into(),
        model: "m1".into(),
        prompt_version: "image.v1".into(),
        request: json!({ "prompt": prompt, "size": "2k" }),
        estimate: Estimate {
            cost: Micros(cost),
            seconds: 1,
        },
    }
}

fn done(cost: i64) -> Result<Done, ProviderError> {
    Ok(Done {
        result: json!({ "text": "abc" }),
        record: Some(CallRecord {
            provider: "stand-in".into(),
            model: "m1".into(),
            cost: Micros(cost),
            elapsed_ms: 3,
            prompt_version: "image.v1".into(),
        }),
    })
}

#[test]
fn the_key_ignores_field_order_and_changes_with_the_model() {
    let a = spec("x", 1);
    let mut b = a.clone();
    b.request = serde_json::from_str(r#"{"size":"2k","prompt":"x"}"#).unwrap();
    b.estimate.cost = Micros(999);
    assert_eq!(idempotency_key(&a), idempotency_key(&b));
    assert_eq!(idempotency_key(&a).len(), 64);
    let mut c = a.clone();
    c.model = "m2".into();
    assert_ne!(idempotency_key(&a), idempotency_key(&c));
    let mut d = a.clone();
    d.prompt_version = "image.v2".into();
    assert_ne!(idempotency_key(&a), idempotency_key(&d));
}

#[tokio::test]
async fn a_finished_job_is_not_paid_for_twice() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let calls = AtomicU32::new(0);
    let work = || {
        calls.fetch_add(1, Ordering::SeqCst);
        async { done(50_400) }
    };
    let first = r.run(spec("x", 50_400), &work).await.unwrap();
    let second = r.run(spec("x", 50_400), &work).await.unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(!first.reused && second.reused);
    assert_eq!((first.cost, second.cost), (Micros(50_400), Micros::ZERO));
    assert_eq!(second.result, json!({ "text": "abc" }));
    assert_eq!(second.id, first.id);
    assert_eq!(s.ledger.spent_today().unwrap(), Micros(50_400));
    let row = s.store.lock().unwrap().job(&first.id).unwrap().unwrap();
    assert_eq!(
        (row.state, row.actual),
        (JobState::Succeeded, Some(Micros(50_400)))
    );
}

#[tokio::test]
async fn a_failed_job_is_tried_again_on_the_next_run() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let refused = || async { Err::<Done, _>(ProviderError::Rejected("no".into())) };
    assert!(matches!(
        r.run(spec("x", 1), &refused).await,
        Err(JobError::Failed(_))
    ));
    let outcome = r.run(spec("x", 1), &|| async { done(1) }).await.unwrap();
    assert!(!outcome.reused);
}

#[tokio::test]
async fn transient_errors_are_retried_with_the_stated_waits() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let attempts = AtomicU32::new(0);
    let work = || {
        let n = attempts.fetch_add(1, Ordering::SeqCst);
        async move {
            match n {
                0 => Err(ProviderError::Network("reset".into())),
                1 => Err(ProviderError::RateLimited {
                    retry_after: Some(Duration::from_secs(7)),
                }),
                _ => done(5),
            }
        }
    };
    r.run(spec("x", 5), &work).await.unwrap();
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
    assert_eq!(
        *s.waits.0.lock().unwrap(),
        [Duration::from_secs(1), Duration::from_secs(7)]
    );
}

#[tokio::test]
async fn a_retry_after_of_an_hour_is_capped() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let attempts = AtomicU32::new(0);
    let work = || {
        let n = attempts.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                Err(ProviderError::RateLimited {
                    retry_after: Some(Duration::from_secs(3_600)),
                })
            } else {
                done(1)
            }
        }
    };
    r.run(spec("x", 1), &work).await.unwrap();
    assert_eq!(*s.waits.0.lock().unwrap(), [Duration::from_secs(60)]);
}

#[tokio::test]
async fn four_transient_errors_fail_the_job() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let attempts = AtomicU32::new(0);
    let work = || {
        attempts.fetch_add(1, Ordering::SeqCst);
        async { Err::<Done, _>(ProviderError::ServerBusy("overloaded".into())) }
    };
    let result = r.run(spec("x", 1), &work).await;
    assert_eq!(attempts.load(Ordering::SeqCst), 4);
    match result {
        Err(JobError::Failed(reason)) => assert!(reason.contains("overloaded"), "{reason}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.waits.0.lock().unwrap().len(), 3);
    assert_eq!(s.ledger.spent_today().unwrap(), Micros::ZERO);
}

#[tokio::test]
async fn a_refusal_is_not_retried() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let attempts = AtomicU32::new(0);
    let work = || {
        attempts.fetch_add(1, Ordering::SeqCst);
        async { Err::<Done, _>(ProviderError::Rejected("content".into())) }
    };
    assert!(r.run(spec("x", 1), &work).await.is_err());
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_project_cap_stops_before_the_call() {
    let s = setup();
    let caps = Caps {
        project: Micros(100_000),
        day: Micros(5_000_000),
    };
    let r = runner(&s, caps, Redactor::default(), 4);
    r.run(spec("first", 80_000), &|| async { done(80_000) })
        .await
        .unwrap();
    let called = AtomicU32::new(0);
    let work = || {
        called.fetch_add(1, Ordering::SeqCst);
        async { done(50_000) }
    };
    match r.run(spec("second", 50_000), &work).await {
        Err(JobError::NeedsApproval {
            estimate,
            committed,
            cap,
            which,
        }) => {
            assert_eq!(
                (estimate, committed, cap, which),
                (Micros(50_000), Micros(80_000), Micros(100_000), "project")
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(called.load(Ordering::SeqCst), 0);
    let states: Vec<JobState> = s
        .store
        .lock()
        .unwrap()
        .jobs()
        .unwrap()
        .iter()
        .map(|j| j.state)
        .collect();
    assert_eq!(states, [JobState::Succeeded, JobState::WaitingForApproval]);

    r.approve_extra(Micros(50_000));
    r.run(spec("second", 50_000), &work).await.unwrap();
    assert_eq!(called.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_day_cap_holds_across_projects() {
    let a = setup();
    let b = setup();
    let ledger = Arc::new(MemoryLedger::default());
    let caps = Caps {
        project: Micros(1_000_000),
        day: Micros(100_000),
    };
    let ra = Runner::new(
        a.store.clone(),
        caps.clone(),
        ledger.clone(),
        a.waits.clone(),
        Redactor::default(),
        Schedule::at_most(4),
    );
    let rb = Runner::new(
        b.store.clone(),
        caps,
        ledger.clone(),
        b.waits.clone(),
        Redactor::default(),
        Schedule::at_most(4),
    );
    ra.run(spec("x", 70_000), &|| async { done(70_000) })
        .await
        .unwrap();
    match rb.run(spec("y", 40_000), &|| async { done(40_000) }).await {
        Err(JobError::NeedsApproval { which, .. }) => assert_eq!(which, "day"),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn no_more_than_the_limit_run_at_once() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let running = AtomicUsize::new(0);
    let most = AtomicUsize::new(0);
    let work = || {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        let running = &running;
        async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            running.fetch_sub(1, Ordering::SeqCst);
            done(1)
        }
    };
    let jobs: Vec<_> = (0..10).map(|i| spec(&format!("job {i}"), 1)).collect();
    let results = join_all(jobs.into_iter().map(|j| r.run(j, &work))).await;
    assert!(results.iter().all(Result::is_ok));
    let most = most.load(Ordering::SeqCst);
    assert!((2..=4).contains(&most), "{most}");
}

#[tokio::test]
async fn cancel_stops_queued_work_and_marks_it() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    r.cancel();
    let called = AtomicU32::new(0);
    let work = || {
        called.fetch_add(1, Ordering::SeqCst);
        async { done(1) }
    };
    assert!(matches!(
        r.run(spec("x", 1), &work).await,
        Err(JobError::Cancelled)
    ));
    assert_eq!(called.load(Ordering::SeqCst), 0);
    let jobs = s.store.lock().unwrap().jobs().unwrap();
    assert_eq!(jobs[0].state, JobState::Cancelled);
}

#[tokio::test]
async fn a_secret_in_an_error_never_reaches_the_log_or_the_row() {
    let s = setup();
    let secret = "AIzaSyD-not-a-real-key-but-shaped-like-one";
    let mut redactor = Redactor::default();
    redactor.register(&Secret::new(secret.to_string()));
    let r = runner(&s, Caps::default(), redactor, 4);
    let mut events = r.events();
    let work = || async move {
        Err::<Done, _>(ProviderError::BadRequest(format!("key {secret} was sent")))
    };
    let result = r.run(spec("x", 1), &work).await;
    let reason = match result {
        Err(JobError::Failed(reason)) => reason,
        other => panic!("{other:?}"),
    };
    assert!(
        !reason.contains(secret) && reason.contains("[redacted]"),
        "{reason}"
    );
    let (row, logs) = {
        let store = s.store.lock().unwrap();
        (store.jobs().unwrap().remove(0), store.logs_dir())
    };
    assert!(row.error.as_deref().unwrap().contains("[redacted]"));
    let log = std::fs::read_to_string(logs.join(format!("{}.jsonl", row.id))).unwrap();
    assert!(!log.contains(secret) && log.contains("[redacted]"), "{log}");
    let mut seen = Vec::new();
    while let Ok(event) = events.try_recv() {
        seen.push(serde_json::to_string(&event).unwrap());
    }
    assert!(seen.iter().all(|e| !e.contains(secret)), "{seen:?}");
    assert!(seen.iter().any(|e| e.contains("failed")), "{seen:?}");
}

#[tokio::test]
async fn a_job_interrupted_while_running_is_run_again() {
    let s = setup();
    {
        let r = runner(&s, Caps::default(), Redactor::default(), 4);
        // A row left running by a program that stopped.
        r.run(spec("x", 1), &|| async {
            Err::<Done, _>(ProviderError::Rejected("stop".into()))
        })
        .await
        .ok();
        let mut store = s.store.lock().unwrap();
        let mut row = store.jobs().unwrap().remove(0);
        row.state = JobState::Running;
        store.put_job(&row).unwrap();
    }
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    assert_eq!(r.resume().unwrap(), 1);
    let outcome = r.run(spec("x", 1), &|| async { done(1) }).await.unwrap();
    assert!(!outcome.reused);
}

#[test]
fn the_ledger_file_survives_a_restart_and_forgets_yesterday() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("folder").join("spend.json");
    let today = Arc::new(Mutex::new("2026-11-12".to_string()));
    let clock = {
        let today = today.clone();
        move || today.lock().unwrap().clone()
    };
    let ledger = FileLedger::with_clock(file.clone(), Box::new(clock.clone()));
    ledger.add(Micros(30_000)).unwrap();
    ledger.add(Micros(20_000)).unwrap();
    let again = FileLedger::with_clock(file.clone(), Box::new(clock));
    assert_eq!(again.spent_today().unwrap(), Micros(50_000));
    *today.lock().unwrap() = "2026-11-13".to_string();
    assert_eq!(again.spent_today().unwrap(), Micros::ZERO);
    again.add(Micros(1)).unwrap();
    assert_eq!(again.spent_today().unwrap(), Micros(1));
    assert!(FileLedger::default_path().ends_with("spend.json"));
}

#[test]
fn todays_date_is_a_calendar_date() {
    let date = topslate_jobs::utc_date();
    assert_eq!(date.len(), 10);
    assert!(date.starts_with("20"));
    assert_eq!(topslate_jobs::civil_date(0), "1970-01-01");
    assert_eq!(topslate_jobs::civil_date(20_404), "2025-11-12");
    assert_eq!(topslate_jobs::civil_date(11_016), "2000-02-29");
}

#[test]
fn the_key_changes_with_the_provider() {
    let a = spec("x", 1);
    let mut b = a.clone();
    b.provider = "another".into();
    assert_ne!(idempotency_key(&a), idempotency_key(&b));
}

#[tokio::test]
async fn a_result_whose_file_is_gone_is_made_again() {
    let s = setup();
    let r = runner(&s, Caps::default(), Redactor::default(), 4);
    let source = s._tmp.path().join("picture.bin");
    std::fs::write(&source, b"pretend picture").unwrap();
    let hash = s
        .store
        .lock()
        .unwrap()
        .import_asset(
            &source,
            topslate_store::AssetOrigin::Generated {
                provider: "stand-in".into(),
                model: "m1".into(),
                prompt_version: "image.v1".into(),
            },
        )
        .unwrap();
    let calls = AtomicU32::new(0);
    let work = || {
        calls.fetch_add(1, Ordering::SeqCst);
        let result = json!({ "asset": hash.as_str() });
        async move {
            Ok(Done {
                result,
                record: None,
            })
        }
    };
    let first = r.run(spec("x", 1), &work).await.unwrap();
    let again = r.run(spec("x", 1), &work).await.unwrap();
    assert!(
        !first.reused && again.reused,
        "while the file exists it is reused"
    );
    let path = s.store.lock().unwrap().asset_path(&hash).unwrap();
    std::fs::remove_file(path).unwrap();
    let third = r.run(spec("x", 1), &work).await.unwrap();
    assert!(!third.reused, "a deleted file is not reused");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn jobs_running_together_cannot_pass_the_project_cap() {
    let s = setup();
    let caps = Caps {
        project: Micros(1_000_000),
        day: Micros(50_000_000),
    };
    let r = Arc::new(runner(&s, caps, Redactor::default(), 200));
    let mut tasks = Vec::new();
    for i in 0..200 {
        let r = r.clone();
        tasks.push(tokio::spawn(async move {
            let work = || async {
                tokio::time::sleep(Duration::from_millis(30)).await;
                done(10_000)
            };
            r.run(spec(&format!("job {i}"), 10_000), &work).await
        }));
    }
    let results: Vec<_> = join_all(tasks)
        .await
        .into_iter()
        .map(|t| t.unwrap())
        .collect();
    let passed = results.iter().filter(|r| r.is_ok()).count();
    assert!(passed <= 100, "{passed} of 200 passed a cap that holds 100");
    let spent = s.store.lock().unwrap().committed_spend().unwrap();
    assert!(spent <= Micros(1_000_000), "{spent:?}");
}

#[test]
fn two_ledgers_on_one_file_lose_no_spending() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("spend.json");
    let a = Arc::new(FileLedger::at(file.clone()));
    let b = Arc::new(FileLedger::at(file.clone()));
    let mut threads = Vec::new();
    for ledger in [a.clone(), b.clone(), a.clone(), b.clone()] {
        threads.push(std::thread::spawn(move || {
            for _ in 0..100 {
                ledger.add(Micros(1)).unwrap();
            }
        }));
    }
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(a.spent_today().unwrap(), Micros(400));
}
