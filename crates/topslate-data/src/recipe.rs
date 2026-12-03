//! Recipe files (`data/recipes/*.toml`, F5 of `docs/plan/PROVIDER-FRAMEWORK.md`): how to reach a
//! provider, written as data. A recipe holds no code: it names the provider's address, how the key is
//! sent, how a job is started and checked, and where the result is in the reply. The rules that keep
//! it safe are checked here, when it is read: https only, a closed list of public hosts, a key only in
//! its header, substitution only (no logic), and limits on size and time.

use serde::Deserialize;
use serde_json::Value;

use crate::catalog::Capability;
use crate::{DataError, invalid};

/// A place in a JSON reply, in a small fixed form: `$.a.b[0]`. Nothing else is understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonPath {
    text: String,
    steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Key(String),
    Index(usize),
}

impl JsonPath {
    pub fn parse(text: &str) -> Result<JsonPath, String> {
        let wrong = || format!("`{text}` is not a path of the form $.name.name[0]");
        let rest = text.strip_prefix('$').ok_or_else(wrong)?;
        let mut steps = Vec::new();
        let mut chars = rest.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '.' => {
                    let mut name = String::new();
                    while let Some(&n) = chars.peek() {
                        if n.is_ascii_alphanumeric() || n == '_' || n == '-' {
                            name.push(n);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if name.is_empty() {
                        return Err(wrong());
                    }
                    steps.push(Step::Key(name));
                }
                '[' => {
                    let mut number = String::new();
                    for n in chars.by_ref() {
                        if n == ']' {
                            break;
                        }
                        number.push(n);
                    }
                    let index = number.parse::<usize>().map_err(|_| wrong())?;
                    steps.push(Step::Index(index));
                }
                _ => return Err(wrong()),
            }
        }
        if steps.is_empty() {
            return Err(wrong());
        }
        Ok(JsonPath {
            text: text.to_string(),
            steps,
        })
    }

    /// The value at this place, if there is one.
    pub fn find<'v>(&self, value: &'v Value) -> Option<&'v Value> {
        let mut at = value;
        for step in &self.steps {
            at = match step {
                Step::Key(k) => at.get(k)?,
                Step::Index(i) => at.get(*i)?,
            };
        }
        Some(at)
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for JsonPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auth {
    /// The header the key goes in.
    pub header: String,
    /// Put before the key in the header (`Bearer`), when the provider wants one.
    pub scheme: Option<String>,
    /// The name the key is kept under in the Keychain.
    pub key_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub method: String,
    pub path: String,
    /// The body sent, with `{{name}}` filled in; JSON strings are escaped.
    pub body: Option<String>,
    pub job_id: JsonPath,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// Where the job is asked about; `{{job_id}}` is filled in, as one part of the address.
    pub path: String,
    pub every_seconds: u32,
    pub give_up_after_seconds: u32,
    pub state: JsonPath,
    pub ready: Vec<String>,
    pub failed: Vec<String>,
    pub error: Option<JsonPath>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The largest reply read, in bytes.
    pub reply_bytes: u64,
    /// The largest result file fetched, in bytes.
    pub file_bytes: u64,
    /// The longest one request may take.
    pub request_seconds: u32,
}

/// One provider, as a recipe describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    /// `https://host/`, ending in a slash; the host is the only one requests go to.
    pub base_url: String,
    /// Other hosts a result may be fetched from (a provider's file store).
    pub result_hosts: Vec<String>,
    pub auth: Auth,
    /// The model in the catalog this recipe makes, and what it makes.
    pub model: String,
    pub capability: Capability,
    pub start: Start,
    pub poll: Check,
    /// Where the result's address is in the ready reply.
    pub result_url: JsonPath,
    pub limits: Limits,
}

impl Recipe {
    pub fn base_host(&self) -> &str {
        host_of(&self.base_url).unwrap_or_default()
    }

    /// Whether a request may go to `host`: the recipe's own, or one it lists for results.
    pub fn may_reach(&self, host: &str) -> bool {
        host == self.base_host() || self.result_hosts.iter().any(|h| h == host)
    }
}

/// The host of an `https://host/...` address.
fn host_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find('/').unwrap_or(rest.len());
    Some(&rest[..end])
}

/// Whether `host` is a public name: not this computer, not a private network, not a number. A
/// recipe names hosts, and a host given as a number could be anything.
pub fn public_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let looks_numeric = h.starts_with('[')
        || h.contains(':')
        || h.split('.')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    let local = h == "localhost"
        || [".localhost", ".local", ".internal", ".lan", ".home"]
            .iter()
            .any(|end| h.ends_with(end));
    let well_formed = h.contains('.')
        && h.split('.').all(|p| {
            !p.is_empty()
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && !p.starts_with('-')
                && !p.ends_with('-')
        });
    !looks_numeric && !local && well_formed
}

/// The names a template may use where a job is started.
const START_NAMES: [&str; 3] = ["prompt", "aspect", "duration_seconds"];

/// Every `{{name}}` in `text`.
fn placeholders(text: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("{{") {
        let after = &rest[i + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("`{{{{` with no `}}}}` in `{text}`"))?;
        out.push(after[..end].trim().to_string());
        rest = &after[end + 2..];
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecipeRaw {
    provider: ProviderRaw,
    model: ModelRaw,
    start: StartRaw,
    poll: PollRaw,
    result: ResultRaw,
    limits: Option<LimitsRaw>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderRaw {
    id: String,
    name: String,
    base_url: String,
    #[serde(default)]
    result_hosts: Vec<String>,
    auth: AuthRaw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthRaw {
    header: String,
    scheme: Option<String>,
    key_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelRaw {
    id: String,
    capability: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRaw {
    method: String,
    path: String,
    body: Option<String>,
    job_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PollRaw {
    path: String,
    every_seconds: u32,
    give_up_after_seconds: u32,
    state: String,
    ready: Vec<String>,
    #[serde(default)]
    failed: Vec<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResultRaw {
    url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsRaw {
    reply_bytes: Option<u64>,
    file_bytes: Option<u64>,
    request_seconds: Option<u32>,
}

/// Reads one recipe and checks every rule; `file` is its name in the repository, used in errors.
pub fn parse_recipe(file: &'static str, text: &str) -> Result<Recipe, DataError> {
    let raw: RecipeRaw = toml::from_str(text).map_err(|e| invalid(file, e.to_string()))?;
    let bad = |why: String| invalid(file, why);
    let p = &raw.provider;
    if !p.base_url.starts_with("https://") {
        return Err(bad(format!(
            "base_url must be an https address, not `{}`",
            p.base_url
        )));
    }
    if !p.base_url.ends_with('/') {
        return Err(bad("base_url must end with a slash".into()));
    }
    let host = host_of(&p.base_url).unwrap_or_default();
    if !public_host(host) {
        return Err(bad(format!(
            "`{host}` is not a public host: a recipe cannot reach this computer or a private network"
        )));
    }
    for h in &p.result_hosts {
        if !public_host(h) {
            return Err(bad(format!(
                "result host `{h}` is not a public host: a recipe cannot reach this computer or a private network"
            )));
        }
    }
    if p.auth.header.trim().is_empty() || p.auth.key_name.trim().is_empty() {
        return Err(bad("auth needs a header and a key_name".into()));
    }
    let capability = Capability::from_word(&raw.model.capability)
        .ok_or_else(|| bad(format!("`{}` is not a capability", raw.model.capability)))?;
    let method = raw.start.method.to_ascii_uppercase();
    if method != "POST" && method != "GET" {
        return Err(bad(format!(
            "start.method must be POST or GET, not `{method}`"
        )));
    }
    // Paths are relative to base_url: never another address.
    for (which, path) in [
        ("start.path", &raw.start.path),
        ("poll.path", &raw.poll.path),
    ] {
        if path.contains("://") || path.starts_with('/') || path.contains('\\') {
            return Err(bad(format!(
                "{which} `{path}` must be a path under base_url, not an address"
            )));
        }
    }
    let check_names = |where_: &str, text: &str, allowed: &[&str]| -> Result<(), DataError> {
        for name in placeholders(text).map_err(&bad)? {
            if name == "key" {
                return Err(bad(format!(
                    "{where_} uses {{{{key}}}}: a key goes only in its header, never in an address or a body"
                )));
            }
            if name == "job_id" && !allowed.contains(&"job_id") {
                return Err(bad(format!(
                    "{where_} uses {{{{job_id}}}}, which is known only where the job is asked about"
                )));
            }
            if !allowed.contains(&name.as_str()) {
                return Err(bad(format!(
                    "{where_} uses {{{{{name}}}}}, which is not a name a recipe can use (it can use {})",
                    allowed.join(", ")
                )));
            }
        }
        Ok(())
    };
    check_names("start.path", &raw.start.path, &START_NAMES)?;
    if let Some(body) = &raw.start.body {
        check_names("start.body", body, &START_NAMES)?;
    }
    check_names("poll.path", &raw.poll.path, &["job_id"])?;
    if raw.poll.every_seconds == 0 {
        return Err(bad("poll.every_seconds must be above 0".into()));
    }
    if raw.poll.give_up_after_seconds == 0 {
        return Err(bad(
            "poll.give_up_after_seconds must be above 0: a wait must end".into(),
        ));
    }
    if raw.poll.ready.is_empty() {
        return Err(bad("poll.ready must name the state that means ready".into()));
    }
    let path = |field: &str, text: &str| {
        JsonPath::parse(text).map_err(|why| bad(format!("{field}: {why}")))
    };
    let limits = raw.limits.unwrap_or(LimitsRaw {
        reply_bytes: None,
        file_bytes: None,
        request_seconds: None,
    });
    let limits = Limits {
        reply_bytes: limits.reply_bytes.unwrap_or(1 << 20),
        file_bytes: limits.file_bytes.unwrap_or(2 << 30),
        request_seconds: limits.request_seconds.unwrap_or(60),
    };
    if limits.reply_bytes == 0 || limits.file_bytes == 0 || limits.request_seconds == 0 {
        return Err(bad("every limit must be above 0".into()));
    }
    Ok(Recipe {
        id: p.id.clone(),
        name: p.name.clone(),
        base_url: p.base_url.clone(),
        result_hosts: p.result_hosts.clone(),
        auth: Auth {
            header: p.auth.header.clone(),
            scheme: p.auth.scheme.clone(),
            key_name: p.auth.key_name.clone(),
        },
        model: raw.model.id.clone(),
        capability,
        start: Start {
            method,
            path: raw.start.path.clone(),
            body: raw.start.body.clone(),
            job_id: path("start.job_id", &raw.start.job_id)?,
        },
        poll: Check {
            path: raw.poll.path.clone(),
            every_seconds: raw.poll.every_seconds,
            give_up_after_seconds: raw.poll.give_up_after_seconds,
            state: path("poll.state", &raw.poll.state)?,
            ready: raw.poll.ready.clone(),
            failed: raw.poll.failed.clone(),
            error: raw
                .poll
                .error
                .as_deref()
                .map(|e| path("poll.error", e))
                .transpose()?,
        },
        result_url: path("result.url", &raw.result.url)?,
        limits,
    })
}
