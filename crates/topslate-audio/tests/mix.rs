//! The mix, ducking and loudness, with generated tones; no helper process.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::io::{Cursor, Read};

use topslate_audio::{
    AudioError, AudioSource, Loudness, Meter, MixPlan, Mixer, Placed, RATE, gain_db_for, plan,
};
use topslate_core::testing::{fake_hash, seed_project_with_media};
use topslate_core::{AssetHash, Clip, ClipId, Flicks, SampleRate, Track, TrackId, TrackKind};
use topslate_data::AudioLevels;

/// Sources made in memory: a stereo sine tone, or silence, of a given length.
#[derive(Default)]
struct Tones(HashMap<AssetHash, (f32, f32, Flicks)>);

impl Tones {
    fn tone(mut self, asset: AssetHash, hz: f32, amplitude: f32, length: Flicks) -> Tones {
        self.0.insert(asset, (hz, amplitude, length));
        self
    }
}

impl AudioSource for Tones {
    fn open(&self, asset: &AssetHash) -> Result<Box<dyn Read + Send>, AudioError> {
        let (hz, amplitude, length) = *self
            .0
            .get(asset)
            .ok_or_else(|| AudioError::Source(asset.clone(), "unknown".into()))?;
        let frames = length.to_samples(SampleRate::Hz48000) as usize;
        let mut bytes = Vec::with_capacity(frames * 8);
        for i in 0..frames {
            let v = amplitude * (TAU * hz * i as f32 / RATE as f32).sin();
            bytes.extend_from_slice(&v.to_le_bytes());
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        Ok(Box::new(Cursor::new(bytes)))
    }
}

fn levels() -> AudioLevels {
    topslate_data::load().unwrap().audio
}

fn mix_all(plan: &MixPlan, levels: &AudioLevels, source: &dyn AudioSource) -> Vec<f32> {
    let mut mixer = Mixer::new(plan, levels, source).unwrap();
    let mut all = Vec::new();
    let mut block = vec![0.0_f32; 2 * 1024];
    loop {
        let frames = mixer.read(&mut block).unwrap();
        if frames == 0 {
            break;
        }
        all.extend_from_slice(&block[..frames * 2]);
    }
    all
}

fn ms(n: i64) -> Flicks {
    Flicks::from_millis(n)
}

fn sample(t_ms: i64) -> usize {
    ms(t_ms).to_samples(SampleRate::Hz48000) as usize
}

/// Root-mean-square level, in decibels, of the left channel between two times.
fn rms_db(mix: &[f32], from_ms: i64, to_ms: i64) -> f64 {
    let left: Vec<f64> = mix[sample(from_ms) * 2..sample(to_ms) * 2]
        .iter()
        .step_by(2)
        .map(|v| f64::from(*v))
        .collect();
    let mean = left.iter().map(|v| v * v).sum::<f64>() / left.len() as f64;
    10.0 * mean.log10()
}

fn placed(asset: AssetHash, start_ms: i64, length_ms: i64) -> Placed {
    Placed {
        asset,
        start: ms(start_ms),
        length: ms(length_ms),
        source_in: Flicks::ZERO,
        gain_millibel: 0,
        fade_in: Flicks::ZERO,
        fade_out: Flicks::ZERO,
    }
}

#[test]
fn the_plan_places_voices_at_their_scenes_and_audio_clips_as_music() {
    let mut project = seed_project_with_media();
    project.sequence.scenes[1].j_cut_lead = ms(400);
    project.sequence.tracks.push(Track {
        id: TrackId::new("music"),
        kind: TrackKind::Audio,
        clips: vec![Clip {
            id: ClipId::new("m1"),
            asset: fake_hash(9),
            start: ms(1_000),
            duration: ms(20_000),
            source_in: ms(500),
            gain_millibel: -300,
            fade_in: ms(2_000),
            fade_out: ms(2_000),
        }],
    });
    let mix = plan(&project);
    assert_eq!(mix.total, project.sequence.total_duration());
    assert_eq!(mix.voices.len(), 4);
    assert_eq!(mix.voices[0].start, Flicks::ZERO);
    // The second scene starts at 6 s; its voice leads by 0.4 s.
    assert_eq!(mix.voices[1].start, ms(5_600));
    assert_eq!(mix.voices[1].length, ms(6_500 + 400));
    assert_eq!(mix.music.len(), 1);
    assert_eq!(mix.music[0].gain_millibel, -300);
    assert_eq!(mix.music[0].source_in, ms(500));

    let mut silent = project.clone();
    silent.sequence.scenes[2].voice = None;
    assert_eq!(plan(&silent).voices.len(), 3);
}

#[test]
fn the_mix_is_exactly_as_long_as_the_project() {
    let project = seed_project_with_media();
    let mix = plan(&project);
    let mut tones = Tones::default();
    for v in &mix.voices {
        tones = tones.tone(v.asset.clone(), 300.0, 0.2, ms(3_000));
    }
    let out = mix_all(&mix, &levels(), &tones);
    let expected = project
        .sequence
        .total_duration()
        .to_samples(SampleRate::Hz48000) as usize;
    assert_eq!(out.len(), expected * 2);
}

#[test]
fn a_voice_plays_at_its_start_and_a_source_shorter_than_its_clip_ends_in_silence() {
    let voice = fake_hash(1);
    let mix = MixPlan {
        voices: vec![placed(voice.clone(), 1_000, 3_000)],
        music: vec![],
        total: ms(5_000),
    };
    let tones = Tones::default().tone(voice, 440.0, 0.25, ms(1_000));
    let out = mix_all(&mix, &levels(), &tones);
    assert!(rms_db(&out, 0, 990) < -120.0, "silent before the voice");
    let during = rms_db(&out, 1_050, 1_950);
    assert!(
        (during - (20.0 * 0.25_f64.log10() - 3.01)).abs() < 0.2,
        "{during}"
    );
    assert!(
        rms_db(&out, 2_010, 5_000) < -120.0,
        "silent after the source runs out"
    );
}

#[test]
fn music_drops_under_a_voice_and_recovers_after() {
    let (voice, music) = (fake_hash(1), fake_hash(2));
    let mix = MixPlan {
        voices: vec![placed(voice.clone(), 4_000, 3_000)],
        music: vec![placed(music.clone(), 0, 12_000)],
        total: ms(12_000),
    };
    // The voice is silent, so only the music is measured.
    let tones =
        Tones::default()
            .tone(voice, 440.0, 0.0, ms(3_000))
            .tone(music, 220.0, 0.5, ms(12_000));
    let out = mix_all(&mix, &levels(), &tones);
    let before = rms_db(&out, 1_000, 3_000);
    let under = rms_db(&out, 4_500, 6_500);
    let after = rms_db(&out, 8_000, 11_000);
    // Music level itself is 6 dB down, then 12 more under the voice.
    assert!(
        (before - (20.0 * 0.5_f64.log10() - 3.01 - 6.0)).abs() < 0.3,
        "{before}"
    );
    assert!((before - under - 12.0).abs() < 1.0, "{before} {under}");
    assert!((after - before).abs() < 0.3, "{before} {after}");
    // Half-way through the attack the drop is part done.
    let mid = rms_db(&out, 3_915, 3_935);
    assert!(
        mid < before - 2.0 && mid > under + 2.0,
        "{before} {mid} {under}"
    );
}

#[test]
fn gain_and_fades_are_applied() {
    let asset = fake_hash(3);
    let mut clip = placed(asset.clone(), 0, 4_000);
    clip.gain_millibel = -600;
    clip.fade_in = ms(1_000);
    clip.fade_out = ms(1_000);
    let mix = MixPlan {
        voices: vec![clip],
        music: vec![],
        total: ms(4_000),
    };
    let tones = Tones::default().tone(asset, 200.0, 0.5, ms(4_000));
    let out = mix_all(&mix, &levels(), &tones);
    let middle = rms_db(&out, 1_500, 2_500);
    assert!(
        (middle - (20.0 * 0.5_f64.log10() - 3.01 - 6.0)).abs() < 0.15,
        "{middle}"
    );
    assert_eq!(out[0], 0.0);
    let last = out[out.len() - 2].abs();
    assert!(last <= 1e-3, "{last}");
    assert!(rms_db(&out, 0, 300) < middle - 6.0);
}

#[test]
fn a_missing_source_is_an_error_naming_it() {
    let mix = MixPlan {
        voices: vec![placed(fake_hash(7), 0, 1_000)],
        music: vec![],
        total: ms(1_000),
    };
    let none = Tones::default();
    let mut mixer = Mixer::new(&mix, &levels(), &none).unwrap();
    let mut block = vec![0.0; 2048];
    match mixer.read(&mut block) {
        Err(AudioError::Source(asset, _)) => assert_eq!(asset, fake_hash(7)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn loudness_of_a_known_tone_is_measured() {
    // EBU Tech 3341 case 1, at -20 instead of -23: a 1 kHz stereo sine.
    let amplitude = 10.0_f32.powf(-20.0 / 20.0);
    let mut meter = Meter::new();
    let mut block = Vec::with_capacity(4_800 * 2);
    for chunk in 0..100 {
        block.clear();
        for i in 0..4_800 {
            let n = chunk * 4_800 + i;
            let v = amplitude * (TAU * 1_000.0 * n as f32 / RATE as f32).sin();
            block.extend_from_slice(&[v, v]);
        }
        meter.add(&block);
    }
    let Loudness {
        integrated_lufs,
        true_peak_dbtp,
        ..
    } = meter.finish();
    assert!((integrated_lufs + 20.0).abs() < 0.3, "{integrated_lufs}");
    assert!((true_peak_dbtp + 20.0).abs() < 0.2, "{true_peak_dbtp}");
}

#[test]
fn the_gain_reaches_the_target_unless_the_peak_ceiling_stops_it() {
    let measured = |lufs: f64, peak: f64| Loudness {
        integrated_lufs: lufs,
        true_peak_dbtp: peak,
        range_lu: 3.0,
    };
    assert!((gain_db_for(&measured(-20.0, -6.0), -14, -1.0) - 5.0).abs() < 1e-9);
    assert!((gain_db_for(&measured(-20.0, -12.0), -14, -1.0) - 6.0).abs() < 1e-9);
    // Too loud: turned down, whatever the peak.
    assert!((gain_db_for(&measured(-10.0, -0.5), -14, -1.0) + 4.0).abs() < 1e-9);
}

#[test]
fn silence_gets_no_gain() {
    let meter = Meter::new();
    let silent = meter.finish();
    assert!(!silent.integrated_lufs.is_finite());
    assert_eq!(gain_db_for(&silent, -14, -1.0), 0.0);
}
