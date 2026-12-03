//! Fixtures for tests in this crate and in crates that depend on it.

use crate::ids::{AssetHash, SceneId};
use crate::model::{Aspect, Project, Scene, Sequence};
use crate::time::{Flicks, Fps};

/// The four-scene battery documentary carried over from the prototype's
/// `video.spec.md`: 6.0, 6.5, 6.0 and 6.0 seconds, 24.5 seconds in all.
pub fn seed_project() -> Project {
    let scene = |id: &str,
                 title: &str,
                 ms: i64,
                 camera_rig: &str,
                 style: &str,
                 narration: &str,
                 callout: &str| Scene {
        id: SceneId::new(id),
        title: title.to_string(),
        narration: narration.to_string(),
        duration: Flicks::from_millis(ms),
        target_duration: Flicks::from_millis(ms),
        camera_rig: camera_rig.to_string(),
        style: style.to_string(),
        callout: Some(callout.to_string()),
        picture: None,
        voice: None,
        j_cut_lead: Flicks::ZERO,
        footage: None,
    };

    Project {
        id: "proj_solid_state_2026".to_string(),
        title: "Why Solid-State Batteries Break the 450 Wh/kg Barrier".to_string(),
        fps: Fps::F24,
        aspect: Aspect::Landscape,
        sequence: Sequence {
            scenes: vec![
                scene(
                    "scene_01",
                    "01. Sub-Zero Dry-Room Separator Architecture",
                    6_000,
                    "low_angle_24mm",
                    "documentary_evidence",
                    "Inside a sub-zero dry-room lab, engineers stack ceramic solid-state separators thinner than a human hair to unlock 450 watt-hours per kilogram.",
                    "Gravimetric Density: 450 Wh/kg",
                ),
                scene(
                    "scene_02",
                    "02. Lithium Dendrite Suppression Under Fast Charge",
                    6_500,
                    "closeup_85mm",
                    "blueprint_technical",
                    "Conventional liquid electrolytes grow metallic lithium dendrites under rapid charging, whereas dense sulfide lattices physically block filament penetration.",
                    "10–80% Charge Window: 9.2 min",
                ),
                scene(
                    "scene_03",
                    "03. Isostatic Chassis Stack Pressure",
                    6_000,
                    "ots_50mm",
                    "data_motion",
                    "Maintaining uniform megapascal contact pressure across breathing lithium-metal anodes is the decisive mechanical hurdle inside next-generation EV packs.",
                    "Stack Clamping Load: 3.5 MPa",
                ),
                scene(
                    "scene_04",
                    "04. Grid & Aviation Mass-Scale Horizon",
                    6_000,
                    "push_in_35mm",
                    "editorial_kinetic",
                    "Once roll-to-roll dry-electrode sintering hits gigafactory yield, solid-state cells reshape regional aviation and renewable storage economics.",
                    "Cycle Retention: 80% @ 1,500 Cycles",
                ),
            ],
            markers: vec![],
            tracks: vec![],
        },
    }
}

/// A made-up asset name: the digit `n` repeated. No such file exists.
pub fn fake_hash(n: u8) -> AssetHash {
    let digit = char::from(b'0' + n % 10);
    AssetHash::parse(&digit.to_string().repeat(64)).expect("64 digits are a valid hash")
}

/// The seed project with every scene given a picture and a voice, so that
/// nothing blocks rendering. The hashes are made up.
pub fn seed_project_with_media() -> Project {
    let mut project = seed_project();
    for (i, scene) in project.sequence.scenes.iter_mut().enumerate() {
        scene.picture = Some(fake_hash(1 + i as u8));
        scene.voice = Some(fake_hash(5 + i as u8));
    }
    project
}
