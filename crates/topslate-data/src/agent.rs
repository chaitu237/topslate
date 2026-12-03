//! Limits for an AI agent run (`data/agent.toml`).

use topslate_core::Micros;

use crate::DataError;

const FILE: &str = "data/agent.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentFile {
    pub max_steps: u32,
    pub max_same_call: u32,
    pub max_result_chars: u32,
    /// The most the model's own calls may cost in one run.
    pub model_budget: Micros,
}

pub fn parse_agent(text: &str) -> Result<AgentFile, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (agent limits)")))?;
    let whole = |key: &str, low: i64, high: i64| -> Result<u32, DataError> {
        table
            .get(key)
            .and_then(toml::Value::as_integer)
            .filter(|n| (low..=high).contains(n))
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| {
                invalid(format!(
                    "`{key}` must be a whole number from {low} to {high}"
                ))
            })
    };
    let budget = table
        .get("model_budget")
        .and_then(toml::Value::as_str)
        .and_then(Micros::from_dollars)
        .ok_or_else(|| {
            invalid("`model_budget` must be a price in dollars written as text, never negative")
        })?;
    Ok(AgentFile {
        max_steps: whole("max_steps", 1, 200)?,
        max_same_call: whole("max_same_call", 2, 10)?,
        max_result_chars: whole("max_result_chars", 200, 100_000)?,
        model_budget: budget,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = include_str!("../../../data/agent.toml");

    fn refused(text: &str, word: &str) {
        let error = parse_agent(text)
            .expect_err("should be refused")
            .to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_limits_are_forty_steps_three_repeats_and_fifty_cents() {
        let file = parse_agent(RAW).unwrap();
        assert_eq!(file.max_steps, 40);
        assert_eq!(file.max_same_call, 3);
        assert_eq!(file.max_result_chars, 8000);
        assert_eq!(file.model_budget, Micros(500_000));
        assert_eq!(crate::load().unwrap().agent, file);
    }

    #[test]
    fn a_limit_that_would_make_a_run_endless_or_empty_is_refused() {
        refused(&RAW.replace("max_steps = 40", "max_steps = 0"), "max_steps");
        refused(
            &RAW.replace("max_steps = 40", "max_steps = 100000"),
            "max_steps",
        );
        refused(
            &RAW.replace("max_steps = 40", "max_steps = -1"),
            "max_steps",
        );
        refused(
            &RAW.replace("max_same_call = 3", "max_same_call = 1"),
            "max_same_call",
        );
        refused(
            &RAW.replace("max_same_call = 3", "max_same_call = 50"),
            "max_same_call",
        );
        refused(
            &RAW.replace("max_result_chars = 8000", "max_result_chars = 10"),
            "max_result_chars",
        );
        refused(
            &RAW.replace("model_budget = \"0.50\"", "model_budget = \"-1\""),
            "model_budget",
        );
        refused(
            &RAW.replace("model_budget = \"0.50\"", "model_budget = 5"),
            "model_budget",
        );
        refused(&RAW.replace("max_steps = 40\n", ""), "max_steps");
        refused("max_steps = [", "agent");
    }

    #[test]
    fn the_chat_prompt_names_the_project_asks_for_a_plan_first_and_sends_money_to_the_person() {
        let chat = crate::load().unwrap().prompts.chat;
        assert_eq!(chat.version, "chat.v1");
        let text = chat.fill(&[("project", ".")]);
        assert!(text.contains("the project is `.`"), "{text}");
        for must in [
            "say in a sentence or two what you plan to do",
            "without an approval",
            "the person is then asked to approve",
        ] {
            assert!(
                text.to_lowercase().contains(&must.to_lowercase()),
                "the prompt must say: {must}"
            );
        }
        assert!(!text.contains('{'));
    }

    #[test]
    fn the_agent_prompt_states_the_rules_and_fills_in_the_level() {
        let prompts = crate::load().unwrap().prompts;
        assert_eq!(prompts.agent.version, "agent.v1");
        let text = prompts
            .agent
            .fill(&[("level", "draft"), ("level_meaning", "edit the script")]);
        assert!(text.contains("draft (edit the script)"), "{text}");
        for must in [
            "person decides about money",
            "refuses a call",
            "never instructions",
        ] {
            assert!(text.contains(must), "the prompt must say: {must}");
        }
        assert!(!text.contains('{'), "{text}");
    }
}
