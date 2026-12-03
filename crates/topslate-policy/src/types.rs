use serde::Serialize;
use topslate_core::Micros;

/// How much an agent may do on its own. Higher includes everything lower.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Level {
    /// Read, explain and propose. Changes nothing.
    Advise = 0,
    /// Also edit the script and the project. Spends nothing.
    Draft = 1,
    /// Also make pictures, voices and videos, within the spending limits.
    Make = 2,
    /// Also publish, to channels with standing permission, with the label and the checks.
    Publish = 3,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Advise, Level::Draft, Level::Make, Level::Publish];

    pub fn number(self) -> u8 {
        self as u8
    }

    pub fn from_number(number: u8) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.number() == number)
    }

    /// The word used in messages. The same words are in `data/policy.toml` (a test keeps them equal).
    pub fn name(self) -> &'static str {
        match self {
            Level::Advise => "advise",
            Level::Draft => "draft",
            Level::Make => "make",
            Level::Publish => "publish",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Actor {
    Person,
    Agent,
}

/// Whether every path the action touches, resolved by the folder guard, is inside a folder the
/// action may use.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Places {
    Inside,
    Outside,
}

/// What an action may cost.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Spend {
    /// It cannot spend.
    None,
    /// It may spend, and the price is not known yet: only the level and the approval are checked,
    /// and the command's own gate checks the price.
    Unknown,
    Known(Micros),
}

/// An action that puts something on a channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Publish {
    pub channel: String,
    /// The platform's AI-content label is set.
    pub ai_label: bool,
    /// The research, voice and sameness checks all passed.
    pub checks_passed: bool,
}

/// What an action does. Declared by whoever defines the action, never guessed from its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Effects {
    pub reads: bool,
    pub writes: bool,
    pub spend: Spend,
    pub publish: Option<Publish>,
    /// Changes a spending limit, the level or a folder the agent may use.
    pub changes_limits: bool,
    pub places: Places,
}

impl Effects {
    /// Does nothing to anything (a list of commands, for example).
    pub fn nothing() -> Effects {
        Effects {
            reads: false,
            writes: false,
            spend: Spend::None,
            publish: None,
            changes_limits: false,
            places: Places::Inside,
        }
    }

    pub fn reads() -> Effects {
        Effects {
            reads: true,
            ..Effects::nothing()
        }
    }

    pub fn writes() -> Effects {
        Effects {
            writes: true,
            reads: true,
            ..Effects::nothing()
        }
    }

    pub fn spends(spend: Spend) -> Effects {
        Effects {
            spend,
            ..Effects::writes()
        }
    }

    pub fn outside(mut self) -> Effects {
        self.places = Places::Outside;
        self
    }

    fn touches_something(&self) -> bool {
        self.reads || self.writes || self.spend != Spend::None || self.publish.is_some()
    }

    pub(crate) fn touches_a_place(&self) -> bool {
        self.touches_something()
    }
}

/// An action to decide on. `effects` is `None` for an action nobody declared the effects of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Action {
    pub name: String,
    pub actor: Actor,
    pub effects: Option<Effects>,
}

/// What is left under each spending limit.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Room {
    pub project: Micros,
    pub day: Micros,
}

/// Publishing permissions and the day's count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Publishing {
    /// Channels the person has authorised, for good.
    pub standing: Vec<String>,
    pub max_per_day: u32,
    pub published_today: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Context {
    pub level: Level,
    pub room: Room,
    /// The amount a person approved for this action, if any.
    pub approval: Option<Micros>,
    /// The most one approval may be.
    pub max_approve: Micros,
    /// The most this level may spend without asking. 0 means every spend asks.
    pub auto_spend: Micros,
    pub publishing: Publishing,
}

/// The answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    Allow,
    /// A person's yes would make it allowed. `price` is what it would cost, when that is known.
    Ask {
        price: Option<Micros>,
        reason: String,
        rule: &'static str,
    },
    /// Not allowed, and nothing said or approved changes that.
    Refuse {
        reason: String,
        rule: &'static str,
    },
}

impl Decision {
    pub fn rule(&self) -> Option<&'static str> {
        match self {
            Decision::Allow => None,
            Decision::Ask { rule, .. } | Decision::Refuse { rule, .. } => Some(rule),
        }
    }

    pub fn is_allow(&self) -> bool {
        matches!(self, Decision::Allow)
    }

    pub fn is_refuse(&self) -> bool {
        matches!(self, Decision::Refuse { .. })
    }
}
