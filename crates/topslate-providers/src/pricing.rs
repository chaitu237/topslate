//! What a request costs, from the provider file. Integer arithmetic only;
//! every fraction rounds up, so an estimate is never low.

use topslate_core::{Flicks, Micros};
use topslate_data::{ProviderFile, TextModel};

use crate::ImageSize;

fn ceil_div(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

pub fn image(file: &ProviderFile, size: ImageSize) -> Micros {
    match size {
        ImageSize::K1 => file.image.price_1k,
        ImageSize::K2 => file.image.price_2k,
        ImageSize::K4 => file.image.price_4k,
    }
}

/// How long `words` take to say at the provider's pace.
pub fn speech_length(file: &ProviderFile, words: usize) -> Flicks {
    let per_minute = i64::from(file.speech.words_per_minute.max(1));
    Flicks::from_millis(ceil_div(words as i64 * 60_000, per_minute))
}

/// Speech is billed per started block of 10 seconds.
pub fn speech(file: &ProviderFile, words: usize) -> Micros {
    let ms = speech_length(file, words).to_millis();
    Micros(ceil_div(ms, 10_000) * file.speech.price_per_10s.0)
}

/// Transcription is billed per started minute.
pub fn transcribe(file: &ProviderFile, length: Flicks) -> Micros {
    let minutes = ceil_div(length.to_millis().max(0), 60_000);
    Micros(minutes * file.transcribe.price_per_minute.0)
}

pub fn music(file: &ProviderFile) -> Micros {
    file.music.price_per_track
}

/// Text costs per token in and out. A token is taken as four characters.
pub fn text(file: &ProviderFile, prompt_chars: usize, out_tokens: u32) -> Micros {
    text_of(&file.text, prompt_chars, out_tokens)
}

/// The same for any one text model.
pub fn text_of(model: &TextModel, prompt_chars: usize, out_tokens: u32) -> Micros {
    let tokens_in = ceil_div(prompt_chars as i64, 4);
    let cost_in = ceil_div(tokens_in * model.price_in_per_million.0, 1_000_000);
    let cost_out = ceil_div(
        i64::from(out_tokens) * model.price_out_per_million.0,
        1_000_000,
    );
    Micros(cost_in + cost_out)
}

/// Text billed by the tokens the provider reports.
pub fn text_tokens(file: &ProviderFile, tokens_in: u64, tokens_out: u64) -> Micros {
    text_tokens_of(&file.text, tokens_in, tokens_out)
}

/// The same for any one text model.
pub fn text_tokens_of(model: &TextModel, tokens_in: u64, tokens_out: u64) -> Micros {
    let per = |tokens: u64, price: Micros| ceil_div(tokens as i64 * price.0, 1_000_000);
    Micros(
        per(tokens_in, model.price_in_per_million) + per(tokens_out, model.price_out_per_million),
    )
}

/// How many searches a grounded call is assumed to run. The live service ran
/// several for one question, so an estimate that assumed one was too low.
pub const ASSUMED_SEARCHES: i64 = 3;

/// A grounded call: text plus the searches it is expected to run.
pub fn research(file: &ProviderFile, prompt_chars: usize, out_tokens: u32) -> Micros {
    text(file, prompt_chars, out_tokens) + Micros(file.grounding_per_request.0 * ASSUMED_SEARCHES)
}
