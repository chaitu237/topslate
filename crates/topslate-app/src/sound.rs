//! The preview's sound: the program's own mix of the project, as a WAV file a web view can play.
//!
//! It is the mix the export makes (voices, music, ducking), not a second one, so what a person
//! hears while previewing is what the file will carry. It is not levelled to the export's loudness
//! target: that is done on the finished file.

use topslate_audio::{AudioError, AudioSource, Mixer, RATE, plan};
use topslate_core::Project;
use topslate_data::AudioLevels;

/// A 16-bit stereo WAV of the whole project at 48,000 samples a second.
pub fn mix_wav(
    project: &Project,
    levels: &AudioLevels,
    source: &dyn AudioSource,
) -> Result<Vec<u8>, AudioError> {
    let mix_plan = plan(project);
    let mut mixer = Mixer::new(&mix_plan, levels, source)?;
    let mut samples: Vec<u8> = Vec::new();
    let mut block = vec![0.0_f32; 2 * 4_800];
    loop {
        let frames = mixer.read(&mut block)?;
        if frames == 0 {
            break;
        }
        for value in &block[..frames * 2] {
            let sample = (value.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
            samples.extend_from_slice(&sample.to_le_bytes());
        }
    }
    let data_len = samples.len() as u32;
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2_u16.to_le_bytes()); // stereo
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes()); // bytes a second
    wav.extend_from_slice(&4_u16.to_le_bytes()); // bytes a sample frame
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&samples);
    Ok(wav)
}
