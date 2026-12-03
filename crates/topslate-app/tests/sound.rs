//! The preview's sound (E1b): the program's own mix of the project, as a file a web view can play.

use std::collections::HashMap;
use std::path::PathBuf;

use topslate_app::sound::mix_wav;
use topslate_audio::AudioSource;
use topslate_core::testing::seed_project_with_media;
use topslate_core::{AssetHash, Flicks};
use topslate_export::FileAudio;
use topslate_media::Ffmpeg;

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// The peak of the samples in a 16-bit WAV from `from` to `to` seconds.
fn peak(wav: &[u8], from: f64, to: f64) -> i16 {
    let bytes_per_second = 48_000 * 4;
    let (a, b) = (
        (from * bytes_per_second as f64) as usize,
        (to * bytes_per_second as f64) as usize,
    );
    wav[44 + a..44 + b]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| i16::from_le_bytes(*s).saturating_abs())
        .max()
        .unwrap_or(0)
}

#[test]
fn the_mix_is_a_valid_stereo_wav_as_long_as_the_project() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let project = seed_project_with_media();
    let mut files: HashMap<AssetHash, PathBuf> = HashMap::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        let tone = tmp.path().join(format!("voice{i}.wav"));
        ff.test_tone(&tone, scene.duration, 300 + 100 * i as u32)
            .unwrap();
        files.insert(scene.voice.clone().unwrap(), tone);
    }
    let source = FileAudio::new(ff, move |h| files.get(h).cloned());
    let data = topslate_data::load().unwrap();
    let wav = mix_wav(&project, &data.audio, &source).unwrap();

    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(u32_at(&wav, 4) as usize, wav.len() - 8);
    assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2, "stereo");
    assert_eq!(u32_at(&wav, 24), 48_000);
    assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16, "16 bits");
    assert_eq!(&wav[36..40], b"data");
    let seconds = project.sequence.total_duration();
    let expected =
        (seconds.0 as i128 * 48_000 / topslate_core::FLICKS_PER_SECOND as i128) as usize * 4;
    let data_len = u32_at(&wav, 40) as usize;
    assert_eq!(data_len, wav.len() - 44);
    assert!(
        data_len.abs_diff(expected) <= 4 * 48_000 / 20,
        "{data_len} bytes, wanted about {expected}"
    );
    // The voice of the first scene is there, and well inside the range of a 16-bit sample.
    assert!(peak(&wav, 0.5, 2.0) > 1_000, "the first scene is silent");
}

struct Nothing;
impl AudioSource for Nothing {
    fn open(
        &self,
        asset: &AssetHash,
    ) -> Result<Box<dyn std::io::Read + Send>, topslate_audio::AudioError> {
        Err(topslate_audio::AudioError::Source(
            asset.clone(),
            "the file is missing".into(),
        ))
    }
}

#[test]
fn a_missing_voice_is_an_error_in_plain_words_not_silence_or_a_panic() {
    let project = seed_project_with_media();
    let data = topslate_data::load().unwrap();
    let error = mix_wav(&project, &data.audio, &Nothing)
        .unwrap_err()
        .to_string();
    assert!(error.contains("missing"), "{error}");
}

#[test]
fn a_project_with_no_sound_gives_silence_of_the_right_length() {
    let mut project = topslate_core::testing::seed_project();
    project.sequence.scenes.truncate(1);
    project.sequence.scenes[0].duration = Flicks::from_millis(2_000);
    let data = topslate_data::load().unwrap();
    let wav = mix_wav(&project, &data.audio, &Nothing).unwrap();
    assert_eq!(peak(&wav, 0.0, 1.9), 0);
    assert!((wav.len() - 44).abs_diff(2 * 48_000 * 4) <= 4 * 48_000 / 20);
}
