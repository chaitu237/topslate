//! The stand-in sidecar as a program of its own, for this crate's tests. The `topslate` program has
//! the same thing as `topslate sidecar stand-in`.

use topslate_sidecar::Kind;

fn main() {
    let kind = match std::env::args().nth(1).as_deref() {
        Some("speech") => Kind::Speech,
        Some("transcribe") => Kind::Transcribe,
        _ => {
            eprintln!("usage: topslate-standin-sidecar speech|transcribe");
            std::process::exit(2);
        }
    };
    topslate_sidecar::standin::run(kind);
}
