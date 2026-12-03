//! The caption fonts are kept packed inside the program and unpacked when it starts. What is
//! unpacked must be exactly the font file in `assets/fonts`, byte for byte, so every caption is drawn
//! as before.

use std::path::Path;

#[test]
fn every_packed_font_unpacks_to_exactly_its_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let fonts = topslate_render::unpacked_fonts();
    assert_eq!(fonts.len(), 10, "Inter and the nine Indian scripts");
    for (name, bytes) in &fonts {
        let file = root.join(name).join(format!("{name}.ttf"));
        let on_disk = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        assert!(*bytes == on_disk, "{name} does not unpack to its file");
    }
}

#[test]
fn the_fonts_are_kept_smaller_than_their_files() {
    let packed = topslate_render::packed_font_bytes();
    let unpacked: usize = topslate_render::unpacked_fonts()
        .iter()
        .map(|(_, b)| b.len())
        .sum();
    // Deflate keeps them at about 55% of their size; more than 70% would mean they were not packed.
    assert!(
        packed * 10 < unpacked * 7,
        "packed {packed} of {unpacked} bytes"
    );
}
