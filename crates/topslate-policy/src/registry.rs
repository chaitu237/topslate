//! What each command of the program does, declared once, by the name the command is typed with.
//! The command list (`topslate commands --json`), the command reference and the tools an agent is
//! given are all made from this table, so none of them can say something different.
//!
//! A test in the command-line crate fails when a command has no entry here, or an entry names a
//! command that is gone. Add a command, and its entry, together.

use crate::{Effects, Spend};

/// The key commands change what the program may spend (the key is the means to spend), so they are
/// the person's alone: an agent is never allowed to run them.
fn key(spend: Spend, writes: bool) -> Effects {
    Effects {
        writes,
        spend,
        changes_limits: true,
        ..Effects::nothing()
    }
}

/// Every command path with its declaration.
fn table() -> Vec<(&'static str, Effects)> {
    vec![
        // Makes a project folder, and may read a spec file.
        ("new", Effects::writes()),
        // Calls the text provider, which costs money.
        ("research", Effects::spends(Spend::Unknown)),
        // Writes a placeholder script from the brief's own words; no model, free.
        ("draft", Effects::writes()),
        ("status", Effects::reads()),
        // Copies the creator's own video files into the project and makes proxies; free.
        ("import", Effects::writes()),
        ("assets", Effects::reads()),
        // Writes new files for another editor; free. It never replaces a file that is there.
        ("export-timeline", Effects::writes()),
        // Cutting and trimming change the project and its spec file; nothing is made or spent.
        ("edit split", Effects::writes()),
        ("edit trim", Effects::writes()),
        ("edit roll", Effects::writes()),
        ("edit slip", Effects::writes()),
        ("edit delete", Effects::writes()),
        ("edit move", Effects::writes()),
        // Hearing words is free with a local recogniser and costs with the provider's own.
        ("transcribe", Effects::spends(Spend::Unknown)),
        ("transcript", Effects::reads()),
        ("cut", Effects::writes()),
        // A text model, which costs money, or the free stand-in. The answer is kept.
        ("highlights", Effects::spends(Spend::Unknown)),
        // One new project per highlight, copied from footage already in this one. Free.
        ("clips", Effects::writes()),
        ("undo", Effects::writes()),
        ("redo", Effects::writes()),
        // Free. It also remembers the options it is given, which is a write: a tool that passes an
        // option declares that itself.
        ("estimate", Effects::reads()),
        ("generate", Effects::spends(Spend::Unknown)),
        // One picture, voice or music track: a provider call, which costs money, or the free stand-in.
        ("make", Effects::spends(Spend::Unknown)),
        // Waits for and collects jobs already started (and paid for) at the provider; starts nothing.
        ("resume", Effects::writes()),
        // Writes videos from what is already made; makes nothing that costs.
        ("render", Effects::writes()),
        ("run", Effects::spends(Spend::Unknown)),
        // Looks at the helper, the data files and (free) the provider's model list.
        ("doctor", Effects::reads()),
        ("commands", Effects::nothing()),
        // Starts a server. What an agent may do through it is decided call by call.
        ("mcp", Effects::nothing()),
        ("key set", key(Spend::None, true)),
        // With `--spend` it makes a few small paid calls.
        ("key test", key(Spend::Unknown, false)),
        ("key delete", key(Spend::None, true)),
        ("spec check", Effects::reads()),
        ("models list", Effects::nothing()),
        // Reads the file it is pointed at, to hash it.
        ("models check", Effects::reads()),
        // A stand-in sidecar writes the recording it is asked for, where it is told to.
        ("sidecar stand-in", Effects::writes()),
        // Reads the recording it is given and the model file; writes only its own temporary files.
        ("sidecar whisper", Effects::reads()),
        // Writes its own script into its folder and the recordings it is asked for.
        ("sidecar parler", Effects::writes()),
        // A conversation whose assistant uses the ten tools: it can write, and it can spend, but only
        // after the person is shown the price and says yes. The policy decides each call.
        ("chat", Effects::spends(Spend::Unknown)),
    ]
}

/// The effects of a command, by its path (`generate`, `key set`). `None` when nobody declared it.
pub fn declared(command: &str) -> Option<Effects> {
    table()
        .into_iter()
        .find(|(name, _)| *name == command)
        .map(|(_, effects)| effects)
}

/// Every command path with a declaration.
pub fn declared_commands() -> Vec<&'static str> {
    table().into_iter().map(|(name, _)| name).collect()
}

/// The effects in plain words, for descriptions and the command reference.
pub fn describe_effects(effects: &Effects) -> String {
    let mut parts: Vec<String> = Vec::new();
    if effects.changes_limits {
        parts.push(
            "Changes what the program may do (a key, a limit or a level): only the person does this."
                .to_string(),
        );
    }
    if effects.writes {
        parts.push("Reads and changes files.".to_string());
    } else if effects.reads {
        parts.push("Reads files and changes nothing.".to_string());
    }
    match effects.spend {
        Spend::None => {}
        Spend::Unknown => {
            parts.push("SPENDS MONEY: it needs a person's approval of the price.".to_string())
        }
        Spend::Known(price) => parts.push(format!("SPENDS about {price}: it needs approval.")),
    }
    if effects.publish.is_some() {
        parts.push("Publishes to a channel.".to_string());
    }
    if parts.is_empty() {
        "Reads and writes nothing.".to_string()
    } else {
        parts.join(" ")
    }
}
