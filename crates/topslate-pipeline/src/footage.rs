//! Bringing the creator's own video files into a project (D1).
//!
//! A file is checked before anything is copied: the helper must be able to
//! read it, its picture must be in a format this version accepts, and the disk
//! must have room for it and its proxy. A proxy, a small steady copy, is made
//! when the original would be slow or unreliable to preview and analyse:
//! larger than 1080p, frames unevenly spaced, or ProRes. Previews and analysis
//! read the proxy; the final render reads the original.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use topslate_core::AssetHash;
use topslate_media::{Ffmpeg, MediaError, MediaKind, Probe, VIDEO_CODECS};
use topslate_store::{AssetOrigin, ProjectStore};

use crate::PipelineError;

/// What this version accepts, said whenever a file is refused.
const ACCEPTED: &str = "This version accepts MP4 or MOV files with H.264, HEVC or ProRes pictures; \
     convert the file with another program first (this one does not convert).";

/// Kept free on the disk after an import, so the project can still be saved.
const RESERVE_BYTES: u64 = 64 * 1024 * 1024;
/// What a proxy uses per second: 2 Mbit/s of picture and 128 kbit/s of sound.
const PROXY_BYTES_PER_SECOND: u64 = (2_000_000 + 128_000) / 8;

/// One imported video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub asset: AssetHash,
    pub probe: Probe,
    /// The proxy, when the file needs one.
    pub proxy: Option<PathBuf>,
}

/// One file in a project, as `topslate assets` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub asset: AssetHash,
    /// The name the file had when it was first added.
    pub name: String,
    pub bytes: u64,
    /// What the helper found, when it has been asked.
    pub probe: Option<Probe>,
    pub proxy: Option<PathBuf>,
}

/// Whether previews and analysis should read a smaller, steady copy.
pub fn needs_proxy(probe: &Probe) -> bool {
    let large = probe
        .display_size()
        .is_some_and(|(w, h)| u64::from(w) * u64::from(h) > 1920 * 1080);
    let uneven = probe.video.as_ref().is_some_and(|v| v.variable_rate);
    large || uneven || probe.codec == "prores"
}

/// Free space on the disk that holds `dir`, as the operating system reports it.
pub fn free_disk_bytes(dir: &Path) -> io::Result<u64> {
    let stats = rustix::fs::statvfs(dir).map_err(io::Error::from)?;
    Ok(stats.f_bavail.saturating_mul(stats.f_frsize))
}

/// Copies a video into the project after checking it, makes its proxy when it
/// needs one, and records what was found. `free_bytes` reports the free space
/// on the disk that holds a folder (see [`free_disk_bytes`]).
pub fn import_footage(
    store: &mut ProjectStore,
    ffmpeg: &Ffmpeg,
    file: &Path,
    free_bytes: &dyn Fn(&Path) -> io::Result<u64>,
) -> Result<Imported, PipelineError> {
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| file.display().to_string());
    let refuse = |why: String| {
        PipelineError::Refused(format!("`{name}` was not imported: {why}. {ACCEPTED}"))
    };

    let size = fs::metadata(file)
        .map_err(|e| PipelineError::Refused(format!("`{name}` cannot be read: {e}.")))?
        .len();
    let probe = match ffmpeg.probe(file) {
        Ok(probe) => probe,
        Err(MediaError::NotMedia(why)) => return Err(refuse(why)),
        Err(MediaError::TooLarge(why)) => return Err(refuse(format!("it is too large ({why})"))),
        Err(e) => return Err(e.into()),
    };
    match probe.kind {
        MediaKind::Video => {}
        MediaKind::Still => return Err(refuse("it is a picture, not a video".to_string())),
        MediaKind::Audio => return Err(refuse("it is a sound file, not a video".to_string())),
    }
    if !VIDEO_CODECS.contains(&probe.codec.as_str()) {
        return Err(refuse(format!(
            "its picture is in the {} format",
            probe.codec
        )));
    }

    let proxy_wanted = needs_proxy(&probe);
    let seconds = probe
        .duration
        .map_or(0, |d| d.to_millis().max(0) as u64 / 1000 + 1);
    let needed = size
        .saturating_add(if proxy_wanted {
            seconds.saturating_mul(PROXY_BYTES_PER_SECOND)
        } else {
            0
        })
        .saturating_add(RESERVE_BYTES);
    let free = free_bytes(store.dir())?;
    if free < needed {
        return Err(PipelineError::Refused(format!(
            "`{name}` was not imported: it needs about {} MB on the disk with its proxy, and {} MB is free. \
             Free some space and try again.",
            needed.div_ceil(1_000_000),
            free / 1_000_000
        )));
    }

    let asset = store.import_asset(
        file,
        AssetOrigin::Imported {
            original_path: file.display().to_string(),
        },
    )?;
    let json = serde_json::to_string(&probe)
        .map_err(|e| PipelineError::Data(format!("what was found could not be saved: {e}")))?;
    store.put_probe_json(&asset, &json)?;

    let proxy = if proxy_wanted {
        let path = proxy_path(store, &asset);
        if !path.is_file() {
            let stored = store.asset_path(&asset).ok_or_else(|| {
                PipelineError::Data(format!("the file {asset} is missing from the project"))
            })?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            ffmpeg.make_proxy(&stored, &probe, &path)?;
        }
        Some(path)
    } else {
        None
    };
    Ok(Imported {
        asset,
        probe,
        proxy,
    })
}

/// Every video imported into the project, oldest first.
pub fn list_footage(store: &ProjectStore) -> Result<Vec<Listed>, PipelineError> {
    let mut listed = Vec::new();
    for stored in store.assets()? {
        if !matches!(stored.origin, AssetOrigin::Imported { .. }) {
            continue;
        }
        let probe: Option<Probe> = store
            .probe_json(&stored.hash)?
            .and_then(|json| serde_json::from_str(&json).ok());
        if probe.as_ref().is_some_and(|p| p.kind != MediaKind::Video) {
            continue;
        }
        let proxy = Some(proxy_path(store, &stored.hash)).filter(|p| p.is_file());
        listed.push(Listed {
            asset: stored.hash,
            name: stored.original_name,
            bytes: stored.byte_len,
            probe,
            proxy,
        });
    }
    Ok(listed)
}

/// `proxies/<hash>.mp4` inside the project.
fn proxy_path(store: &ProjectStore, asset: &AssetHash) -> PathBuf {
    store.dir().join("proxies").join(format!("{asset}.mp4"))
}
