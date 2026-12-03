//! How the runner spreads calls out: spacing, learning from "slow down",
//! and never making one model wait for another. The clock is tokio's paused
//! clock, so seconds here take no real time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::join_all;
use serde_json::json;
use tokio::time::Instant;
use topslate_core::Micros;
use topslate_jobs::{Caps, Done, JobKind, JobSpec, MemoryLedger, Runner, Schedule, TokioPause};
use topslate_providers::{CallRecord, Estimate, ProviderError};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn runner(schedule: Schedule) -> (tempfile::TempDir, Runner) {
    let tmp = tempfile::tempdir().unwrap();
    let store = ProjectStore::create(
        &tmp.path().join("p.topslate"),
        &VideoSpec::parse(PROTO).unwrap(),
    )
    .unwrap();
    let runner = Runner::new(
        Arc::new(Mutex::new(store)),
        Caps::default(),
        Arc::new(MemoryLedger::default()),
        Arc::new(TokioPause),
        Redactor::default(),
        schedule,
    );
    (tmp, runner)
}

fn spec(model: &str, prompt: &str) -> JobSpec {
    JobSpec {
        kind: JobKind::Image,
        provider: "stand-in".into(),
        model: model.into(),
        prompt_version: "v1".into(),
        request: json!({ "prompt": prompt }),
        estimate: Estimate {
            cost: Micros(1),
            seconds: 1,
        },
    }
}

fn done() -> Result<Done, ProviderError> {
    Ok(Done {
        result: json!({ "text": "abc" }),
        record: Some(CallRecord {
            provider: "stand-in".into(),
            model: "m1".into(),
            cost: Micros(1),
            elapsed_ms: 3,
            prompt_version: "v1".into(),
        }),
    })
}

fn slow_down(seconds: u64) -> Result<Done, ProviderError> {
    Err(ProviderError::RateLimited {
        retry_after: Some(Duration::from_secs(seconds)),
    })
}

#[tokio::test(start_paused = true)]
async fn calls_to_a_model_are_spaced_so_its_limit_is_not_hit() {
    // The stand-in allows two calls a second and answers "slow down, wait 2 s" above that.
    let schedule = Schedule {
        at_once: 8,
        per_minute: HashMap::from([("m1".to_string(), 120)]),
    };
    let (_tmp, r) = runner(schedule);
    let begun = Instant::now();
    let accepted: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
    let refused: Vec<AtomicU32> = (0..10).map(|_| AtomicU32::new(0)).collect();
    let work = |i: usize| {
        let (accepted, refused) = (&accepted, &refused);
        move || async move {
            let now = Instant::now();
            let mut accepted = accepted.lock().unwrap();
            let lately = accepted
                .iter()
                .filter(|at| now.duration_since(**at) < Duration::from_secs(1))
                .count();
            if lately >= 2 {
                refused[i].fetch_add(1, Ordering::SeqCst);
                return slow_down(2);
            }
            accepted.push(now);
            done()
        }
    };
    let results = join_all((0..10).map(|i| {
        let work = work(i);
        let r = &r;
        async move { r.run(spec("m1", &format!("job {i}")), &work).await }
    }))
    .await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    let twice = refused
        .iter()
        .filter(|n| n.load(Ordering::SeqCst) >= 2)
        .count();
    assert_eq!(twice, 0, "calls refused twice");
    // Ten calls at two a second: the last one starts 4.5 s after the first.
    let took = begun.elapsed().as_secs_f64();
    assert!((3.6..=5.4).contains(&took), "took {took} s, ideal 4.5 s");
}

#[tokio::test(start_paused = true)]
async fn a_slow_down_halves_what_runs_at_once_and_clean_calls_raise_it_again() {
    let (_tmp, r) = runner(Schedule::at_most(8));
    let begun = Instant::now();
    let calls = AtomicU32::new(0);
    let running = AtomicUsize::new(0);
    // For every call that was let through: when it started, and how many ran with it.
    let starts: Mutex<Vec<(f64, usize)>> = Mutex::new(Vec::new());
    let work = || {
        let first = calls.fetch_add(1, Ordering::SeqCst) == 0;
        let (running, starts) = (&running, &starts);
        async move {
            if first {
                return slow_down(2);
            }
            let together = running.fetch_add(1, Ordering::SeqCst) + 1;
            starts
                .lock()
                .unwrap()
                .push((begun.elapsed().as_secs_f64(), together));
            tokio::time::sleep(Duration::from_secs(1)).await;
            running.fetch_sub(1, Ordering::SeqCst);
            done()
        }
    };
    let jobs: Vec<_> = (0..31).map(|i| spec("m1", &format!("job {i}"))).collect();
    let results = join_all(jobs.into_iter().map(|j| r.run(j, &work))).await;
    assert!(results.iter().all(Result::is_ok), "{results:?}");

    let starts = starts.into_inner().unwrap();
    assert_eq!(starts.len(), 31);
    // The wait is honoured by every call to that model, not only the one refused.
    let early = starts.iter().filter(|(at, _)| *at < 2.0).count();
    assert_eq!(early, 0, "calls started during the asked-for wait");
    // Straight after it, half as many run together.
    let after = starts
        .iter()
        .filter(|(at, _)| *at < 4.0)
        .map(|(_, n)| *n)
        .max()
        .unwrap();
    assert_eq!(after, 4, "ran together right after the slow-down");
    // Ten clean calls raise it by one each time, never past the maximum.
    let most = starts.iter().map(|(_, n)| *n).max().unwrap();
    assert!((5..=8).contains(&most), "most at once later: {most}");
}

#[tokio::test(start_paused = true)]
async fn music_starts_at_once_however_many_pictures_are_waiting() {
    let (_tmp, r) = runner(Schedule::at_most(4));
    let begun = Instant::now();
    let music_started: Mutex<Option<Duration>> = Mutex::new(None);
    let picture = || async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        done()
    };
    let music = || async {
        music_started.lock().unwrap().get_or_insert(begun.elapsed());
        tokio::time::sleep(Duration::from_secs(40)).await;
        done()
    };
    let pictures = join_all((0..12).map(|i| r.run(spec("pictures", &format!("p{i}")), &picture)));
    let (pictures, music_result) = tokio::join!(pictures, r.run(spec("music", "theme"), &music));
    assert!(pictures.iter().all(Result::is_ok));
    assert!(music_result.is_ok());
    let started = music_started.lock().unwrap().expect("music ran");
    assert!(
        started <= Duration::from_secs(1),
        "music started after {started:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_job_that_is_waiting_to_retry_holds_no_slot() {
    // One call at a time. The first job fails once and must wait 30 s before trying again.
    let (_tmp, r) = runner(Schedule::at_most(1));
    let begun = Instant::now();
    let tries = AtomicU32::new(0);
    let flaky = || {
        let n = tries.fetch_add(1, Ordering::SeqCst);
        async move {
            if n == 0 {
                Err(ProviderError::RateLimited {
                    retry_after: Some(Duration::from_secs(30)),
                })
            } else {
                done()
            }
        }
    };
    let other_done: Mutex<Option<Duration>> = Mutex::new(None);
    let other = || async {
        other_done.lock().unwrap().get_or_insert(begun.elapsed());
        done()
    };
    let (a, b) = tokio::join!(
        r.run(spec("voices", "a"), &flaky),
        r.run(spec("pictures", "b"), &other)
    );
    assert!(a.is_ok() && b.is_ok());
    let at = other_done.lock().unwrap().expect("the other job ran");
    assert!(
        at <= Duration::from_secs(1),
        "the other job ran after {at:?}"
    );
    assert!(
        begun.elapsed() >= Duration::from_secs(30),
        "the wait was honoured"
    );
}
