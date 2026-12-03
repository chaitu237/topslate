//! Recognising a file by its first bytes.
//!
//! Stored media has no file extension (it is named by its hash), and a name
//! proves nothing anyway: a provider can return an error page called
//! `image.png`. So the helper is always told what to expect, and what to
//! expect is decided here.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::MediaError;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Sniffed {
    Png,
    Jpeg,
    Webp,
    Wav,
    Mp3,
    Aac,
    /// MP4, MOV, M4A and relatives.
    Mov,
}

impl Sniffed {
    /// The reader the helper must use, by name.
    pub(crate) fn reader(self) -> &'static str {
        match self {
            Sniffed::Png => "png_pipe",
            Sniffed::Jpeg => "jpeg_pipe",
            Sniffed::Webp => "webp_pipe",
            Sniffed::Wav => "wav",
            Sniffed::Mp3 => "mp3",
            Sniffed::Aac => "aac",
            Sniffed::Mov => "mov",
        }
    }

    pub(crate) fn is_still(self) -> bool {
        matches!(self, Sniffed::Png | Sniffed::Jpeg | Sniffed::Webp)
    }
}

pub(crate) fn sniff(path: &Path) -> Result<Sniffed, MediaError> {
    let mut head = [0_u8; 16];
    let mut file = File::open(path)?;
    let mut filled = 0;
    while filled < head.len() {
        match file.read(&mut head[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    classify(&head[..filled]).ok_or_else(|| {
        MediaError::NotMedia(if filled == 0 {
            "the file is empty".to_string()
        } else {
            "it is not a picture, sound or video file this version reads".to_string()
        })
    })
}

fn classify(head: &[u8]) -> Option<Sniffed> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Sniffed::Png);
    }
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(Sniffed::Jpeg);
    }
    if head.len() >= 12 && head.starts_with(b"RIFF") {
        return match &head[8..12] {
            b"WEBP" => Some(Sniffed::Webp),
            b"WAVE" => Some(Sniffed::Wav),
            _ => None,
        };
    }
    if head.len() >= 8 && &head[4..8] == b"ftyp" {
        return Some(Sniffed::Mov);
    }
    if head.starts_with(b"ID3") {
        return Some(Sniffed::Mp3);
    }
    if head.len() >= 2 && head[0] == 0xFF {
        // Both start with twelve set bits; the next "layer" bits are zero for
        // AAC in an ADTS stream and non-zero for MPEG audio.
        if head[1] & 0xF6 == 0xF0 {
            return Some(Sniffed::Aac);
        }
        if head[1] & 0xE0 == 0xE0 && head[1] & 0x06 != 0 {
            return Some(Sniffed::Mp3);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_beginnings_are_recognised_and_others_are_not() {
        assert_eq!(
            classify(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"),
            Some(Sniffed::Png)
        );
        assert_eq!(classify(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Sniffed::Jpeg));
        assert_eq!(classify(b"RIFF\x10\0\0\0WEBPVP8 "), Some(Sniffed::Webp));
        assert_eq!(classify(b"RIFF\x10\0\0\0WAVEfmt "), Some(Sniffed::Wav));
        assert_eq!(classify(b"RIFF\x10\0\0\0AVI LIST"), None);
        assert_eq!(classify(b"\0\0\0\x20ftypisom"), Some(Sniffed::Mov));
        assert_eq!(classify(b"ID3\x04\0\0"), Some(Sniffed::Mp3));
        assert_eq!(classify(&[0xFF, 0xFB, 0x90, 0x00]), Some(Sniffed::Mp3));
        assert_eq!(classify(&[0xFF, 0xF1, 0x50, 0x80]), Some(Sniffed::Aac));
        assert_eq!(classify(b"<html><body>"), None);
        assert_eq!(classify(b"{\"error\":"), None);
        assert_eq!(classify(b""), None);
        assert_eq!(classify(b"RIFF"), None);
    }
}
