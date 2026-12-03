//! What the tool says, and the exit codes.

use topslate_core::{Flicks, Micros, Problem};

/// Why a command did not finish, with the exit code that says which kind.
#[derive(Debug)]
pub enum Failure {
    /// Something the person typed or pointed at is wrong. Exit 2.
    Usage(String),
    /// It was tried and did not work. Exit 1.
    Failed(String),
    /// It would spend money that has not been approved. Exit 3.
    NeedsApproval { estimate: Micros, message: String },
    /// The project cannot be rendered as it is. Exit 4.
    Blocked(Vec<Problem>),
    /// Stopped by the person. Exit 130.
    Interrupted,
    /// Some of what was asked was done and some was refused. Exit 2. With
    /// `--json`, `done` is printed as the one answer, with the error added to it.
    Partly {
        message: String,
        done: serde_json::Value,
    },
}

impl Failure {
    pub fn code(&self) -> u8 {
        match self {
            Failure::Failed(_) => 1,
            Failure::Usage(_) | Failure::Partly { .. } => 2,
            Failure::NeedsApproval { .. } => 3,
            Failure::Blocked(_) => 4,
            Failure::Interrupted => 130,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Failure::Failed(_) => "failed",
            Failure::Usage(_) | Failure::Partly { .. } => "usage",
            Failure::NeedsApproval { .. } => "needs_approval",
            Failure::Blocked(_) => "blocked",
            Failure::Interrupted => "interrupted",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Failure::Usage(m) | Failure::Failed(m) | Failure::Partly { message: m, .. } => {
                m.clone()
            }
            Failure::NeedsApproval { message, .. } => message.clone(),
            Failure::Blocked(problems) => {
                let mut text = String::from("The project cannot be rendered yet:");
                for problem in problems {
                    text.push_str(&format!("\n  - {}", problem.message));
                }
                text.push_str("\nRun `topslate generate` to make the missing pictures and voices.");
                text
            }
            Failure::Interrupted => "Stopped. Nothing half-written was left behind.".to_string(),
        }
    }

    pub fn report(&self, json: bool) {
        let message = self.message();
        eprintln!("{message}");
        if json {
            let mut error = serde_json::json!({ "code": self.kind(), "message": message });
            if let Failure::NeedsApproval { estimate, .. } = self {
                error["estimate"] = serde_json::json!(estimate);
            }
            match self {
                Failure::Partly { done, .. } => {
                    let mut answer = done.clone();
                    answer["error"] = error;
                    println!("{answer}");
                }
                _ => println!("{}", serde_json::json!({ "error": error })),
            }
        }
    }
}

pub fn print_json(value: &serde_json::Value) {
    println!("{value}");
}

/// Seconds with one decimal.
pub fn seconds(t: Flicks) -> String {
    let tenths = (t.to_millis() + 50) / 100;
    format!("{}.{} s", tenths / 10, tenths % 10)
}

/// A dollar amount rounded up to the next cent, written as a number.
pub fn dollars_up(amount: Micros) -> String {
    let cents = (amount.0.max(0) + 9_999) / 10_000;
    format!("{}.{:02}", cents / 100, cents % 100)
}
