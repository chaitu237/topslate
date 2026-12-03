//! Packs the caption fonts (`assets/fonts`) with deflate, so the program carries them at a little
//! over half their size; `text.rs` unpacks them when the fonts are first needed. The font files in
//! the repository stay as they are and remain the source of truth.

use std::path::{Path, PathBuf};

/// In the order captions fall back through them. `text.rs` lists the same names.
const FONTS: [&str; 10] = [
    "Inter",
    "NotoSansDevanagari",
    "NotoSansBengali",
    "NotoSansTamil",
    "NotoSansTelugu",
    "NotoSansGujarati",
    "NotoSansKannada",
    "NotoSansMalayalam",
    "NotoSansGurmukhi",
    "NotoSansOriya",
];

fn main() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    for name in FONTS {
        let file = fonts.join(name).join(format!("{name}.ttf"));
        println!("cargo:rerun-if-changed={}", file.display());
        let bytes = std::fs::read(&file)
            .unwrap_or_else(|e| panic!("the font {} cannot be read: {e}", file.display()));
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 10);
        std::fs::write(out.join(format!("{name}.ttf.z")), packed)
            .unwrap_or_else(|e| panic!("the packed font {name} cannot be written: {e}"));
    }
}
