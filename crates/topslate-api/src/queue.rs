//! The Queue screen's side of the door (E17): what has been spent today and on each project, every
//! job of the projects in the projects folder with its state in words, the runs that did not finish
//! and where each will pick up, and continuing one, which needs the price typed when it costs money.
//!
//! The limits are shown, never raised: continuing passes only `--approve` with the amount typed, so
//! a run that would pass a limit still stops there. Looking changes nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use topslate_core::Micros;
use topslate_jobs::{DayLedger, FileLedger};
use topslate_pipeline::DIRECT_PROMPT_VERSION;
use topslate_store::{JobRow, JobState, ProjectStore};

use crate::{
    Answer, Api, ApiError, FirstVideo, GenModel, PROJECT_EXTENSION, Progress, VideoChoices,
    VideoRun,
};

/// An amount spent against its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spending {
    pub spent: Micros,
    pub limit: Micros,
}

impl Spending {
    /// What may still be spent; nothing when the limit is reached.
    pub fn left(&self) -> Micros {
        if self.limit > self.spent {
            self.limit - self.spent
        } else {
            Micros::ZERO
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectSpending {
    pub title: String,
    pub dir: PathBuf,
    /// What its finished jobs cost, against the project limit.
    pub spending: Spending,
    /// The prices of the jobs under way, counted against the limit until they finish.
    pub held: Micros,
}

/// Today's spending and each project's, most spent first.
#[derive(Debug, Clone, PartialEq)]
pub struct CostBoard {
    pub today: Spending,
    pub projects: Vec<ProjectSpending>,
}

/// A job's state, as the screen says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobShown {
    /// A program is making it now.
    Running,
    /// Started at the provider, which is making it.
    AtProvider,
    /// The program making it stopped (closed, crashed) before it finished; continuing makes it.
    Stopped,
    /// Stopped before spending, because a spending limit would have been passed.
    AtLimit,
    Done,
    /// It did not work; the reason, in the program's words.
    Failed(String),
    Cancelled,
}

impl JobShown {
    /// Under way or waiting: listed before the finished ones.
    pub fn is_open(&self) -> bool {
        matches!(
            self,
            JobShown::Running | JobShown::AtProvider | JobShown::Stopped | JobShown::AtLimit
        )
    }
}

/// One job: one picture, voice, music track, word timing, piece of research or video.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueItem {
    pub project: String,
    pub dir: PathBuf,
    /// What it makes, by the program's own name for the kind (`image`, `speech`, `music`, …).
    pub what: String,
    pub model: String,
    /// Its price before it ran.
    pub price: Micros,
    /// What it cost, once finished.
    pub cost: Option<Micros>,
    pub state: JobShown,
    /// When it was asked for, in milliseconds since 1970.
    pub at_ms: i64,
}

/// Pieces of one kind a run has still to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftToMake {
    pub what: String,
    pub count: u32,
    pub price: Micros,
}

/// A project whose video was not finished: what was made (never paid for again), what is left and
/// its price. Continuing picks up there.
#[derive(Debug, Clone, PartialEq)]
pub struct StoppedRun {
    pub project: String,
    pub dir: PathBuf,
    pub made: u32,
    pub spent: Micros,
    /// Empty when everything is made and only the video is left to write.
    pub left: Vec<LeftToMake>,
    /// The price of what is left.
    pub price: Micros,
    /// What it was being made with; continuing uses the same.
    pub maker: GenModel,
}

/// Every job, the open ones first, and the runs that did not finish.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Queue {
    pub stopped: Vec<StoppedRun>,
    pub items: Vec<QueueItem>,
}

/// The most finished jobs listed; the open ones are always all listed.
const FINISHED_SHOWN: usize = 200;

/// Jobs a run makes, as against one-offs made on the Generate screen and slow jobs collected by
/// `topslate resume`.
fn of_a_run(job: &JobRow) -> bool {
    job.prompt_version != DIRECT_PROMPT_VERSION
}

fn total(jobs: &[JobRow]) -> Micros {
    jobs.iter().filter_map(|j| j.actual).sum()
}

fn title_of(store: &ProjectStore) -> String {
    store.project().title.clone()
}

impl Api {
    /// The project folders in `root`; a folder that is not a project is left out.
    fn project_dirs(&self, root: &Path) -> Result<Vec<PathBuf>, ApiError> {
        let entries = std::fs::read_dir(root)
            .map_err(|e| ApiError::Store(format!("The projects folder could not be read: {e}.")))?;
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.extension().is_some_and(|x| x == PROJECT_EXTENSION))
            .collect();
        dirs.sort();
        Ok(dirs)
    }

    /// What has been spent today, across every project, from the day's spending file the program
    /// writes.
    pub fn spent_today(&self) -> Result<Micros, ApiError> {
        FileLedger::at(self.ledger_file())
            .spent_today()
            .map_err(|e| ApiError::Store(format!("Today's spending could not be read: {e}.")))
    }

    /// Today's spending, read from the day's spending file the program writes, and each project's
    /// in `root`, read from its jobs.
    pub fn cost_board(&self, root: &Path) -> Result<CostBoard, ApiError> {
        let caps = self.caps();
        let spent_today = self.spent_today()?;
        let mut projects = Vec::new();
        for dir in self.project_dirs(root)? {
            // A project that cannot be read is shown on Home with the reason; here it is left out.
            let Ok(store) = ProjectStore::open(&dir) else {
                continue;
            };
            let Ok(jobs) = store.jobs() else { continue };
            if jobs.is_empty() {
                continue;
            }
            let spent = total(&jobs);
            let committed = store.committed_spend().unwrap_or(spent);
            projects.push(ProjectSpending {
                title: title_of(&store),
                dir,
                spending: Spending {
                    spent,
                    limit: caps.project,
                },
                held: if committed > spent {
                    committed - spent
                } else {
                    Micros::ZERO
                },
            });
        }
        projects.sort_by(|a, b| {
            b.spending
                .spent
                .cmp(&a.spending.spent)
                .then(a.title.cmp(&b.title))
        });
        Ok(CostBoard {
            today: Spending {
                spent: spent_today,
                limit: caps.day,
            },
            projects,
        })
    }

    /// Every job of the projects in `root`, the open ones first and then the newest, and the runs
    /// that did not finish with what is left of each.
    pub fn queue(&self, root: &Path) -> Result<Queue, ApiError> {
        let mut queue = Queue::default();
        for dir in self.project_dirs(root)? {
            let Ok(store) = ProjectStore::open(&dir) else {
                continue;
            };
            let Ok(jobs) = store.jobs() else { continue };
            if jobs.is_empty() {
                continue;
            }
            let title = title_of(&store);
            drop(store);
            let working = topslate_store::is_working(&dir);
            for job in &jobs {
                queue.items.push(QueueItem {
                    project: title.clone(),
                    dir: dir.clone(),
                    what: job.kind.clone(),
                    model: job.model.clone(),
                    price: job.estimated,
                    cost: job.actual,
                    state: shown(job, working),
                    at_ms: job.created_at_ms,
                });
            }
            if let Some(stopped) = self.stopped_from(&dir, &title, &jobs, working)? {
                queue.stopped.push(stopped);
            }
        }
        queue.items.sort_by(|a, b| {
            b.state
                .is_open()
                .cmp(&a.state.is_open())
                .then(b.at_ms.cmp(&a.at_ms))
        });
        let open = queue.items.iter().filter(|i| i.state.is_open()).count();
        queue.items.truncate(open + FINISHED_SHOWN);
        Ok(queue)
    }

    /// The project's unfinished run and where it will pick up, or nothing when it is finished, has
    /// never been run, or a program is working on it now.
    pub fn stopped_run(&self, dir: &Path) -> Result<Option<StoppedRun>, ApiError> {
        let store = super::open(dir)?;
        let jobs = store.jobs().map_err(super::store_error)?;
        let title = title_of(&store);
        drop(store);
        self.stopped_from(dir, &title, &jobs, topslate_store::is_working(dir))
    }

    fn stopped_from(
        &self,
        dir: &Path,
        title: &str,
        jobs: &[JobRow],
        working: bool,
    ) -> Result<Option<StoppedRun>, ApiError> {
        let run: Vec<&JobRow> = jobs.iter().filter(|j| of_a_run(j)).collect();
        if working || run.is_empty() {
            return Ok(None);
        }
        let made: HashSet<&str> = run
            .iter()
            .filter(|j| j.state == JobState::Succeeded)
            .map(|j| j.idempotency_key.as_str())
            .collect();
        let unfinished = run
            .iter()
            .any(|j| !made.contains(j.idempotency_key.as_str()));
        if !unfinished && super::latest_video(&dir.join("renders")).is_some() {
            return Ok(None);
        }
        let maker = maker_of(&run);
        let mut args = vec![dir.to_string_lossy().into_owned()];
        if let Some(flag) = stand_in_flag(maker) {
            args.push(flag.to_string());
        }
        let estimate = match self.run("estimate", &args, None)? {
            Answer::Done(value) => value,
            // Its price cannot be said (the script has a problem, say): the Studio shows why.
            _ => return Ok(None),
        };
        let left: Vec<LeftToMake> = estimate["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|line| {
                let count = line["count"].as_u64()? as u32;
                (count > 0).then(|| LeftToMake {
                    what: line["kind"].as_str().unwrap_or_default().to_string(),
                    count,
                    price: Micros(line["cost"].as_i64().unwrap_or(0)),
                })
            })
            .collect();
        let owned: Vec<JobRow> = run.iter().map(|j| (*j).clone()).collect();
        Ok(Some(StoppedRun {
            project: title.to_string(),
            dir: dir.to_path_buf(),
            made: made.len() as u32,
            spent: total(&owned),
            left,
            price: Micros(estimate["total"].as_i64().unwrap_or(0)),
            maker,
        }))
    }

    /// Continues the project's unfinished run with what it was being made with: what was made is
    /// used again at no cost, the rest is made, and the video is written. When what is left costs
    /// money, `typed` must be an amount that covers it; it is passed as the approval and nothing
    /// else, so the limits still hold.
    pub fn continue_run(
        &self,
        dir: &Path,
        typed: &str,
        progress: impl FnMut(Progress),
    ) -> Result<FirstVideo, ApiError> {
        let stopped = self.stopped_run(dir)?.ok_or_else(|| {
            ApiError::Store(
                "This project has nothing left to continue, or it is being made now.".into(),
            )
        })?;
        let need = stopped.price;
        let approval = if need > Micros::ZERO {
            let typed = typed.trim();
            let amount = Micros::from_dollars(typed);
            match amount {
                _ if typed.is_empty() => {
                    return Err(ApiError::Amount(format!(
                        "What is left costs {need}. To approve it, type the amount: {need}."
                    )));
                }
                None => {
                    return Err(ApiError::Amount(format!(
                        "That is not an amount. What is left costs {need}; type {need} to approve it."
                    )));
                }
                Some(amount) if amount < need => {
                    return Err(ApiError::Amount(format!(
                        "{amount} does not cover what is left, which costs {need}. Type {need} to approve it."
                    )));
                }
                Some(amount) => Some(amount),
            }
        } else {
            None
        };
        let choices = VideoChoices {
            maker: stopped.maker,
            language: None,
            voice: None,
        };
        match self.video_run(dir, &choices, approval, progress)? {
            VideoRun::Made(video) => Ok(video),
            VideoRun::NeedsYes { message, .. } => Err(ApiError::Store(format!(
                "It stopped before spending anything more: {message}"
            ))),
        }
    }
}

fn shown(job: &JobRow, working: bool) -> JobShown {
    match job.state {
        JobState::Queued | JobState::Running if working => JobShown::Running,
        JobState::Queued | JobState::Running => JobShown::Stopped,
        JobState::Submitted => JobShown::AtProvider,
        JobState::WaitingForApproval => JobShown::AtLimit,
        JobState::Succeeded => JobShown::Done,
        JobState::Failed => JobShown::Failed(job.error.clone().unwrap_or_default()),
        JobState::Cancelled => JobShown::Cancelled,
    }
}

/// What a run was made with: the stand-ins (priced when their jobs had prices), or the provider.
fn maker_of(run: &[&JobRow]) -> GenModel {
    if run.iter().all(|j| j.provider == "stand-in") {
        if run.iter().any(|j| j.estimated > Micros::ZERO) {
            GenModel::PricedStandIn
        } else {
            GenModel::StandIn
        }
    } else {
        GenModel::Provider
    }
}

fn stand_in_flag(maker: GenModel) -> Option<&'static str> {
    match maker {
        GenModel::StandIn => Some("--stand-in"),
        GenModel::PricedStandIn => Some("--stand-in=priced"),
        GenModel::Provider => None,
    }
}
