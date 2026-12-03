//! The registry (F2 of `docs/plan/PROVIDER-FRAMEWORK.md`): every model the program can use, by what
//! it can do, with its price rule. It is made from the data only: the providers the program already
//! has keep their own files (`data/providers/*.toml`), read into entries here, and a provider added
//! later is a catalog file (`data/catalog/*.toml`). A price is never written twice.

use std::collections::BTreeMap;

use topslate_core::Micros;
use topslate_data::catalog::{Capability, Control, ControlKind, Job, ModelEntry, PriceRule};
use topslate_data::{Data, TextModel};

use crate::pricing::ASSUMED_SEARCHES;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registry {
    pub entries: Vec<ModelEntry>,
}

/// One provider's details, given to each of its models.
struct Maker<'a> {
    provider: &'a str,
    provider_name: &'a str,
    read_on: &'a str,
    source: &'a str,
}

impl Maker<'_> {
    fn model(
        &self,
        id: &str,
        name: &str,
        capability: Capability,
        inputs: &[&str],
        controls: Vec<Control>,
        price: PriceRule,
    ) -> ModelEntry {
        ModelEntry {
            provider: self.provider.to_string(),
            provider_name: self.provider_name.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            capabilities: vec![capability],
            inputs: inputs.iter().map(|s| s.to_string()).collect(),
            job: Job::Instant,
            read_on: self.read_on.to_string(),
            source: self.source.to_string(),
            controls,
            price,
        }
    }

    fn text(&self, model: &TextModel) -> ModelEntry {
        self.model(
            &model.model,
            &model.model,
            Capability::Text,
            &["prompt"],
            Vec::new(),
            PriceRule::PerMillionTokens {
                input: model.price_in_per_million,
                output: model.price_out_per_million,
                per_request: Micros::ZERO,
            },
        )
    }
}

impl Registry {
    /// Every model in the data built into the program.
    pub fn built_in(data: &Data) -> Registry {
        let mut entries = data.catalog.clone();
        let g = &data.gemini;
        let gemini = Maker {
            provider: &g.name,
            provider_name: "Gemini",
            read_on: &g.read_on,
            source: "data/providers/gemini.toml",
        };
        // A picture is priced by its size; the sizes the model offers are the choices.
        let mut amounts = BTreeMap::new();
        for size in &g.image.sizes {
            let amount = match size.as_str() {
                "1k" => g.image.price_1k,
                "2k" => g.image.price_2k,
                "4k" => g.image.price_4k,
                _ => continue,
            };
            amounts.insert(size.clone(), amount);
        }
        let values: Vec<String> = amounts.keys().cloned().collect();
        let default = values
            .iter()
            .find(|v| v.as_str() == "2k")
            .or(values.first())
            .cloned();
        entries.push(gemini.model(
            &g.image.model,
            &g.image.model,
            Capability::Image,
            &["prompt"],
            vec![Control {
                key: "size".into(),
                kind: ControlKind::Choice { values, default },
                optional: false,
            }],
            PriceRule::PerChoice {
                control: "size".into(),
                amounts,
            },
        ));
        entries.push(gemini.model(
            &g.speech.model,
            &g.speech.model,
            Capability::Speech,
            &["text"],
            Vec::new(),
            // Billed per started 10 seconds of audio.
            PriceRule::PerStartedBlock {
                seconds: 10,
                amount: g.speech.price_per_10s,
            },
        ));
        entries.push(gemini.model(
            &g.transcribe.model,
            &g.transcribe.model,
            Capability::Transcribe,
            &["audio"],
            Vec::new(),
            // Billed per started minute.
            PriceRule::PerStartedBlock {
                seconds: 60,
                amount: g.transcribe.price_per_minute,
            },
        ));
        entries.push(gemini.model(
            &g.music.model,
            &g.music.model,
            Capability::Music,
            &["prompt"],
            Vec::new(),
            PriceRule::PerRequest {
                amount: g.music.price_per_track,
            },
        ));
        for model in std::iter::once(&g.text).chain(g.text_alternatives.iter()) {
            entries.push(gemini.text(model));
        }
        // Research is the text model with web search, which is billed per search on top.
        entries.push(gemini.model(
            &format!("{}+search", g.text.model),
            &format!("{} with web search", g.text.model),
            Capability::Research,
            &["prompt"],
            Vec::new(),
            PriceRule::PerMillionTokens {
                input: g.text.price_in_per_million,
                output: g.text.price_out_per_million,
                per_request: Micros(g.grounding_per_request.0 * ASSUMED_SEARCHES),
            },
        ));
        let anthropic = Maker {
            provider: "anthropic",
            provider_name: "Anthropic",
            read_on: &data.anthropic.read_on,
            source: "data/providers/anthropic.toml",
        };
        entries.extend(data.anthropic.models.iter().map(|m| anthropic.text(m)));
        for profile in &data.compatible.profiles {
            let (provider, provider_name) = (
                format!("openai-compatible:{}", profile.name),
                format!("OpenAI-compatible ({})", profile.name),
            );
            let maker = Maker {
                provider: &provider,
                provider_name: &provider_name,
                read_on: &profile.read_on,
                source: "data/providers/openai-compatible.toml",
            };
            entries.extend(profile.models.iter().map(|m| maker.text(m)));
        }
        Registry { entries }
    }

    /// The model `id` of `provider`.
    pub fn get(&self, provider: &str, id: &str) -> Option<&ModelEntry> {
        self.entries
            .iter()
            .find(|e| e.provider == provider && e.id == id)
    }

    /// Every model that can do `capability`, in the registry's order (placeholders first).
    pub fn by_capability(&self, capability: Capability) -> Vec<&ModelEntry> {
        self.entries.iter().filter(|e| e.can(capability)).collect()
    }

    /// Each provider once, in the registry's order.
    pub fn providers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.entries {
            if !out.contains(&e.provider) {
                out.push(e.provider.clone());
            }
        }
        out
    }
}
