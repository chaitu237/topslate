//! Money spent today, across every project.

use std::fs::{self, File, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use topslate_core::Micros;

use crate::JobError;

pub trait DayLedger: Send + Sync {
    fn spent_today(&self) -> Result<Micros, JobError>;
    fn add(&self, amount: Micros) -> Result<(), JobError>;
}

/// A ledger in memory, for tests and one-off runs.
#[derive(Default)]
pub struct MemoryLedger(Mutex<Micros>);

impl DayLedger for MemoryLedger {
    fn spent_today(&self) -> Result<Micros, JobError> {
        Ok(*self.0.lock().unwrap_or_else(|p| p.into_inner()))
    }
    fn add(&self, amount: Micros) -> Result<(), JobError> {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) += amount;
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Day {
    date: String,
    spent: Micros,
}

type Clock = Box<dyn Fn() -> String + Send + Sync>;

/// A ledger in a small file outside any project, keyed by the UTC date.
pub struct FileLedger {
    file: PathBuf,
    today: Clock,
    lock: Mutex<()>,
}

impl FileLedger {
    pub fn at(file: PathBuf) -> FileLedger {
        FileLedger::with_clock(file, Box::new(utc_date))
    }

    /// For tests: `today` says what day it is.
    pub fn with_clock(file: PathBuf, today: Clock) -> FileLedger {
        FileLedger {
            file,
            today,
            lock: Mutex::new(()),
        }
    }

    /// `~/Library/Application Support/<bundle id>/spend.json`.
    pub fn default_path() -> PathBuf {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
        home.join("Library/Application Support")
            .join(topslate_brand::BUNDLE_ID)
            .join("spend.json")
    }

    /// Holds the file's own lock, so another instance or program waits its turn.
    fn lock_file(&self, exclusive: bool) -> Result<File, JobError> {
        let fail = |e: std::io::Error| JobError::Ledger(e.to_string());
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(fail)?;
        }
        let guard = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.file.with_extension("json.lock"))
            .map_err(fail)?;
        if exclusive {
            guard.lock().map_err(fail)?;
        } else {
            guard.lock_shared().map_err(fail)?;
        }
        Ok(guard)
    }

    fn read(&self) -> Result<Day, JobError> {
        match fs::read_to_string(&self.file) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| JobError::Ledger(format!("{}: {e}", self.file.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Day::default()),
            Err(e) => Err(JobError::Ledger(e.to_string())),
        }
    }
}

impl DayLedger for FileLedger {
    fn spent_today(&self) -> Result<Micros, JobError> {
        let _held = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let _file = self.lock_file(false)?;
        let day = self.read()?;
        Ok(if day.date == (self.today)() {
            day.spent
        } else {
            Micros::ZERO
        })
    }

    fn add(&self, amount: Micros) -> Result<(), JobError> {
        let _held = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let _file = self.lock_file(true)?;
        let today = (self.today)();
        let mut day = self.read()?;
        if day.date != today {
            day = Day {
                date: today,
                spent: Micros::ZERO,
            };
        }
        day.spent += amount;
        let fail = |e: std::io::Error| JobError::Ledger(e.to_string());
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(fail)?;
        }
        let temporary = self.file.with_extension("json.writing");
        let text = serde_json::to_string(&day).map_err(|e| JobError::Ledger(e.to_string()))?;
        fs::write(&temporary, text).map_err(fail)?;
        fs::rename(&temporary, &self.file).map_err(fail)
    }
}

/// Today's date in UTC, as `YYYY-MM-DD`.
pub fn utc_date() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date((seconds / 86_400) as i64)
}

/// The calendar date `days` after 1 January 1970 (Howard Hinnant's method).
pub fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
