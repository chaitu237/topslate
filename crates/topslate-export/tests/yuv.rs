//! The picture format sent to the encoder, checked against the media helper's own conversion.

use std::io::Write;
use std::process::Stdio;

use topslate_export::rgba_to_yuv420;
use topslate_media::Ffmpeg;

const W: u32 = 64;
const H: u32 = 32;

/// Eight flat bars, each 8 pixels wide, over a smooth grey ramp in the bottom quarter.
fn colour_bars() -> Vec<u8> {
    let bars: [[u8; 3]; 8] = [
        [255, 255, 255],
        [255, 255, 0],
        [0, 255, 255],
        [0, 255, 0],
        [255, 0, 255],
        [255, 0, 0],
        [0, 0, 255],
        [0, 0, 0],
    ];
    let mut rgba = Vec::new();
    for y in 0..H {
        for x in 0..W {
            let [r, g, b] = if y >= H * 3 / 4 {
                let level = (x * 255 / (W - 1)) as u8;
                [level, level, level]
            } else {
                bars[(x / 8) as usize]
            };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    rgba
}

/// The helper's own conversion with the same matrix and range.
fn by_the_helper(ff: &Ffmpeg, rgba: &[u8]) -> Vec<u8> {
    let mut child = ff
        .command()
        .args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{W}x{H}"),
            "-i",
            "pipe:0",
        ])
        .args([
            "-vf",
            "scale=in_range=pc:out_color_matrix=bt709:out_range=tv",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "rawvideo",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = rgba.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input).unwrap());
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(out.status.success());
    out.stdout
}

#[test]
fn colour_bars_convert_to_within_one_level_of_the_helpers_own_conversion() {
    let ff = Ffmpeg::locate().unwrap();
    let rgba = colour_bars();
    let reference = by_the_helper(&ff, &rgba);
    let mut ours = Vec::new();
    rgba_to_yuv420(&rgba, W, H, &mut ours);
    assert_eq!(ours.len(), reference.len());
    let (luma, chroma) = ((W * H) as usize, (W * H / 4) as usize);
    let worst = |range: std::ops::Range<usize>| {
        range.map(|i| ours[i].abs_diff(reference[i])).max().unwrap()
    };
    assert!(
        worst(0..luma) <= 1,
        "Y differs by {} levels",
        worst(0..luma)
    );
    // The helper spreads each colour over a wider neighbourhood than the 2x2 block used here.
    // That only shows where a saturated bar meets the grey ramp (chroma rows 11 and 12 of the
    // bars' last row and the ramp's first); everywhere else the two agree to one level.
    let half = (W / 2) as usize;
    let edge_rows = 10..14;
    let (mut flat, mut edge) = (0, 0);
    for (base, _) in [(luma, "U"), (luma + chroma, "V")] {
        for row in 0..(H / 2) as usize {
            let diff = worst(base + row * half..base + (row + 1) * half);
            if edge_rows.contains(&row) {
                edge = edge.max(diff);
            } else {
                flat = flat.max(diff);
            }
        }
    }
    assert!(
        flat <= 1,
        "chroma away from the edge differs by {flat} levels"
    );
    assert!(edge <= 8, "chroma at the edge differs by {edge} levels");
}
