//! The Queue screen's side of the door (E17): what has been spent today and on each project, every
//! job and its state in words, a run that stopped part-way and where it will pick up, and continuing
//! it only with an amount typed. Through the real `topslate` program, with priced stand-ins, so prices
//! are real figures and nothing is spent.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use topslate_api::{Api, ApiError, JobShown};
use topslate_core::Micros;
use topslate_jobs::{DayLedger, FileLedger};
use topslate_store::{JobState, ProjectStore};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ffmpeg_dir() -> String {
    root()
        .join("tools/ffmpeg/out/bin")
        .to_string_lossy()
        .into_owned()
}

fn api(tmp: &Path) -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env("TOPSLATE_FFMPEG_DIR", &ffmpeg_dir())
        .with_env("TOPSLATE_KEYCHAIN", "off")
        .with_ledger_file(tmp.join("spend.json"))
}

const IDEA: &str = "Chai is made at dawn. The stall opens at six. Who comes first? The milkman. Then the students.";

fn project(api: &Api, root: &Path) -> PathBuf {
    api.create_project(root, IDEA, &Default::default())
        .unwrap()
        .dir
}

fn studio(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_topslate"));
    command
        .args(args)
        .env("TOPSLATE_FFMPEG_DIR", ffmpeg_dir())
        .env("TOPSLATE_KEYCHAIN", "off");
    command
}

/// The price of everything a run of `dir` makes, from the program's own estimate.
fn whole_price(dir: &Path) -> Micros {
    let out = studio(&[
        "--json",
        "estimate",
        &dir.to_string_lossy(),
        "--stand-in=priced",
    ])
    .output()
    .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    Micros(value["total"].as_i64().unwrap())
}

fn spent(dir: &Path) -> Micros {
    ProjectStore::open(dir)
        .unwrap()
        .jobs()
        .unwrap()
        .iter()
        .filter_map(|j| j.actual)
        .fold(Micros::ZERO, |a, b| a + b)
}

/// Starts a priced stand-in making the project's pieces and kills it, as a crash would, once the
/// first piece is done.
fn stopped_part_way(dir: &Path) {
    let mut child = studio(&[
        "generate",
        &dir.to_string_lossy(),
        "--stand-in=priced",
        "--approve",
        "1",
    ])
    .stderr(Stdio::piped())
    .stdout(Stdio::null())
    .spawn()
    .unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    while let Some(Ok(line)) = lines.next() {
        if line.starts_with("job done") {
            break;
        }
    }
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn todays_amount_is_the_one_in_the_days_spending_file_with_the_day_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let projects = tmp.path().join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    let board = api.cost_board(&projects).unwrap();
    assert_eq!(board.today.spent, Micros::ZERO);
    assert_eq!(board.today.limit, api.caps().day);

    let ledger = FileLedger::at(tmp.path().join("spend.json"));
    ledger.add(Micros(1_230_000)).unwrap();
    let board = api.cost_board(&projects).unwrap();
    assert_eq!(board.today.spent, ledger.spent_today().unwrap());
    assert_eq!(board.today.spent, Micros(1_230_000));
    assert_eq!(board.today.left(), api.caps().day - Micros(1_230_000));
}

#[test]
fn a_projects_amount_is_the_sum_of_its_jobs_and_every_job_is_listed_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = project(&api, tmp.path());
    let out = studio(&[
        "generate",
        &dir.to_string_lossy(),
        "--stand-in=priced",
        "--approve",
        "1",
    ])
    .output()
    .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let board = api.cost_board(tmp.path()).unwrap();
    let mine = board.projects.iter().find(|p| p.dir == dir).unwrap();
    let title = ProjectStore::open(&dir).unwrap().project().title.clone();
    assert_eq!(mine.title, title);
    assert_eq!(mine.spending.spent, spent(&dir));
    assert!(mine.spending.spent > Micros::ZERO);
    assert_eq!(mine.spending.limit, api.caps().project);

    let queue = api.queue(tmp.path()).unwrap();
    let jobs = ProjectStore::open(&dir).unwrap().jobs().unwrap();
    assert_eq!(queue.items.len(), jobs.len());
    for item in &queue.items {
        assert_eq!(item.state, JobShown::Done);
        assert_eq!(item.project, title);
        assert!(!item.what.is_empty() && !item.model.is_empty());
        assert!(item.cost.is_some());
    }
}

#[test]
fn a_run_stopped_part_way_says_what_was_made_what_is_left_and_its_price_and_nothing_is_paid_twice()
{
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = project(&api, tmp.path());
    let whole = whole_price(&dir);
    stopped_part_way(&dir);

    let queue = api.queue(tmp.path()).unwrap();
    let stopped = queue
        .stopped
        .iter()
        .find(|s| s.dir == dir)
        .expect("the stopped run is shown");
    // What was made plus what is left is the whole run, wherever it stopped.
    let made_and_left = stopped.made + stopped.left.iter().map(|l| l.count).sum::<u32>();
    assert_eq!(made_and_left, 16, "{stopped:?}");
    assert_eq!(stopped.spent, spent(&dir));
    assert_eq!(stopped.spent + stopped.price, whole, "{stopped:?}");

    // While a program works on it, it is running, not stopped.
    let held = topslate_store::WorkLock::take(&dir).unwrap();
    let queue = api.queue(tmp.path()).unwrap();
    assert!(queue.stopped.iter().all(|s| s.dir != dir));
    assert!(queue.items.iter().all(|i| i.state != JobShown::Stopped));
    drop(held);

    // Continuing needs the amount typed: none, words, or too little is refused and spends nothing.
    let before = spent(&dir);
    for typed in ["", "yes", "0.0001"] {
        match api.continue_run(&dir, typed, |_| {}) {
            Err(ApiError::Amount(sentence)) => {
                assert!(sentence.contains(&stopped.price.to_string()), "{sentence}")
            }
            other => panic!("{typed:?}: {other:?}"),
        }
        assert_eq!(spent(&dir), before);
    }
    // With the amount, it finishes: the video is made, and in all the project spent what one
    // uninterrupted run costs.
    let video = api
        .continue_run(&dir, &stopped.price.to_string(), |_| {})
        .unwrap();
    assert!(video.video.exists());
    assert!(video.spent <= stopped.price);
    assert_eq!(spent(&dir), whole);
    let queue = api.queue(tmp.path()).unwrap();
    assert!(queue.stopped.iter().all(|s| s.dir != dir));
}

#[test]
fn a_project_at_its_limit_continued_with_a_large_amount_still_stops_at_the_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = project(&api, tmp.path());
    stopped_part_way(&dir);
    // Spending elsewhere in this project has brought it to its limit.
    {
        let mut store = ProjectStore::open(&dir).unwrap();
        let mut row = store.jobs().unwrap().into_iter().next().unwrap();
        row.id = "earlier".into();
        row.idempotency_key = "earlier".into();
        row.state = JobState::Succeeded;
        row.actual = Some(api.caps().project);
        store.put_job(&row).unwrap();
    }
    let before = spent(&dir);
    match api.continue_run(&dir, "100", |_| {}) {
        Err(ApiError::Store(sentence)) => assert!(sentence.contains("limit"), "{sentence}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(spent(&dir), before, "nothing was spent past the limit");
}

#[test]
fn free_placeholders_continue_with_no_amount() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = project(&api, tmp.path());
    let out = studio(&["generate", &dir.to_string_lossy(), "--stand-in"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let queue = api.queue(tmp.path()).unwrap();
    let stopped = queue.stopped.iter().find(|s| s.dir == dir).unwrap();
    assert_eq!(stopped.price, Micros::ZERO);
    assert!(stopped.left.is_empty(), "only the video is left to write");
    let video = api.continue_run(&dir, "", |_| {}).unwrap();
    assert!(video.video.exists());
}

#[test]
fn past_two_hundred_finished_jobs_the_oldest_are_left_out_but_every_open_job_is_listed() {
    let tmp = tempfile::tempdir().unwrap();
    let api = api(tmp.path());
    let dir = project(&api, tmp.path());
    let out = studio(&["generate", &dir.to_string_lossy(), "--stand-in"])
        .output()
        .unwrap();
    assert!(out.status.success());
    {
        let mut store = ProjectStore::open(&dir).unwrap();
        let template = store.jobs().unwrap().into_iter().next().unwrap();
        for n in 0..230 {
            let mut row = template.clone();
            row.id = format!("finished-{n}");
            row.idempotency_key = format!("finished-{n}");
            row.state = JobState::Succeeded;
            row.created_at_ms = 1_000 + n;
            store.put_job(&row).unwrap();
        }
        for n in 0..3 {
            let mut row = template.clone();
            row.id = format!("open-{n}");
            row.idempotency_key = format!("open-{n}");
            row.state = JobState::Queued;
            row.actual = None;
            row.created_at_ms = 10 + n;
            store.put_job(&row).unwrap();
        }
    }
    let queue = api.queue(tmp.path()).unwrap();
    assert_eq!(
        queue.items.len(),
        3 + 200,
        "every open job and 200 finished ones"
    );
    // The open ones come first, even though they are the oldest.
    assert!(
        queue.items[..3]
            .iter()
            .all(|i| i.state == JobShown::Stopped)
    );
    assert!(queue.items[3..].iter().all(|i| i.state == JobShown::Done));
    // Then the newest finished first; the oldest finished are the ones left out.
    let finished: Vec<i64> = queue.items[3..].iter().map(|i| i.at_ms).collect();
    assert!(finished.windows(2).all(|w| w[0] >= w[1]), "newest first");
    assert!(
        !finished.contains(&1_000),
        "the oldest finished job is left out"
    );
    assert!(
        finished.contains(&(1_000 + 229)),
        "the newest finished job is listed"
    );
}

#[test]
fn the_projects_folder_can_be_set_so_a_check_never_reads_a_persons_own_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let default = api(tmp.path()).projects_folder();
    assert!(default.ends_with(topslate_brand::DISPLAY_NAME));
    let set = api(tmp.path()).with_projects_folder(tmp.path().join("elsewhere"));
    assert_eq!(set.projects_folder(), tmp.path().join("elsewhere"));
}
