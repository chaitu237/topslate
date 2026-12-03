//! `doctor`.

use crate::output::{Failure, print_json};
use topslate_render::CpuCompositor;

use super::key;

pub async fn run(json: bool) -> Result<(), Failure> {
    let data = topslate_data::load();
    let helper = topslate_media::Ffmpeg::locate().map(|f| f.dir().display().to_string());
    let fonts = data.as_ref().map_err(|e| e.to_string()).and_then(|d| {
        CpuCompositor::new(d)
            .map(|_| "bundled fonts load".to_string())
            .map_err(|e| e.to_string())
    });
    // The key's value is never read into anything that is printed: only
    // whether it exists.
    let key = key::exists().map_err(|f| f.message());

    // With a key, ask the provider (a free call) whether it still lists the models this program uses.
    let models: Result<Option<String>, String> = match (&key, topslate_data::load()) {
        (Ok(true), Ok(data)) => match super::key::load() {
            Ok(Some(secret)) => {
                match topslate_providers::gemini::Gemini::new(data.gemini.clone(), secret, None) {
                    Ok(gemini) => match super::models::ensure_models_with(&gemini, &data.gemini)
                        .await
                    {
                        Ok(()) => Ok(Some(
                            "every model this program uses is in the provider's list".to_string(),
                        )),
                        Err(failure) => Err(failure.message()),
                    },
                    Err(e) => Err(e.to_string()),
                }
            }
            _ => Ok(None),
        },
        _ => Ok(None),
    };
    // Each sidecar is started, asked whether it works, and stopped again. One that is not installed
    // is reported, and is not a problem with the tool: nothing needs a sidecar unless it is chosen.
    let sidecars: Vec<(String, &'static str, Result<String, String>)> = match topslate_data::load()
    {
        Ok(data) => {
            let found = super::sidecars::all(&data);
            tokio::task::spawn_blocking(move || {
                found
                    .into_iter()
                    .map(|(entry, config)| {
                        let kind = match entry.kind {
                            topslate_data::SidecarKind::Speech => topslate_sidecar::Kind::Speech,
                            topslate_data::SidecarKind::Transcribe => {
                                topslate_sidecar::Kind::Transcribe
                            }
                        };
                        let result = config.and_then(|config| {
                            topslate_providers::sidecar::check(&config, kind)
                                .map_err(|e| e.to_string())
                        });
                        (entry.name, entry.kind.name(), result)
                    })
                    .collect()
            })
            .await
            .unwrap_or_default()
        }
        Err(_) => Vec::new(),
    };
    let helper = helper.map_err(|e| e.to_string());
    let data = data
        .map(|_| "all built-in data files are valid".to_string())
        .map_err(|e| e.to_string());
    let checks = [
        ("media helper", &helper),
        ("fonts", &fonts),
        ("data files", &data),
    ];
    let all_ok = checks.iter().all(|(_, r)| r.is_ok()) && models.is_ok();

    if json {
        let part = |r: &Result<String, String>| match r {
            Ok(detail) => serde_json::json!({ "ok": true, "detail": detail }),
            Err(reason) => serde_json::json!({ "ok": false, "detail": reason }),
        };
        print_json(&serde_json::json!({
            "media_helper": part(&helper),
            "fonts": part(&fonts),
            "data_files": part(&data),
            "key": match &key { Ok(true) => "present", Ok(false) => "not_set", Err(_) => "unavailable" },
            "sidecars": sidecars.iter().map(|(name, kind, result)| match result {
                Ok(detail) => serde_json::json!({ "name": name, "kind": kind, "ok": true, "detail": detail }),
                Err(reason) => serde_json::json!({ "name": name, "kind": kind, "ok": false, "detail": reason }),
            }).collect::<Vec<_>>(),
            "models": match &models {
                Ok(Some(detail)) => serde_json::json!({ "checked": true, "ok": true, "detail": detail }),
                Ok(None) => serde_json::json!({ "checked": false, "detail": "no key is stored, so the provider was not asked" }),
                Err(reason) => serde_json::json!({ "checked": true, "ok": false, "detail": reason }),
            },
        }));
    } else {
        for (name, result) in checks {
            match result {
                Ok(detail) => println!("{name}: ok ({detail})"),
                Err(reason) => println!("{name}: PROBLEM — {reason}"),
            }
        }
        match &key {
            Ok(true) => println!("key: present"),
            Ok(false) => println!("key: not set"),
            Err(reason) => println!("key: unavailable — {reason}"),
        }
        match &models {
            Ok(Some(detail)) => println!("models: ok ({detail})"),
            Ok(None) => {
                println!("models: not checked (no key is stored, so the provider was not asked)")
            }
            Err(reason) => println!("models: PROBLEM — {reason}"),
        }
        for (name, kind, result) in &sidecars {
            match result {
                Ok(detail) => println!("sidecar {name} ({kind}): ok ({detail})"),
                Err(reason) => println!("sidecar {name} ({kind}): not usable — {reason}"),
            }
        }
    }
    if all_ok {
        Ok(())
    } else {
        Err(Failure::Failed(
            "Something the tool needs is not in place.".to_string(),
        ))
    }
}
