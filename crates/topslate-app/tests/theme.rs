//! The look is tokens in `data/ui/theme.css` (E10). This checks them, in both modes, against the
//! contrast rules of the plan: text at least 4.5 to 1 on every surface it sits on, controls and
//! focus at least 3 to 1.

use std::collections::BTreeMap;

const CSS: &str = include_str!("../../../data/ui/theme.css");

/// The `--name: #hex;` tokens of the first `:root { … }` after `start` in the stylesheet.
fn tokens(start: usize) -> BTreeMap<String, String> {
    let from = CSS[start..].find(":root {").expect("a :root block") + start;
    let to = CSS[from..].find('}').expect("the block closes") + from;
    CSS[from..to]
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("--")?;
            let (name, value) = line.split_once(':')?;
            let value = value.trim().trim_end_matches(';').trim();
            Some((name.trim().to_string(), value.to_string()))
        })
        .collect()
}

fn dark() -> BTreeMap<String, String> {
    tokens(0)
}

fn light() -> BTreeMap<String, String> {
    let at = CSS
        .find("@media (prefers-color-scheme: light)")
        .expect("a light-mode block");
    tokens(at)
}

fn channel(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(hex: &str) -> f64 {
    let hex = hex.trim_start_matches('#');
    assert_eq!(hex.len(), 6, "a six-digit colour, not {hex:?}");
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("a hex digit");
    0.2126 * channel(byte(0)) + 0.7152 * channel(byte(2)) + 0.0722 * channel(byte(4))
}

fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

const NEEDED: [&str; 13] = [
    "bg",
    "panel",
    "raised",
    "line",
    "text",
    "muted",
    "accent",
    "accent-text",
    "warm",
    "warm-text",
    "ok",
    "danger",
    "focus",
];

#[test]
fn both_modes_define_every_token_the_components_use() {
    for (mode, map) in [("dark", dark()), ("light", light())] {
        for name in NEEDED {
            assert!(map.contains_key(name), "the {mode} mode has no --{name}");
        }
    }
}

#[test]
fn text_is_at_least_4_5_to_1_on_every_surface_in_both_modes() {
    for (mode, t) in [("dark", dark()), ("light", light())] {
        for surface in ["bg", "panel", "raised"] {
            for text in ["text", "muted"] {
                let ratio = contrast(&t[text], &t[surface]);
                assert!(
                    ratio >= 4.5,
                    "{mode}: --{text} on --{surface} is {ratio:.2} to 1"
                );
            }
        }
        for (on, fill) in [("accent-text", "accent"), ("warm-text", "warm")] {
            let ratio = contrast(&t[on], &t[fill]);
            assert!(
                ratio >= 4.5,
                "{mode}: --{on} on --{fill} is {ratio:.2} to 1"
            );
        }
        // The status colours are used as text on the surfaces too.
        for status in ["ok", "danger", "warm"] {
            for surface in ["bg", "panel", "raised"] {
                let ratio = contrast(&t[status], &t[surface]);
                assert!(
                    ratio >= 4.5,
                    "{mode}: --{status} on --{surface} is {ratio:.2} to 1"
                );
            }
        }
    }
}

#[test]
fn controls_and_the_focus_ring_are_at_least_3_to_1_against_what_they_sit_on() {
    for (mode, t) in [("dark", dark()), ("light", light())] {
        for surface in ["bg", "panel", "raised"] {
            for control in ["accent", "focus"] {
                let ratio = contrast(&t[control], &t[surface]);
                assert!(
                    ratio >= 3.0,
                    "{mode}: --{control} on --{surface} is {ratio:.2} to 1"
                );
            }
        }
    }
}

#[test]
fn the_surfaces_step_in_three_greys_and_the_two_modes_really_differ() {
    let (d, l) = (dark(), light());
    // Dark: the page is the darkest, then the panel, then the raised card.
    assert!(luminance(&d["bg"]) < luminance(&d["panel"]));
    assert!(luminance(&d["panel"]) < luminance(&d["raised"]));
    // Light is a real light theme, not the same colours again.
    assert!(luminance(&l["bg"]) > 0.5 && luminance(&d["bg"]) < 0.05);
    // A reading-size and motion rule the plan promised.
    assert!(CSS.contains("prefers-reduced-motion"));
    assert!(CSS.contains(":focus-visible"));
}
