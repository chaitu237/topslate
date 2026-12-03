//! `cargo run --release -p topslate-app --example preview_bench`: draws ten seconds of the seed
//! project at the preview's size and prints what it measured as one line of JSON. It is the
//! measurement behind golden case E1; it draws nothing to a window and spends nothing.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use topslate_app::Preview;
use topslate_core::AssetHash;
use topslate_core::Flicks;
use topslate_core::testing::seed_project_with_media;
use topslate_media::Picture;
use topslate_render::{CpuCompositor, NoFootage, PictureSource, RenderError, RenderInputs};

struct Pictures(HashMap<AssetHash, Arc<Picture>>);

impl PictureSource for Pictures {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        self.0
            .get(asset)
            .cloned()
            .ok_or_else(|| RenderError::PictureUnavailable(asset.clone(), "missing".into()))
    }
}

fn main() {
    let project = seed_project_with_media();
    let mut pictures = HashMap::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        pictures.insert(
            scene.picture.clone().expect("the seed has pictures"),
            Arc::new(Picture {
                width: 1920,
                height: 1080,
                rgba: [60 + 40 * i as u8, 90, 160, 255].repeat(1920 * 1080),
            }),
        );
    }
    let data = topslate_data::load().expect("the bundled data loads");
    let compositor = CpuCompositor::new(&data).expect("the compositor starts");
    let cues = BTreeMap::new();
    let pictures = Pictures(pictures);
    let preview = Preview::new(
        &compositor,
        RenderInputs {
            project: &project,
            cues: &cues,
            pictures: &pictures,
            footage: &NoFootage,
        },
        false,
    );
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    let played = preview
        .play(
            Flicks::ZERO,
            Flicks::from_millis(10_000),
            threads,
            |_, _| {},
        )
        .expect("the seed project draws");
    let mut line = serde_json::to_value(&played).expect("numbers serialise");
    line["rate"] = serde_json::json!(played.rate());
    line["threads"] = serde_json::json!(threads);
    println!("{line}");
}
