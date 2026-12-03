//! Captions and callouts stay inside each vertical preset's safe area (the screen areas a
//! platform's own buttons and titles do not cover).

mod common;

use std::collections::BTreeMap;

use common::*;
use topslate_core::{Aspect, Flicks};
use topslate_render::{FrameSize, Target};

#[test]
fn a_caption_and_a_callout_at_their_default_place_lie_inside_every_vertical_presets_safe_area() {
    let data = topslate_data::load().unwrap();
    let zone = &data.captions.vertical;
    let names: Vec<&str> = data
        .presets
        .iter()
        .filter(|p| p.aspect == Aspect::Vertical)
        .map(|p| p.name.as_str())
        .collect();
    // The two the plan asks for are among them.
    assert!(
        names.contains(&"moj-vertical") && names.contains(&"sharechat-vertical"),
        "{names:?}"
    );

    let (mut project, pictures) = project_with(flat(1080, 1920, [60, 60, 60]));
    project.sequence.scenes[0].callout = Some("450 Wh/kg".to_string());
    let mut words = BTreeMap::new();
    words.insert(
        project.sequence.scenes[0].id.clone(),
        cues(
            &["Every", "lithium", "battery", "moves", "its", "ions"],
            300,
        ),
    );
    let at = Flicks::from_millis(400);
    for preset in data.presets.iter().filter(|p| p.aspect == Aspect::Vertical) {
        let target = Target {
            size: FrameSize::new(preset.width, preset.height),
            aspect: Aspect::Vertical,
            guides: false,
        };
        let plain = {
            let mut bare = project.clone();
            bare.sequence.scenes[0].callout = None;
            render(&bare, &pictures, at, &target)
        };
        let drawn = render_with(&project, &pictures, &words, at, &target);
        let (w, h) = (preset.width as usize, preset.height as usize);
        let (left, right) = (w as f32 * zone.side, w as f32 * (1.0 - zone.side));
        let (top, bottom) = (h as f32 * zone.top, h as f32 * (1.0 - zone.bottom));
        let mut changed = 0;
        for (i, (a, b)) in plain.rgba.chunks(4).zip(drawn.rgba.chunks(4)).enumerate() {
            if a != b {
                changed += 1;
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                assert!(
                    x >= left - 1.0 && x <= right + 1.0 && y >= top - 1.0 && y <= bottom + 1.0,
                    "{}: something drawn at ({x}, {y}), outside the safe area",
                    preset.name
                );
            }
        }
        assert!(
            changed > 1_000,
            "{}: no caption or callout was drawn",
            preset.name
        );
    }
}
