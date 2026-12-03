//! The model-entry files (`data/catalog/*.toml`, `docs/plan/PROVIDER-FRAMEWORK.md`): for each model,
//! what it can do, what it takes beside the prompt, the controls it accepts, how its job runs, and
//! its price rule, with the date and the page the price was read from. Read and checked when the
//! program starts; a bad file is refused with its line and the reason. The rules are a closed set
//! (here, in code); the numbers are data.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use topslate_core::Micros;

use crate::{DataError, invalid};

/// A kind of job with a fixed input and output. A file never invents one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Text,
    Research,
    Image,
    ImageEdit,
    Video,
    Lipsync,
    Speech,
    Music,
    Transcribe,
    Upscale,
    BackgroundRemoval,
}

impl Capability {
    pub const ALL: [Capability; 11] = [
        Capability::Text,
        Capability::Research,
        Capability::Image,
        Capability::ImageEdit,
        Capability::Video,
        Capability::Lipsync,
        Capability::Speech,
        Capability::Music,
        Capability::Transcribe,
        Capability::Upscale,
        Capability::BackgroundRemoval,
    ];

    /// The word a file uses.
    pub fn word(self) -> &'static str {
        match self {
            Capability::Text => "text",
            Capability::Research => "research",
            Capability::Image => "image",
            Capability::ImageEdit => "image_edit",
            Capability::Video => "video",
            Capability::Lipsync => "lipsync",
            Capability::Speech => "speech",
            Capability::Music => "music",
            Capability::Transcribe => "transcribe",
            Capability::Upscale => "upscale",
            Capability::BackgroundRemoval => "background_removal",
        }
    }

    pub fn from_word(word: &str) -> Option<Capability> {
        Capability::ALL.into_iter().find(|c| c.word() == word)
    }
}

/// What a model can take beside the prompt.
pub const INPUTS: [&str; 7] = [
    "prompt",
    "text",
    "first_frame",
    "last_frame",
    "reference_images",
    "video",
    "audio",
];

/// How a model's job runs: the answer comes back at once, or a job is started and waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Instant,
    Async,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Choice {
        values: Vec<String>,
        default: Option<String>,
    },
    Integer {
        min: i64,
        max: i64,
        default: Option<i64>,
    },
    Text,
}

/// One control a model declares; the Generate screen draws it, the price rule may read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub key: String,
    pub kind: ControlKind,
    pub optional: bool,
}

/// How a model is priced. Every fraction rounds up, so an estimate is never low.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PriceRule {
    /// The same for every call (a music track).
    PerRequest { amount: Micros },
    /// By the value chosen for one control (a picture's size).
    PerChoice {
        control: String,
        amounts: BTreeMap<String, Micros>,
    },
    /// Per started block of `seconds` of audio or video (speech per 10 s, transcription per minute).
    PerStartedBlock { seconds: u32, amount: Micros },
    /// Per second of what is made, to the millisecond (video).
    PerSecond { amount: Micros },
    /// Per million tokens in and out, and `per_request` more for each call.
    PerMillionTokens {
        input: Micros,
        output: Micros,
        per_request: Micros,
    },
    /// Listed, but with no price read: it cannot be estimated, so it cannot be used.
    NotPriced,
}

/// What a price is worked out from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Control key to the value chosen.
    pub choices: BTreeMap<String, String>,
    /// How long the audio or video is, in milliseconds.
    pub seconds_ms: Option<i64>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PriceError {
    #[error("this model is not priced, so it cannot be used")]
    NotPriced,
    #[error("the price needs {0}, which was not given")]
    Missing(String),
    #[error("there is no price for {control} = {value}")]
    NoSuchChoice { control: String, value: String },
}

fn ceil_div(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

impl PriceRule {
    /// What `usage` costs under this rule.
    pub fn cost(&self, usage: &Usage) -> Result<Micros, PriceError> {
        let millis = || {
            usage
                .seconds_ms
                .map(|ms| ms.max(0))
                .ok_or_else(|| PriceError::Missing("a length".into()))
        };
        Ok(match self {
            PriceRule::NotPriced => return Err(PriceError::NotPriced),
            PriceRule::PerRequest { amount } => *amount,
            PriceRule::PerChoice { control, amounts } => {
                let value = usage
                    .choices
                    .get(control)
                    .ok_or_else(|| PriceError::Missing(control.clone()))?;
                *amounts.get(value).ok_or_else(|| PriceError::NoSuchChoice {
                    control: control.clone(),
                    value: value.clone(),
                })?
            }
            PriceRule::PerStartedBlock { seconds, amount } => {
                let block = i64::from((*seconds).max(1)) * 1_000;
                Micros(ceil_div(millis()?, block) * amount.0)
            }
            PriceRule::PerSecond { amount } => Micros(ceil_div(millis()? * amount.0, 1_000)),
            PriceRule::PerMillionTokens {
                input,
                output,
                per_request,
            } => {
                let tin = usage
                    .tokens_in
                    .ok_or_else(|| PriceError::Missing("the tokens in".into()))?;
                let tout = usage
                    .tokens_out
                    .ok_or_else(|| PriceError::Missing("the tokens out".into()))?;
                let per = |tokens: u64, price: Micros| ceil_div(tokens as i64 * price.0, 1_000_000);
                Micros(per(tin, *input) + per(tout, *output) + per_request.0)
            }
        })
    }
}

/// One model, as the registry lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    /// The provider's id (`gemini`, `stand-in`).
    pub provider: String,
    pub provider_name: String,
    /// What the app calls it; unique across every file.
    pub id: String,
    pub name: String,
    pub capabilities: Vec<Capability>,
    pub inputs: Vec<String>,
    pub job: Job,
    /// When the price was read (`YYYY-MM-DD`).
    pub read_on: String,
    /// The page the price was read from (`built-in` for the free placeholders).
    pub source: String,
    pub controls: Vec<Control>,
    pub price: PriceRule,
}

impl ModelEntry {
    /// The price of `usage`, with each control not given taken at its default.
    pub fn estimate(&self, usage: &Usage) -> Result<Micros, PriceError> {
        let mut filled = usage.clone();
        for control in &self.controls {
            if let ControlKind::Choice {
                default: Some(d), ..
            } = &control.kind
            {
                filled
                    .choices
                    .entry(control.key.clone())
                    .or_insert_with(|| d.clone());
            }
        }
        self.price.cost(&filled)
    }

    pub fn can(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }
}

// ---- the file as written

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRaw {
    provider: ProviderRaw,
    #[serde(default)]
    model: Vec<ModelRaw>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderRaw {
    id: String,
    name: String,
    read_on: String,
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelRaw {
    id: String,
    name: String,
    capabilities: Vec<String>,
    #[serde(default)]
    inputs: Vec<String>,
    job: String,
    read_on: Option<String>,
    source: Option<String>,
    #[serde(default)]
    control: Vec<ControlRaw>,
    price: Option<PriceRaw>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlRaw {
    key: String,
    kind: String,
    #[serde(default)]
    values: Vec<String>,
    default: Option<toml::Value>,
    min: Option<i64>,
    max: Option<i64>,
    #[serde(default)]
    optional: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PriceRaw {
    rule: String,
    amount: Option<String>,
    control: Option<String>,
    amounts: Option<BTreeMap<String, String>>,
    seconds: Option<u32>,
    input: Option<String>,
    output: Option<String>,
    per_request: Option<String>,
}

/// Where things are in the text, so an error can name its line.
struct Places<'a> {
    text: &'a str,
}

impl<'a> Places<'a> {
    fn line_of(&self, offset: usize) -> usize {
        self.text[..offset.min(self.text.len())]
            .matches('\n')
            .count()
            + 1
    }

    /// Byte offsets where each `[[model]]` begins, and the end of the text.
    fn models(&self) -> Vec<usize> {
        let mut at = Vec::new();
        let mut from = 0;
        while let Some(i) = self.text[from..].find("[[model]]") {
            at.push(from + i);
            from += i + "[[model]]".len();
        }
        at
    }

    /// The span of model `n`.
    fn model(&self, n: usize) -> (usize, usize) {
        let starts = self.models();
        let start = starts.get(n).copied().unwrap_or(0);
        let end = starts.get(n + 1).copied().unwrap_or(self.text.len());
        (start, end)
    }

    /// The span of the provider section (before the first model).
    fn provider(&self) -> (usize, usize) {
        (0, self.models().first().copied().unwrap_or(self.text.len()))
    }

    /// The `n`th occurrence of `header` inside `span`, as a narrower span up to the next header.
    fn within(&self, span: (usize, usize), header: &str, n: usize) -> (usize, usize) {
        let part = &self.text[span.0..span.1];
        let mut from = 0;
        let mut found = None;
        for _ in 0..=n {
            match part[from..].find(header) {
                Some(i) => {
                    found = Some(from + i);
                    from += i + header.len();
                }
                None => return span,
            }
        }
        let start = span.0 + found.unwrap_or(0);
        let rest = &self.text[start + header.len()..span.1];
        let end = rest
            .find("\n[")
            .map_or(span.1, |i| start + header.len() + i + 1);
        (start, end)
    }

    /// The line within `span` that sets `key`, or the span's first line.
    fn key(&self, span: (usize, usize), key: &str) -> usize {
        let part = &self.text[span.0..span.1];
        let mut offset = 0;
        for line in part.split_inclusive('\n') {
            let t = line.trim_start();
            if t.starts_with(&format!("{key} ")) || t.starts_with(&format!("{key}=")) {
                return self.line_of(span.0 + offset);
            }
            offset += line.len();
        }
        self.line_of(span.0)
    }
}

fn dollars(text: &str) -> Option<Micros> {
    Micros::from_dollars(text.trim())
}

fn date_ok(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let month: u32 = text[5..7].parse().unwrap_or(0);
    let day: u32 = text[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// Reads one catalog file. `file` is its name in the repository, used in every error.
pub fn parse_catalog(file: &'static str, text: &str) -> Result<Vec<ModelEntry>, DataError> {
    let raw: FileRaw = toml::from_str(text).map_err(|e| invalid(file, e.to_string()))?;
    let places = Places { text };
    let at = |line: usize, why: String| invalid(file, format!("line {line}: {why}"));
    let p = &raw.provider;
    let provider_span = places.provider();
    if p.id.trim().is_empty() {
        return Err(at(
            places.key(provider_span, "id"),
            "the provider has no id".into(),
        ));
    }
    let source_ok = |source: &str| {
        source.starts_with("https://") || (p.id == "stand-in" && source == "built-in")
    };
    if !date_ok(&p.read_on) {
        return Err(at(
            places.key(provider_span, "read_on"),
            format!(
                "read_on must be the date the prices were read, as YYYY-MM-DD, not `{}`",
                p.read_on
            ),
        ));
    }
    if !source_ok(&p.source) {
        return Err(at(
            places.key(provider_span, "source"),
            format!(
                "source must be the https page the prices were read from, not `{}`",
                p.source
            ),
        ));
    }

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (n, m) in raw.model.iter().enumerate() {
        let span = places.model(n);
        let line = |key: &str| places.key(span, key);
        if !seen.insert(m.id.clone()) {
            return Err(at(
                line("id"),
                format!("the model id `{}` is in the file twice", m.id),
            ));
        }
        let mut capabilities = Vec::new();
        for word in &m.capabilities {
            let c = Capability::from_word(word).ok_or_else(|| {
                at(
                    line("capabilities"),
                    format!(
                        "`{word}` is not a capability; the capabilities are {}",
                        Capability::ALL.map(Capability::word).join(", ")
                    ),
                )
            })?;
            capabilities.push(c);
        }
        if capabilities.is_empty() {
            return Err(at(
                line("capabilities"),
                format!("`{}` can do nothing", m.id),
            ));
        }
        for input in &m.inputs {
            if !INPUTS.contains(&input.as_str()) {
                return Err(at(
                    line("inputs"),
                    format!(
                        "`{input}` is not an input; the inputs are {}",
                        INPUTS.join(", ")
                    ),
                ));
            }
        }
        let job = match m.job.as_str() {
            "instant" => Job::Instant,
            "async" => Job::Async,
            other => {
                return Err(at(
                    line("job"),
                    format!("job must be instant or async, not `{other}`"),
                ));
            }
        };
        let read_on = m.read_on.clone().unwrap_or_else(|| p.read_on.clone());
        if !date_ok(&read_on) {
            return Err(at(
                line("read_on"),
                format!("read_on must be YYYY-MM-DD, not `{read_on}`"),
            ));
        }
        let source = m.source.clone().unwrap_or_else(|| p.source.clone());
        if !source_ok(&source) {
            return Err(at(
                line("source"),
                format!("source must be an https page, not `{source}`"),
            ));
        }

        let mut controls = Vec::new();
        let mut keys = BTreeSet::new();
        for (j, c) in m.control.iter().enumerate() {
            let cspan = places.within(span, "[[model.control]]", j);
            let cline = |key: &str| places.key(cspan, key);
            if !keys.insert(c.key.clone()) {
                return Err(at(
                    cline("key"),
                    format!("the control `{}` is declared twice", c.key),
                ));
            }
            let kind = match c.kind.as_str() {
                "choice" => {
                    if c.values.is_empty() {
                        return Err(at(
                            cline("values"),
                            format!("the choice `{}` has no values", c.key),
                        ));
                    }
                    let default = match &c.default {
                        None => None,
                        Some(toml::Value::String(d)) => Some(d.clone()),
                        Some(other) => Some(other.to_string()),
                    };
                    if let Some(d) = &default
                        && !c.values.contains(d)
                    {
                        return Err(at(
                            cline("default"),
                            format!("the default `{d}` is not one of the values of `{}`", c.key),
                        ));
                    }
                    ControlKind::Choice {
                        values: c.values.clone(),
                        default,
                    }
                }
                "integer" => {
                    let (min, max) = (c.min.unwrap_or(i64::MIN), c.max.unwrap_or(i64::MAX));
                    if min > max {
                        return Err(at(cline("min"), format!("`{}` has min above max", c.key)));
                    }
                    let default = match &c.default {
                        None => None,
                        Some(toml::Value::Integer(d)) if (min..=max).contains(d) => Some(*d),
                        Some(other) => {
                            return Err(at(
                                cline("default"),
                                format!(
                                    "the default {other} of `{}` is not a whole number between its min and max",
                                    c.key
                                ),
                            ));
                        }
                    };
                    ControlKind::Integer { min, max, default }
                }
                "text" => ControlKind::Text,
                other => {
                    return Err(at(
                        cline("kind"),
                        format!("a control is a choice, an integer or text, not `{other}`"),
                    ));
                }
            };
            controls.push(Control {
                key: c.key.clone(),
                kind,
                optional: c.optional,
            });
        }

        let price = match &m.price {
            None => PriceRule::NotPriced,
            Some(pr) => {
                let pspan = places.within(span, "[model.price]", 0);
                let pline = |key: &str| places.key(pspan, key);
                let money = |key: &str, value: &Option<String>| -> Result<Micros, DataError> {
                    let v = value.as_ref().ok_or_else(|| {
                        at(
                            pline("rule"),
                            format!("the rule `{}` needs `{key}`", pr.rule),
                        )
                    })?;
                    dollars(v).ok_or_else(|| {
                        at(
                            pline(key),
                            format!("`{v}` is not a decimal number of dollars"),
                        )
                    })
                };
                match pr.rule.as_str() {
                    "per_request" => PriceRule::PerRequest {
                        amount: money("amount", &pr.amount)?,
                    },
                    "per_second" => PriceRule::PerSecond {
                        amount: money("amount", &pr.amount)?,
                    },
                    "per_started_block" => PriceRule::PerStartedBlock {
                        seconds: pr.seconds.filter(|s| *s > 0).ok_or_else(|| {
                            at(
                                pline("rule"),
                                "per_started_block needs `seconds` above 0".into(),
                            )
                        })?,
                        amount: money("amount", &pr.amount)?,
                    },
                    "per_million_tokens" => PriceRule::PerMillionTokens {
                        input: money("input", &pr.input)?,
                        output: money("output", &pr.output)?,
                        per_request: match &pr.per_request {
                            None => Micros::ZERO,
                            some => money("per_request", some)?,
                        },
                    },
                    "per_choice" => {
                        let control = pr.control.clone().ok_or_else(|| {
                            at(
                                pline("rule"),
                                "per_choice needs the `control` it is priced by".into(),
                            )
                        })?;
                        let Some(ControlKind::Choice { values, .. }) =
                            controls.iter().find(|c| c.key == control).map(|c| &c.kind)
                        else {
                            return Err(at(
                                pline("control"),
                                format!("`{control}` is not a choice this model declares"),
                            ));
                        };
                        let given = pr.amounts.clone().unwrap_or_default();
                        let mut amounts = BTreeMap::new();
                        for (value, text) in &given {
                            if !values.contains(value) {
                                return Err(at(
                                    pline("amounts"),
                                    format!(
                                        "there is a price for `{value}`, which is not a value of `{control}`"
                                    ),
                                ));
                            }
                            let amount = dollars(text).ok_or_else(|| {
                                at(
                                    pline("amounts"),
                                    format!("`{text}` is not a decimal number of dollars"),
                                )
                            })?;
                            amounts.insert(value.clone(), amount);
                        }
                        if let Some(missing) = values.iter().find(|v| !amounts.contains_key(*v)) {
                            return Err(at(
                                pline("amounts"),
                                format!("`{control}` can be `{missing}`, which has no price"),
                            ));
                        }
                        PriceRule::PerChoice { control, amounts }
                    }
                    other => {
                        return Err(at(
                            pline("rule"),
                            format!(
                                "`{other}` is not a price rule; the rules are per_request, per_choice, per_started_block, per_second and per_million_tokens"
                            ),
                        ));
                    }
                }
            }
        };

        out.push(ModelEntry {
            provider: p.id.clone(),
            provider_name: p.name.clone(),
            id: m.id.clone(),
            name: m.name.clone(),
            capabilities,
            inputs: m.inputs.clone(),
            job,
            read_on,
            source,
            controls,
            price,
        });
    }
    Ok(out)
}

/// The catalog files built into the program, read and checked; a model id used twice across
/// files is refused.
pub fn load_catalog() -> Result<Vec<ModelEntry>, DataError> {
    const FILES: [(&str, &str); 1] = [(
        "data/catalog/stand-in.toml",
        include_str!("../../../data/catalog/stand-in.toml"),
    )];
    let mut all: Vec<ModelEntry> = Vec::new();
    for (file, text) in FILES {
        for entry in parse_catalog(file, text)? {
            if all.iter().any(|e| e.id == entry.id) {
                return Err(invalid(
                    file,
                    format!(
                        "the model id `{}` is also in another catalog file",
                        entry.id
                    ),
                ));
            }
            all.push(entry);
        }
    }
    Ok(all)
}
