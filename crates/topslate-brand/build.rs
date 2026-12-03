//! Turns `brand.toml` at the workspace root into Rust constants.

use std::{env, fs, path::PathBuf};

const KEYS: [(&str, &str); 5] = [
    ("display_name", "DISPLAY_NAME"),
    ("binary_name", "BINARY_NAME"),
    ("bundle_id", "BUNDLE_ID"),
    ("project_extension", "PROJECT_EXTENSION"),
    ("keychain_service", "KEYCHAIN_SERVICE"),
];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let brand_path = manifest_dir.join("../../brand.toml");
    println!("cargo:rerun-if-changed={}", brand_path.display());

    let raw = fs::read_to_string(&brand_path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", brand_path.display()));
    let table: toml::Table = raw
        .parse()
        .unwrap_or_else(|e| panic!("brand.toml is not valid TOML: {e}"));

    let mut out = String::new();
    for (key, constant) in KEYS {
        let value = table
            .get(key)
            .and_then(toml::Value::as_str)
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| panic!("brand.toml: missing or empty string key `{key}`"));
        out.push_str(&format!("pub const {constant}: &str = {value:?};\n"));
    }

    let dest = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("brand.rs");
    fs::write(&dest, out).unwrap_or_else(|e| panic!("cannot write {}: {e}", dest.display()));
}
