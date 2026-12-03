use std::collections::HashSet;

use topslate_data::ProviderFile;

use super::{Gemini, Inner};
use crate::ProviderError;

/// Most pages of models that are read.
const MAX_PAGES: usize = 20;

/// What the provider's list says about the models this program may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelReport {
    /// Every model the key can list, sorted.
    pub listed: Vec<String>,
    /// Configured models (picture, voice, word timings, music, text) the list does not contain.
    pub missing: Vec<String>,
    /// Alternative text models the list does not contain.
    pub alternatives_missing: Vec<String>,
}

/// A model the program needs that the provider no longer lists, and what the list offers instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingModel {
    /// What the model is for: pictures, voices, word timings, music or text.
    pub kind: &'static str,
    pub name: String,
    /// Models the provider does list that could take its place (names only; a different model
    /// has a different price, which has to be put in the data file before it is used).
    pub alternatives: Vec<String>,
}

impl ModelReport {
    /// Each configured model the list does not contain, with the alternatives the list offers.
    pub fn problems(&self, file: &ProviderFile) -> Vec<MissingModel> {
        // Every model the program uses, in the order a person thinks of them, with what it is for
        // and a word in the name of its kind.
        let wanted = [
            (
                "pictures",
                &file.image.model,
                Some(file.image.family.as_str()),
            ),
            (
                "voices",
                &file.speech.model,
                Some(file.speech.family.as_str()),
            ),
            (
                "word timings",
                &file.transcribe.model,
                Some(file.transcribe.family.as_str()),
            ),
            ("music", &file.music.model, Some(file.music.family.as_str())),
            ("text", &file.text.model, None),
        ];
        let mut found: Vec<MissingModel> = Vec::new();
        for (kind, name, family) in wanted {
            if !self.missing.contains(name) || found.iter().any(|f| &f.name == name) {
                continue;
            }
            let mut alternatives: Vec<String> = match family {
                // The same kind of model, from the list: names only, sorted.
                Some(word) => self
                    .listed
                    .iter()
                    .filter(|m| m.contains(word) && *m != name)
                    .cloned()
                    .collect(),
                // Text: the alternatives the data file has a price for that the list has.
                None => file
                    .text_alternatives
                    .iter()
                    .map(|m| m.model.clone())
                    .filter(|m| self.listed.contains(m))
                    .collect(),
            };
            if family.is_some() {
                alternatives.sort();
            }
            found.push(MissingModel {
                kind,
                name: name.clone(),
                alternatives,
            });
        }
        found
    }
}

impl Gemini {
    async fn listed_ids(&self) -> Result<HashSet<String>, ProviderError> {
        let inner: &Inner = &self.inner;
        let mut listed = HashSet::new();
        let mut token = String::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![("pageSize", "1000")];
            if !token.is_empty() {
                query.push(("pageToken", token.as_str()));
            }
            let page = inner.get("v1beta/models", &query).await?;
            for model in page["models"].as_array().into_iter().flatten() {
                let id = model["baseModelId"].as_str().or_else(|| {
                    model["name"]
                        .as_str()
                        .map(|n| n.strip_prefix("models/").unwrap_or(n))
                });
                if let Some(id) = id {
                    listed.insert(id.to_string());
                }
            }
            match page["nextPageToken"].as_str().filter(|t| !t.is_empty()) {
                Some(next) => token = next.to_string(),
                None => break,
            }
        }
        Ok(listed)
    }

    /// The provider's model list, and what it says about the models in the data file.
    pub async fn model_report(&self) -> Result<ModelReport, ProviderError> {
        let listed = self.listed_ids().await?;
        let file = &self.inner.file;
        let mut missing: Vec<String> = Vec::new();
        for wanted in [
            &file.image.model,
            &file.speech.model,
            &file.transcribe.model,
            &file.music.model,
            &file.text.model,
        ] {
            if !listed.contains(wanted) && !missing.contains(wanted) {
                missing.push(wanted.clone());
            }
        }
        let alternatives_missing = file
            .text_alternatives
            .iter()
            .filter(|m| !listed.contains(&m.model))
            .map(|m| m.model.clone())
            .collect();
        let mut listed: Vec<String> = listed.into_iter().collect();
        listed.sort();
        Ok(ModelReport {
            listed,
            missing,
            alternatives_missing,
        })
    }

    /// The configured models that the provider's own list does not contain.
    /// A model that is withdrawn stops working; this says so before a run.
    pub async fn missing_models(&self) -> Result<Vec<String>, ProviderError> {
        Ok(self.model_report().await?.missing)
    }
}
