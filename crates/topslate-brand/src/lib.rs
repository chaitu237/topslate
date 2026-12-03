//! Product name and identifiers, generated at build time from `brand.toml`
//! at the workspace root. No other crate may spell these values out.

include!(   concat!(env!("OUT_DIR"),"/brand.rs")   );

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_values_come_from_brand_toml() {
        assert_eq!(DISPLAY_NAME, "TopSlate");
        assert_eq!(BINARY_NAME, "topslate");
        assert_eq!(BUNDLE_ID, "io.github.chaitu237.topslate");
        assert_eq!(PROJECT_EXTENSION, "topslate");
        assert_eq!(KEYCHAIN_SERVICE, "io.github.chaitu237.topslate");
    }
}
