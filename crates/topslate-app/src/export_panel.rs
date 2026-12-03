//! The Export panel (E18): opened from the Studio, it writes the open project in the sizes chosen
//! through the door (the program's own `render`), shows every check in words, and hands the cut to
//! another editor. Nothing is made again and nothing is spent here.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::prelude::*;
use topslate_api::{Api, ExportChoice, Exported};

use crate::{away, progress_words, said, text};

/// The first file name in `folder` starting with `stem` and ending in `ending` that is not taken, so
/// a hand-off never replaces an earlier one.
fn free_name(folder: &Path, stem: &str, ending: &str) -> PathBuf {
    let first = folder.join(format!("{stem}.{ending}"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| folder.join(format!("{stem}-{n}.{ending}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

#[component]
pub fn ExportPanel(dir: PathBuf, open: Signal<bool>) -> Element {
    let api = use_context::<Arc<Api>>();
    // The sizes come from the data files and the project's shape: quick, read once.
    let choices: Vec<ExportChoice> = use_hook({
        let (api, dir) = (api.clone(), dir.clone());
        move || api.export_choices(&dir).unwrap_or_default()
    });
    let mut picked = use_signal({
        let first = choices.iter().find(|c| c.own_shape).map(|c| c.name.clone());
        move || first.into_iter().collect::<Vec<String>>()
    });
    let mut copy = use_signal(|| false);
    let mut edl = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(String::new);
    let mut results = use_signal(Vec::<Exported>::new);
    let mut handed = use_signal(String::new);
    use_effect(move || {
        let _ = document::eval(
            "var f = document.querySelector('.export-panel input, .export-panel button'); if (f) { f.focus(); }",
        );
    });

    let write = {
        let (api, dir) = (api.clone(), dir.clone());
        move |e: FormEvent| {
            e.prevent_default();
            let sizes = picked.read().clone();
            let (api, dir, copying) = (api.clone(), dir.clone(), *copy.read());
            busy.set(true);
            results.set(Vec::new());
            note.set(text("export", "writing"));
            spawn(async move {
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                let work = away(move || {
                    api.export(&dir, &sizes, copying, |p| {
                        let _ = tx.send(p);
                    })
                });
                tokio::pin!(work);
                let answer = loop {
                    tokio::select! {
                        Some(p) = rx.recv() => note.set(progress_words(p)),
                        done = &mut work => break done,
                    }
                };
                busy.set(false);
                match answer {
                    Some(Ok(written)) => {
                        let all = written.iter().all(|w| w.passed);
                        note.set(text("export", if all { "passed" } else { "failed" }));
                        results.set(written);
                    }
                    Some(Err(e)) => note.set(said(&e)),
                    None => note.set(text("first_run", "checks_failed")),
                }
            });
        }
    };
    let hand_off = {
        let (api, dir) = (api.clone(), dir.clone());
        move |_| {
            let (api, dir, with_edl) = (api.clone(), dir.clone(), *edl.read());
            busy.set(true);
            spawn(async move {
                let folder = dir.join("handoff");
                let otio = free_name(&folder, "cut", "otio");
                let edl_file = with_edl.then(|| free_name(&folder, "cut", "edl"));
                let answer = away(move || {
                    std::fs::create_dir_all(&folder)
                        .map_err(|e| topslate_api::ApiError::Store(e.to_string()))
                        .and_then(|()| api.hand_off(&dir, Some(&otio), edl_file.as_deref()))
                })
                .await;
                busy.set(false);
                match answer {
                    Some(Ok(files)) => {
                        let list = files
                            .iter()
                            .map(|f| f.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        handed.set(text("export", "handed").replace("{files}", &list));
                        if let Some(first) = files.first() {
                            let _ = std::process::Command::new("open")
                                .arg("-R")
                                .arg(first)
                                .spawn();
                        }
                    }
                    Some(Err(e)) => handed.set(said(&e)),
                    None => handed.set(text("first_run", "checks_failed")),
                }
            });
        }
    };

    let working = *busy.read();
    let chosen = picked.read().clone();
    let shown = results.read().clone();
    let (own, other): (Vec<ExportChoice>, Vec<ExportChoice>) =
        choices.iter().cloned().partition(|c| c.own_shape);

    rsx! {
        div { class: "scrim",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    open.set(false);
                }
            },
            div {
                class: "export-panel",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "export-h",
                h2 { id: "export-h", {text("export", "heading")} }
                p { class: "muted", {text("export", "intro")} }
                form { onsubmit: write,
                    for (group, list) in [(text("export", "own_shape"), own), (text("export", "other_shape"), other)] {
                        fieldset { key: "{group}",
                            legend { class: "visually-hidden", "{group}" }
                            h3 { "{group}" }
                            for c in list {
                                {
                                    let name = c.name.clone();
                                    let on = chosen.contains(&c.name);
                                    let label = text("export", "size_label")
                                        .replace("{name}", &c.name)
                                        .replace("{width}", &c.width.to_string())
                                        .replace("{height}", &c.height.to_string());
                                    let limit = c.max_bytes.map(|b| {
                                        text("export", "limit").replace("{mb}", &(b / 1_000_000).to_string())
                                    });
                                    rsx! {
                                        label { key: "{c.name}", class: "option",
                                            input {
                                                r#type: "checkbox",
                                                // Its name is the size alone; the small print is read after it.
                                                "aria-label": "{label}",
                                                checked: on,
                                                onchange: move |e: FormEvent| {
                                                    let mut list = picked.write();
                                                    list.retain(|n| n != &name);
                                                    if e.checked() {
                                                        list.push(name.clone());
                                                    }
                                                },
                                            }
                                            span {
                                                "{label}"
                                                if let Some(l) = limit { small { "{l}" } }
                                                if let Some(s) = c.source.clone() { small { "{s}" } }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    label { class: "option",
                        input {
                            r#type: "checkbox",
                            "aria-label": text("export", "copy"),
                            checked: *copy.read(),
                            onchange: move |e: FormEvent| copy.set(e.checked()),
                        }
                        span {
                            {text("export", "copy")}
                            small { {text("export", "copy_note")} }
                        }
                    }
                    div { class: "actions",
                        button { r#type: "submit", class: "btn", disabled: working || chosen.is_empty(),
                            {text("export", "write")}
                        }
                        button { r#type: "button", id: "close-export", class: "btn secondary", onclick: move |_| open.set(false),
                            {text("export", "close")}
                        }
                    }
                }
                if !note.read().is_empty() {
                    p { role: "status", class: if working { "muted" } else { "note" }, "{note}" }
                }
                for w in shown {
                    div { key: "{w.size}", class: "result",
                        strong { "{w.size}" }
                        ul {
                            for (n, c) in w.checks.iter().enumerate() {
                                li { key: "{n}", class: if c.passed { "ok" } else { "bad" },
                                    {if c.passed { text("export", "check_ok") } else { text("export", "check_bad") }}
                                    "  {c.name}: {c.detail}"
                                }
                            }
                        }
                        if !w.not_copied.is_empty() {
                            p { class: "muted", {text("export", "not_copied")} }
                            ul {
                                for (n, r) in w.not_copied.iter().enumerate() {
                                    li { key: "{n}", "{r}" }
                                }
                            }
                        }
                        {
                            let video = w.video.clone();
                            rsx! {
                                button { r#type: "button", class: "btn secondary",
                                    onclick: move |_| {
                                        let _ = std::process::Command::new("open").arg("-R").arg(&video).spawn();
                                    },
                                    {text("export", "show")}
                                }
                            }
                        }
                    }
                }
                h3 { {text("export", "hand_off")} }
                p { class: "muted", {text("export", "hand_off_note")} }
                label { class: "option",
                    input {
                        r#type: "checkbox",
                        checked: *edl.read(),
                        onchange: move |e: FormEvent| edl.set(e.checked()),
                    }
                    span { {text("export", "edl")} }
                }
                div { class: "actions",
                    button { r#type: "button", class: "btn secondary", disabled: working, onclick: hand_off,
                        {text("export", "hand_off")}
                    }
                }
                if !handed.read().is_empty() {
                    p { role: "status", class: "note", "{handed}" }
                }
            }
        }
    }
}
