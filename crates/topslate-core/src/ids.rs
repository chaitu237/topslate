//! Identifier types. Each is a plain string underneath, kept distinct so a
//! scene id cannot be passed where a marker id is expected.

use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

string_id!(
    /// Identifies a scene.
    SceneId
);
string_id!(
    /// Identifies a marker.
    MarkerId
);
string_id!(
    /// Identifies a free track.
    TrackId
);
string_id!(
    /// Identifies a clip on a free track.
    ClipId
);

/// The SHA-256 of a media file's bytes: 64 lowercase hexadecimal characters.
///
/// Media is stored under this name, so the type refuses anything that could
/// be read as a path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct AssetHash(String);

impl AssetHash {
    pub fn parse(value: &str) -> Option<AssetHash> {
        let ok = value.len() == 64
            && value
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        ok.then(|| AssetHash(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for AssetHash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for AssetHash {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<AssetHash, D::Error> {
        let raw = String::deserialize(deserializer)?;
        AssetHash::parse(&raw).ok_or_else(|| {
            serde::de::Error::custom("asset hash must be 64 lowercase hex characters")
        })
    }
}
