//! Recipe files (`data/recipes/*.toml`, F5): how to reach a provider described as data, with no code
//! in it. A recipe that would break a safety rule is refused when it is read, with the reason.

use topslate_data::recipe::{JsonPath, parse_recipe};

pub const EXAMPLE: &str = r#"
[provider]
id = "example"
name = "Example"
base_url = "https://api.example.com/"
result_hosts = ["cdn.example.com"]
auth = { header = "Authorization", scheme = "Bearer", key_name = "example_api_key" }

[model]
id = "example-video-1"
capability = "video"

[start]
method = "POST"
path = "v1/videos"
body = '{"prompt": "{{prompt}}", "duration": {{duration_seconds}}, "aspect_ratio": "{{aspect}}"}'
job_id = "$.id"

[poll]
path = "v1/videos/{{job_id}}"
every_seconds = 5
give_up_after_seconds = 900
state = "$.status"
ready = ["succeeded"]
failed = ["failed", "canceled"]
error = "$.error.message"

[result]
url = "$.output.video_url"
"#;

#[test]
fn a_good_recipe_reads() {
    let r = parse_recipe("data/recipes/example.toml", EXAMPLE).unwrap();
    assert_eq!(r.id, "example");
    assert_eq!(r.base_host(), "api.example.com");
    assert!(r.may_reach("cdn.example.com"));
    assert!(r.may_reach("api.example.com"));
    assert!(!r.may_reach("evil.example.net"));
    assert_eq!(r.auth.key_name, "example_api_key");
    assert_eq!(r.poll.ready, vec!["succeeded"]);
    // Defaults that keep it safe: replies and files are limited in size and time.
    assert!(r.limits.reply_bytes > 0 && r.limits.file_bytes > r.limits.reply_bytes);
    assert!(r.limits.request_seconds > 0);
}

#[test]
fn a_json_path_reads_names_and_numbered_places_only() {
    let p = JsonPath::parse("$.output.items[1].url").unwrap();
    let v: serde_json::Value =
        serde_json::json!({"output": {"items": [{"url": "a"}, {"url": "b"}]}});
    assert_eq!(p.find(&v), Some(&serde_json::json!("b")));
    for bad in [
        "output.url",
        "$..url",
        "$.a[*]",
        "$.a[?(@.x)]",
        "$['a']",
        "$.a b",
        "$",
    ] {
        assert!(JsonPath::parse(bad).is_err(), "{bad} should be refused");
    }
}

fn refused(from: &str, to: &str, why: &str) {
    assert!(
        EXAMPLE.contains(from),
        "the test's own text is wrong: {from}"
    );
    let bad = EXAMPLE.replacen(from, to, 1);
    let err = parse_recipe("data/recipes/example.toml", &bad)
        .expect_err(&format!("{to} should be refused"))
        .to_string();
    assert!(err.contains("data/recipes/example.toml"), "{err}");
    assert!(err.contains(why), "wanted `{why}`: {err}");
}

#[test]
fn only_https_is_allowed() {
    refused(
        r#"base_url = "https://api.example.com/""#,
        r#"base_url = "http://api.example.com/""#,
        "https",
    );
}

#[test]
fn a_recipe_cannot_reach_this_computer_or_a_private_network() {
    for host in [
        "localhost",
        "127.0.0.1",
        "10.0.0.5",
        "192.168.1.2",
        "169.254.169.254",
        "[::1]",
        "0.0.0.0",
    ] {
        refused(
            r#"base_url = "https://api.example.com/""#,
            &format!(r#"base_url = "https://{host}/""#),
            "not a public host",
        );
    }
    refused(
        r#"result_hosts = ["cdn.example.com"]"#,
        r#"result_hosts = ["localhost"]"#,
        "not a public host",
    );
}

#[test]
fn a_key_is_never_put_in_an_address_or_a_body() {
    refused(
        r#"path = "v1/videos""#,
        r#"path = "v1/videos?key={{key}}""#,
        "{{key}}",
    );
    refused(
        "\"aspect_ratio\": \"{{aspect}}\"",
        "\"aspect_ratio\": \"{{key}}\"",
        "{{key}}",
    );
}

#[test]
fn a_placeholder_that_is_not_known_is_refused() {
    refused("{{aspect}}", "{{home_folder}}", "{{home_folder}}");
}

#[test]
fn the_job_id_goes_only_where_the_job_is_asked_about() {
    refused(
        r#"path = "v1/videos""#,
        r#"path = "v1/videos/{{job_id}}""#,
        "{{job_id}}",
    );
}

#[test]
fn a_bad_json_path_is_refused() {
    refused(r#"job_id = "$.id""#, r#"job_id = "$..id""#, "$..id");
}

#[test]
fn an_address_in_a_path_is_refused() {
    refused(
        r#"path = "v1/videos""#,
        r#"path = "https://evil.example.net/v1""#,
        "path",
    );
    refused(
        r#"path = "v1/videos""#,
        r#"path = "//evil.example.net/v1""#,
        "path",
    );
}

#[test]
fn a_wait_with_no_end_is_refused() {
    refused(
        "give_up_after_seconds = 900",
        "give_up_after_seconds = 0",
        "give_up_after_seconds",
    );
}
