//! The sound of a video.
//!
//! Voices and music are mixed as a stream, a block at a time, so memory does
//! not grow with the length of the video. Music is ducked under the voice
//! according to where the voice clips sit on the timeline. Loudness is
//! measured to EBU R128 and one gain brings the mix to the project's target;
//! a few peaks that would hold that gain down are turned down on their own.

mod limiter;
mod loudness;
mod mixer;
mod plan;

use std::io::Read;

use topslate_core::AssetHash;

pub use limiter::Limiter;
pub use loudness::{Loudness, Meter, gain_db_for};
pub use mixer::Mixer;
pub use plan::{MixPlan, Placed, plan};

/// Samples per second throughout the mix.
pub const RATE: u32 = 48_000;
/// Left and right.
pub const CHANNELS: usize = 2;

/// Where the mixer gets sound from: 32-bit float samples, little-endian,
/// 48 kHz, two channels interleaved.
pub trait AudioSource {
    fn open(&self, asset: &AssetHash) -> Result<Box<dyn Read + Send>, AudioError>;
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("the sound {0} could not be used: {1}")]
    Source(AssetHash, String),
    #[error("reading sound failed: {0}")]
    Io(#[from] std::io::Error),
}
