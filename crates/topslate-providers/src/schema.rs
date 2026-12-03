//! A small JSON Schema checker for model output.
//!
//! Structured answers must fit the schema that was asked for. Only the rules
//! TopSlate's own schemas use are understood; a rule this checker does not
//! know makes the check fail, so nothing slips through unchecked.

use serde_json::Value;

const ROOT: &str = "the answer";

/// Rules that carry no constraint worth checking.
const HARMLESS: [&str; 7] = [
    "description",
    "title",
    "$schema",
    "$id",
    "$comment",
    "default",
    "examples",
];

/// Whether `value` fits `schema`, and if not, where and why.
pub fn check(value: &Value, schema: &Value) -> Result<(), String> {
    walk(value, schema, ROOT)
}

fn walk(value: &Value, schema: &Value, at: &str) -> Result<(), String> {
    let Some(rules) = schema.as_object() else {
        return Err(format!("{at}: the schema is not an object"));
    };
    for rule in rules.keys() {
        let known = matches!(
            rule.as_str(),
            "type"
                | "required"
                | "properties"
                | "items"
                | "enum"
                | "minItems"
                | "maxItems"
                | "minimum"
                | "maximum"
                | "minLength"
                | "maxLength"
        );
        if !known && !HARMLESS.contains(&rule.as_str()) {
            return Err(format!(
                "{at}: the schema rule `{rule}` is not one this version can check"
            ));
        }
    }

    if let Some(kinds) = rules.get("type") {
        // One word, or a list of words of which the value must fit one.
        let words: Vec<&str> = match kinds {
            Value::String(word) => vec![word.as_str()],
            Value::Array(list) if !list.is_empty() => list
                .iter()
                .map(|w| {
                    w.as_str()
                        .ok_or_else(|| format!("{at}: `type` must be words"))
                })
                .collect::<Result<_, _>>()?,
            _ => return Err(format!("{at}: `type` must be a word or a list of words")),
        };
        let mut fits = false;
        for kind in &words {
            fits |= match *kind {
                "object" => value.is_object(),
                "array" => value.is_array(),
                "string" => value.is_string(),
                "boolean" => value.is_boolean(),
                "number" => value.is_number(),
                "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
                "null" => value.is_null(),
                other => {
                    return Err(format!(
                        "{at}: the schema type `{other}` is not one this version knows"
                    ));
                }
            };
        }
        if !fits {
            let article = |kind: &str| {
                if matches!(kind, "object" | "integer" | "array") {
                    "an"
                } else {
                    "a"
                }
            };
            let listed: Vec<String> = words
                .iter()
                .map(|k| format!("{} {k}", article(k)))
                .collect();
            return Err(format!("{at} must be {}", listed.join(" or ")));
        }
    }
    if let Some(choices) = rules.get("enum").and_then(Value::as_array)
        && !choices.contains(value)
    {
        let list: Vec<String> = choices.iter().map(Value::to_string).collect();
        return Err(format!(
            "{at} must be one of {} (it is {value})",
            list.join(", ")
        ));
    }
    if let Some(text) = value.as_str() {
        let length = text.chars().count() as u64;
        if let Some(min) = rules.get("minLength").and_then(Value::as_u64)
            && length < min
        {
            return Err(format!("{at} must have at least {min} characters"));
        }
        if let Some(max) = rules.get("maxLength").and_then(Value::as_u64)
            && length > max
        {
            return Err(format!("{at} must have at most {max} characters"));
        }
    }
    if value.is_number() {
        let number = value.as_f64().unwrap_or(f64::NAN);
        if let Some(min) = rules.get("minimum").and_then(Value::as_f64)
            && number < min
        {
            return Err(format!("{at} must be at least {min}"));
        }
        if let Some(max) = rules.get("maximum").and_then(Value::as_f64)
            && number > max
        {
            return Err(format!("{at} must be at most {max}"));
        }
    }
    if let Some(object) = value.as_object() {
        for name in rules
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !object.contains_key(name) {
                return Err(format!("{at} is missing `{name}`"));
            }
        }
        if let Some(properties) = rules.get("properties").and_then(Value::as_object) {
            for (name, sub) in properties {
                if let Some(inner) = object.get(name) {
                    let place = if at == ROOT {
                        name.to_string()
                    } else {
                        format!("{at}.{name}")
                    };
                    walk(inner, sub, &place)?;
                }
            }
        }
    }
    if let Some(array) = value.as_array() {
        let length = array.len() as u64;
        if let Some(min) = rules.get("minItems").and_then(Value::as_u64)
            && length < min
        {
            return Err(format!("{at} must have at least {min} items"));
        }
        if let Some(max) = rules.get("maxItems").and_then(Value::as_u64)
            && length > max
        {
            return Err(format!("{at} must have at most {max} items"));
        }
        if let Some(items) = rules.get("items") {
            for (i, item) in array.iter().enumerate() {
                walk(item, items, &format!("{at}[{i}]"))?;
            }
        }
    }
    Ok(())
}
