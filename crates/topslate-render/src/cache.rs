//! Decoded pictures, kept within a memory budget.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use topslate_core::AssetHash;
use topslate_media::Picture;

use crate::{PictureSource, RenderError};

type Loader = Box<dyn Fn(&AssetHash) -> Result<Picture, RenderError> + Send + Sync>;

/// Keeps recently used pictures decoded, up to a number of bytes. When a new
/// picture would go over the budget, the ones used longest ago are dropped
/// and decoded again if they are needed later. Memory therefore stays flat
/// however many scenes a video has.
pub struct PictureCache {
    budget: usize,
    load: Loader,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    pictures: HashMap<AssetHash, (Arc<Picture>, u64)>,
    bytes: usize,
    /// Goes up with every use; the smallest stamp is the least recently used.
    clock: u64,
}

impl PictureCache {
    pub fn new(byte_budget: usize, load: Loader) -> PictureCache {
        PictureCache {
            budget: byte_budget,
            load,
            held: Mutex::new(Held::default()),
        }
    }

    /// Bytes of decoded pictures held right now.
    pub fn bytes(&self) -> usize {
        self.lock().bytes
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        // A panic while holding the lock cannot leave the map half-updated in
        // a way that matters, so a poisoned lock is still usable.
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

impl PictureSource for PictureCache {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        {
            let mut held = self.lock();
            held.clock += 1;
            let now = held.clock;
            if let Some((picture, used)) = held.pictures.get_mut(asset) {
                *used = now;
                return Ok(picture.clone());
            }
        }
        // Decoding happens outside the lock so other threads are not held up.
        // Two threads may decode the same picture at once; the second result
        // is simply dropped.
        let picture = Arc::new((self.load)(asset)?);

        let mut held = self.lock();
        held.clock += 1;
        let now = held.clock;
        if let Some((existing, used)) = held.pictures.get_mut(asset) {
            *used = now;
            return Ok(existing.clone());
        }
        held.bytes += picture.rgba.len();
        held.pictures.insert(asset.clone(), (picture.clone(), now));
        while held.bytes > self.budget {
            let oldest = held
                .pictures
                .iter()
                .filter(|(hash, _)| *hash != asset)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(hash, _)| hash.clone());
            let Some(oldest) = oldest else {
                break; // Only the new picture is left; it is kept even if it alone is over budget.
            };
            if let Some((dropped, _)) = held.pictures.remove(&oldest) {
                held.bytes -= dropped.rgba.len();
            }
        }
        Ok(picture)
    }
}
