//! Model output is data: it is checked against the schema that was asked
//! for, and rejected if it does not fit. Never repaired, never trusted.

use serde_json::{Value, json};
use topslate_providers::schema::check;

fn storyboard() -> Value {
    json!({
        "type": "object",
        "required": ["scenes"],
        "properties": {
            "scenes": {
                "type": "array", "minItems": 2, "maxItems": 3,
                "items": {
                    "type": "object",
                    "required": ["title", "seconds"],
                    "properties": {
                        "title": { "type": "string", "minLength": 1, "maxLength": 20 },
                        "seconds": { "type": "integer", "minimum": 3, "maximum": 60 },
                        "camera": { "type": "string", "enum": ["a", "b"] },
                        "ratio": { "type": "number" },
                        "loud": { "type": "boolean" }
                    }
                }
            }
        }
    })
}

fn bad(value: Value) -> String {
    check(&value, &storyboard()).expect_err("should not fit")
}

#[test]
fn a_fitting_value_passes() {
    let value = json!({ "scenes": [
        { "title": "One", "seconds": 5, "camera": "a", "ratio": 1.5, "loud": true },
        { "title": "Two", "seconds": 60 }] });
    assert_eq!(check(&value, &storyboard()), Ok(()));
    // Fields the schema does not mention are left alone.
    let extra = json!({ "scenes": [{ "title": "One", "seconds": 5, "x": 1 }, { "title": "Two", "seconds": 5 }], "more": [] });
    assert_eq!(check(&extra, &storyboard()), Ok(()));
}

#[test]
fn a_value_that_does_not_fit_is_refused_with_where_and_why() {
    assert!(bad(json!({ "scenes": "lots" })).contains("scenes"));
    assert!(bad(json!({})).contains("scenes"));
    assert!(bad(json!([])).contains("object"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 5 }] })).contains("at least 2"));
    let four = json!({ "scenes": (0..4).map(|i| json!({ "title": format!("s{i}"), "seconds": 5 })).collect::<Vec<_>>() });
    assert!(bad(four).contains("at most 3"));
    let missing = bad(json!({ "scenes": [{ "title": "One" }, { "title": "Two", "seconds": 5 }] }));
    assert!(
        missing.contains("scenes[0]") && missing.contains("seconds"),
        "{missing}"
    );
    assert!(
        bad(json!({ "scenes": [{ "title": "", "seconds": 5 }, { "title": "Two", "seconds": 5 }] }))
            .contains("title")
    );
    assert!(bad(json!({ "scenes": [{ "title": "x".repeat(21), "seconds": 5 }, { "title": "Two", "seconds": 5 }] })).contains("at most 20"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 2 }, { "title": "Two", "seconds": 5 }] })).contains("at least 3"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 61 }, { "title": "Two", "seconds": 5 }] })).contains("at most 60"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 5.5 }, { "title": "Two", "seconds": 5 }] })).contains("integer"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": "5" }, { "title": "Two", "seconds": 5 }] })).contains("integer"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 5, "camera": "z" }, { "title": "Two", "seconds": 5 }] })).contains("one of"));
    assert!(bad(json!({ "scenes": [{ "title": "One", "seconds": 5, "loud": "yes" }, { "title": "Two", "seconds": 5 }] })).contains("boolean"));
    assert!(
        bad(json!({ "scenes": [{ "title": 7, "seconds": 5 }, { "title": "Two", "seconds": 5 }] }))
            .contains("string")
    );
}

#[test]
fn a_schema_this_checker_does_not_understand_is_an_error_not_a_pass() {
    let value = json!({ "a": 1 });
    let exotic =
        json!({ "type": "object", "properties": { "a": { "anyOf": [{ "type": "integer" }] } } });
    assert!(
        check(&value, &exotic).is_err(),
        "an unknown rule must never let anything through"
    );
    assert!(check(&json!(1), &json!({ "type": "weird" })).is_err());
    assert_eq!(
        check(&json!(1), &json!({})),
        Ok(()),
        "no constraints, nothing to fail"
    );
}

#[test]
fn a_type_can_be_a_list_of_words_so_a_value_may_be_empty_or_null() {
    let schema = json!({ "type": ["string", "null"], "minLength": 2, "$comment": "a note" });
    assert_eq!(check(&json!("ok"), &schema), Ok(()));
    assert_eq!(check(&Value::Null, &schema), Ok(()));
    let error = check(&json!(5), &schema).unwrap_err();
    assert!(
        error.contains("string") && error.contains("null"),
        "{error}"
    );
    assert!(
        check(&json!("x"), &schema)
            .unwrap_err()
            .contains("at least 2")
    );
    // A list with a word this version does not know is not silently accepted.
    assert!(check(&json!(1), &json!({ "type": ["number", "money"] })).is_err());
    assert!(check(&json!(1), &json!({ "type": [] })).is_err());
}
