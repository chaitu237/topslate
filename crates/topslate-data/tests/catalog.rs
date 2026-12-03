//! The model-entry files (`data/catalog/*.toml`): what a model can do, the controls it takes and
//! its price rule, checked when the program starts. A bad file is refused with its line and why.

use std::collections::BTreeMap;

use topslate_core::Micros;
use topslate_data::catalog::{Capability, ControlKind, PriceRule, Usage, parse_catalog};

const GOOD: &str = r#"
[provider]
id = "example"
name = "Example"
read_on = "2026-11-18"
source = "https://example.com/pricing"

[[model]]
id = "example-video-1"
name = "Example Video 1"
capabilities = ["video"]
inputs = ["prompt", "first_frame", "last_frame"]
job = "async"

[[model.control]]
key = "duration_seconds"
kind = "choice"
values = ["5", "10"]
default = "5"

[[model.control]]
key = "seed"
kind = "integer"
min = 0
max = 4294967295
optional = true

[model.price]
rule = "per_second"
amount = "0.07"

[[model]]
id = "example-image-1"
name = "Example Image 1"
capabilities = ["image"]
inputs = ["prompt", "reference_images"]
job = "instant"

[[model.control]]
key = "size"
kind = "choice"
values = ["1k", "2k"]
default = "1k"

[model.price]
rule = "per_choice"
control = "size"
amounts = { "1k" = "0.03", "2k" = "0.05" }

[[model]]
id = "example-upscale-1"
name = "Example Upscale 1"
capabilities = ["upscale"]
inputs = ["video"]
job = "async"
"#;

#[test]
fn a_good_file_reads_into_entries_with_their_controls_and_prices() {
    let entries = parse_catalog("data/catalog/example.toml", GOOD).unwrap();
    assert_eq!(entries.len(), 3);
    let video = &entries[0];
    assert_eq!(video.provider, "example");
    assert_eq!(video.id, "example-video-1");
    assert_eq!(video.capabilities, vec![Capability::Video]);
    assert_eq!(video.read_on, "2026-11-18");
    assert_eq!(video.controls.len(), 2);
    assert!(
        matches!(&video.controls[0].kind, ControlKind::Choice { values, default } if values.len() == 2 && default.as_deref() == Some("5"))
    );
    // Ten seconds of video at $0.07 a second.
    let ten = Usage {
        seconds_ms: Some(10_000),
        ..Usage::default()
    };
    assert_eq!(video.price.cost(&ten).unwrap(), Micros(700_000));
    // A picture's price follows its size.
    let image = &entries[1];
    let mut choices = BTreeMap::new();
    choices.insert("size".to_string(), "2k".to_string());
    let big = Usage {
        choices,
        ..Usage::default()
    };
    assert_eq!(image.price.cost(&big).unwrap(), Micros(50_000));
    // A model with no price rule is listed but cannot be estimated: "not priced".
    assert_eq!(entries[2].price, PriceRule::NotPriced);
    assert!(entries[2].price.cost(&Usage::default()).is_err());
}

/// The file with one line replaced, which must then be refused with that line's number and `why`.
fn refused(from: &str, to: &str, why: &str) {
    assert!(GOOD.contains(from), "the test's own text is wrong: {from}");
    let bad = GOOD.replacen(from, to, 1);
    // The line the change was made on.
    let at = GOOD.find(from).unwrap();
    let line = GOOD[..at].matches('\n').count() + 1;
    let err = parse_catalog("data/catalog/example.toml", &bad)
        .expect_err(&format!("{to} should be refused"))
        .to_string();
    assert!(err.contains("data/catalog/example.toml"), "{err}");
    assert!(
        err.contains(&format!("line {line}")),
        "wanted line {line}: {err}"
    );
    assert!(err.contains(why), "wanted `{why}`: {err}");
}

#[test]
fn a_price_that_is_not_a_decimal_is_refused_with_its_line() {
    refused(r#"amount = "0.07""#, r#"amount = "seven cents""#, "decimal");
}

#[test]
fn a_missing_read_on_date_is_refused() {
    refused(
        r#"read_on = "2026-11-18""#,
        r#"read_on = "soon""#,
        "read_on",
    );
}

#[test]
fn a_source_that_is_not_a_web_page_is_refused() {
    refused(
        r#"source = "https://example.com/pricing""#,
        r#"source = "http://example.com/pricing""#,
        "https",
    );
}

#[test]
fn a_duplicate_model_id_is_refused() {
    refused(
        r#"id = "example-image-1""#,
        r#"id = "example-video-1""#,
        "twice",
    );
}

#[test]
fn a_default_outside_its_choices_is_refused() {
    refused(r#"default = "5""#, r#"default = "7""#, "not one of");
}

#[test]
fn a_price_for_a_choice_that_does_not_exist_is_refused() {
    refused(
        r#"amounts = { "1k" = "0.03", "2k" = "0.05" }"#,
        r#"amounts = { "1k" = "0.03", "2k" = "0.05", "8k" = "0.4" }"#,
        "8k",
    );
}

#[test]
fn a_choice_with_no_price_is_refused() {
    refused(
        r#"amounts = { "1k" = "0.03", "2k" = "0.05" }"#,
        r#"amounts = { "1k" = "0.03" }"#,
        "2k",
    );
}

#[test]
fn an_unknown_capability_is_refused() {
    refused(
        r#"capabilities = ["upscale"]"#,
        r#"capabilities = ["teleport"]"#,
        "teleport",
    );
}

#[test]
fn a_file_that_is_not_toml_is_refused_with_its_line() {
    let bad = GOOD.replacen("[[model]]", "[[model", 1);
    let err = parse_catalog("data/catalog/example.toml", &bad)
        .unwrap_err()
        .to_string();
    assert!(err.contains("line"), "{err}");
}

#[test]
fn the_built_in_catalog_loads() {
    let catalog = topslate_data::catalog::load_catalog().unwrap();
    assert!(
        catalog.iter().any(|m| m.provider == "stand-in"),
        "the free placeholders are listed"
    );
}
