//! `topslate models`: the model registry, and whether a file is one of its models.

use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use topslate_data::{ModelEntry, ModelRegistry};

use crate::args::ModelsAction;
use crate::output::{Failure, print_json};

/// The SHA-256 and the size of a file, read a piece at a time: a model can be several gigabytes.
fn digest(file: &Path) -> Result<(String, u64), Failure> {
    let mut opened = std::fs::File::open(file)
        .map_err(|e| Failure::Usage(format!("`{}` cannot be read: {e}", file.display())))?;
    let mut hash = Sha256::new();
    let mut bytes = 0u64;
    let mut piece = vec![0u8; 1 << 20];
    loop {
        let read = opened
            .read(&mut piece)
            .map_err(|e| Failure::Failed(format!("`{}` could not be read: {e}", file.display())))?;
        if read == 0 {
            break;
        }
        hash.update(&piece[..read]);
        bytes += read as u64;
    }
    let hex = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, bytes))
}

/// The registry entry a file is, if it is one, with the file's hash and size.
fn identify<'a>(
    registry: &'a ModelRegistry,
    file: &Path,
) -> Result<(Option<&'a ModelEntry>, String, u64), Failure> {
    let (sha256, bytes) = digest(file)?;
    Ok((registry.by_hash(&sha256), sha256, bytes))
}

fn entry_json(model: &ModelEntry) -> serde_json::Value {
    serde_json::json!({
        "name": model.name, "purpose": model.purpose, "languages": model.languages,
        "licence": model.licence, "licence_url": model.licence_url, "licence_read": model.licence_read,
        "commercial_use": true, "gated": model.gated, "bytes": model.bytes, "sha256": model.sha256,
        "get": model.get,
    })
}

fn describe(model: &ModelEntry) -> String {
    format!(
        "{} ({}; {}): licence {}, read on {} at {}; commercial use allowed; {}; {} bytes.\n  Get it: {}",
        model.name,
        model.purpose,
        if model.languages.is_empty() {
            "languages not stated".to_string()
        } else {
            model.languages.join(", ")
        },
        model.licence,
        model.licence_read,
        model.licence_url,
        if model.gated {
            "the publisher asks for an account or an agreement"
        } else {
            "not gated"
        },
        model.bytes,
        model.get
    )
}

pub fn run(json: bool, action: &ModelsAction) -> Result<(), Failure> {
    let registry = super::data()?.models;
    match action {
        ModelsAction::List => {
            if json {
                print_json(&serde_json::json!({
                    "models": registry.models.iter().map(entry_json).collect::<Vec<_>>()
                }));
            } else if registry.models.is_empty() {
                println!(
                    "No model is registered yet. A model is added to data/models.toml only after its licence was read on its own page."
                );
            } else {
                for model in &registry.models {
                    println!("{}", describe(model));
                }
            }
            Ok(())
        }
        ModelsAction::Check { file } => {
            let (found, sha256, bytes) = identify(&registry, file)?;
            match found {
                Some(model) => {
                    if json {
                        print_json(&serde_json::json!({
                            "registered": true, "sha256": sha256, "bytes": bytes, "model": entry_json(model)
                        }));
                    } else {
                        println!("`{}` is {}", file.display(), describe(model));
                    }
                    Ok(())
                }
                None => Err(Failure::Failed(format!(
                    "`{}` is not in the model registry (data/models.toml): {bytes} bytes, SHA-256 {sha256}. Its licence is not known here, so a sidecar that uses it is refused unless you pass --allow-unlisted-model.",
                    file.display()
                ))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_with_a_registered_hash_is_named_and_one_changed_byte_makes_it_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("voice.onnx");
        std::fs::write(&file, vec![7u8; 3_000_000]).unwrap();
        let (sha256, bytes) = digest(&file).unwrap();
        assert_eq!(bytes, 3_000_000);
        // The same as hashing it in one go.
        let whole: String = Sha256::digest(vec![7u8; 3_000_000])
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sha256, whole);
        let registry = topslate_data::parse_models(&format!(
            "[[model]]\nname = \"example-voice\"\npurpose = \"speech\"\nlicence = \"MIT\"\nlicence_url = \"https://example.org/LICENSE\"\nlicence_read = \"2026-11-14\"\ncommercial_use = true\ngated = false\nbytes = 3000000\nsha256 = \"{sha256}\"\nget = \"From example.org.\"\n"
        ))
        .unwrap();
        let (found, _, _) = identify(&registry, &file).unwrap();
        assert_eq!(found.unwrap().name, "example-voice");

        let mut changed = vec![7u8; 3_000_000];
        changed[2_999_999] = 8;
        std::fs::write(&file, changed).unwrap();
        let (found, other, _) = identify(&registry, &file).unwrap();
        assert!(found.is_none());
        assert_ne!(other, sha256);
        assert!(matches!(
            identify(&registry, &tmp.path().join("missing")),
            Err(Failure::Usage(_))
        ));
    }
}
