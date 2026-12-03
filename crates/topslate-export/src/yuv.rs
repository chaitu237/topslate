//! Picture format for the encoder: planar YUV 4:2:0, BT.709, limited range.
//!
//! Frames are drawn as RGBA (8.3 MB at 1080p) and the encoder wants 4:2:0 (3.1 MB). Doing the
//! conversion here, on the threads that draw, sends a third of the bytes down the pipe and
//! leaves the encoder's process with nothing to convert.

const KR: f64 = 0.2126;
const KB: f64 = 0.0722;
const KG: f64 = 1.0 - KR - KB;
/// 16.16 fixed point.
const ONE: f64 = 65536.0;
const fn fixed(x: f64) -> i32 {
    (if x < 0.0 {
        x * ONE - 0.5
    } else {
        x * ONE + 0.5
    }) as i32
}
// Limited range: luma spans 16..=235 (219 steps) and chroma 16..=240 (224 steps).
const Y_R: i32 = fixed(KR * 219.0 / 255.0);
const Y_G: i32 = fixed(KG * 219.0 / 255.0);
const Y_B: i32 = fixed(KB * 219.0 / 255.0);
const U_R: i32 = fixed(-KR / (2.0 * (1.0 - KB)) * 224.0 / 255.0);
const U_G: i32 = fixed(-KG / (2.0 * (1.0 - KB)) * 224.0 / 255.0);
const U_B: i32 = fixed(0.5 * 224.0 / 255.0);
const V_R: i32 = U_B;
const V_G: i32 = fixed(-KG / (2.0 * (1.0 - KR)) * 224.0 / 255.0);
const V_B: i32 = fixed(-KB / (2.0 * (1.0 - KR)) * 224.0 / 255.0);

/// Converts opaque RGBA to planar YUV 4:2:0 (all Y, then all U, then all V) and puts the
/// result in `out`. Each chroma value comes from the average of its 2x2 block of pixels.
/// `width` and `height` must be even and `rgba` must hold `width * height` pixels.
pub fn rgba_to_yuv420(rgba: &[u8], width: u32, height: u32, out: &mut Vec<u8>) {
    let (w, h) = (width as usize, height as usize);
    assert!(
        w % 2 == 0 && h % 2 == 0 && rgba.len() == w * h * 4,
        "a {width}x{height} picture needs even sides and {} bytes",
        w * h * 4
    );
    out.clear();
    out.resize(w * h * 3 / 2, 0);
    let (luma, chroma) = out.split_at_mut(w * h);
    let (u_plane, v_plane) = chroma.split_at_mut(w * h / 4);
    let pairs = rgba
        .chunks_exact(w * 8)
        .zip(luma.chunks_exact_mut(w * 2))
        .zip(
            u_plane
                .chunks_exact_mut(w / 2)
                .zip(v_plane.chunks_exact_mut(w / 2)),
        );
    for ((pair, luma_pair), (u_row, v_row)) in pairs {
        let (top, bottom) = pair.split_at(w * 4);
        let (y_top, y_bottom) = luma_pair.split_at_mut(w);
        for x in 0..w / 2 {
            let mut sum = [0_i32; 3];
            for (row, y_row) in [(top, &mut *y_top), (bottom, &mut *y_bottom)] {
                for dx in 0..2 {
                    let at = (x * 2 + dx) * 4;
                    let (r, g, b) = (
                        i32::from(row[at]),
                        i32::from(row[at + 1]),
                        i32::from(row[at + 2]),
                    );
                    y_row[x * 2 + dx] =
                        ((Y_R * r + Y_G * g + Y_B * b + (16 << 16) + (1 << 15)) >> 16) as u8;
                    sum[0] += r;
                    sum[1] += g;
                    sum[2] += b;
                }
            }
            // Four pixels were added, so the shift is two bits more.
            let [r, g, b] = sum;
            u_row[x] = ((U_R * r + U_G * g + U_B * b + (128 << 18) + (1 << 17)) >> 18) as u8;
            v_row[x] = ((V_R * r + V_G * g + V_B * b + (128 << 18) + (1 << 17)) >> 18) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(pixel: [u8; 3]) -> (u8, u8, u8) {
        let rgba = [pixel[0], pixel[1], pixel[2], 255].repeat(4);
        let mut out = Vec::new();
        rgba_to_yuv420(&rgba, 2, 2, &mut out);
        (out[0], out[4], out[5])
    }

    #[test]
    fn black_white_and_grey_have_the_limited_range_levels() {
        assert_eq!(convert([0, 0, 0]), (16, 128, 128));
        assert_eq!(convert([255, 255, 255]), (235, 128, 128));
        assert_eq!(convert([128, 128, 128]), (126, 128, 128));
    }

    #[test]
    fn the_planes_have_the_sizes_the_encoder_expects() {
        let mut out = Vec::new();
        rgba_to_yuv420(&[0; 8 * 4 * 4], 8, 4, &mut out);
        assert_eq!(out.len(), 8 * 4 + 2 * (4 * 2));
    }
}
