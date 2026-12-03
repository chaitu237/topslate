//! Where a picture lands in a frame.

use topslate_data::{CameraMove, Ease, View};

/// The view part-way through a move. `progress` runs from 0 at the first
/// frame of a scene towards 1 at its end.
pub(crate) fn view_at(camera: &CameraMove, progress: f64) -> View {
    let p = progress.clamp(0.0, 1.0);
    let eased = match camera.ease {
        Ease::Linear => p,
        // Smoothstep: no speed at either end.
        Ease::InOut => p * p * (3.0 - 2.0 * p),
    } as f32;
    let mix = |from: f32, to: f32| from + (to - from) * eased;
    View {
        scale: mix(camera.start.scale, camera.end.scale),
        x: mix(camera.start.x, camera.end.x),
        y: mix(camera.start.y, camera.end.y),
    }
}

/// How to place a picture so that `view` fills the frame: multiply picture
/// coordinates by `scale`, then add `(dx, dy)`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct Placement {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
}

/// The picture always covers the whole frame. A view that would show past an
/// edge of the picture is moved back inside it.
pub(crate) fn place(picture: (u32, u32), frame: (u32, u32), view: View) -> Placement {
    let (pw, ph) = (picture.0 as f32, picture.1 as f32);
    let (fw, fh) = (frame.0 as f32, frame.1 as f32);
    let cover = (fw / pw).max(fh / ph);
    let scale = cover * view.scale.max(1.0);
    // The part of the picture that is visible, in picture pixels.
    let (visible_w, visible_h) = (fw / scale, fh / scale);
    let centre = |wanted: f32, size: f32, visible: f32| {
        let half = visible / 2.0;
        if half >= size - half {
            size / 2.0
        } else {
            (wanted * size).clamp(half, size - half)
        }
    };
    let cx = centre(view.x, pw, visible_w);
    let cy = centre(view.y, ph, visible_h);
    Placement {
        scale,
        dx: fw / 2.0 - cx * scale,
        dy: fh / 2.0 - cy * scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(scale: f32, x: f32, y: f32) -> View {
        View { scale, x, y }
    }

    /// The frame rectangle, mapped back into picture pixels.
    fn visible(p: Placement, frame: (u32, u32)) -> (f32, f32, f32, f32) {
        (
            -p.dx / p.scale,
            -p.dy / p.scale,
            (frame.0 as f32 - p.dx) / p.scale,
            (frame.1 as f32 - p.dy) / p.scale,
        )
    }

    #[test]
    fn the_frame_never_shows_past_the_picture() {
        let cases = [
            ((1600, 900), (480, 270)),
            ((900, 1600), (480, 270)),
            ((1600, 900), (270, 480)),
            ((641, 359), (1920, 1080)),
            ((300, 300), (1080, 1920)),
        ];
        for (picture, frame) in cases {
            for v in [
                view(1.0, 0.5, 0.5),
                view(1.0, 0.0, 0.0),
                view(1.0, 1.0, 1.0),
                view(1.3, 0.05, 0.95),
                view(4.0, 0.5, 0.0),
            ] {
                let (left, top, right, bottom) = visible(place(picture, frame, v), frame);
                let slack = 0.01;
                assert!(
                    left >= -slack && top >= -slack,
                    "{picture:?} {frame:?} {v:?}"
                );
                assert!(
                    right <= picture.0 as f32 + slack && bottom <= picture.1 as f32 + slack,
                    "{picture:?} {frame:?} {v:?}"
                );
            }
        }
    }

    #[test]
    fn a_centred_view_keeps_the_centre_in_the_middle() {
        let p = place((1600, 900), (480, 270), view(1.25, 0.5, 0.5));
        assert!((800.0 * p.scale + p.dx - 240.0).abs() < 0.01);
        assert!((450.0 * p.scale + p.dy - 135.0).abs() < 0.01);
        assert!((p.scale - 0.375).abs() < 1e-6);
    }

    #[test]
    fn moves_start_and_end_where_they_say() {
        let camera = CameraMove {
            start: view(1.0, 0.2, 0.3),
            end: view(2.0, 0.8, 0.7),
            ease: Ease::InOut,
        };
        assert_eq!(view_at(&camera, 0.0), camera.start);
        assert_eq!(view_at(&camera, 1.0), camera.end);
        assert_eq!(view_at(&camera, 7.0), camera.end);
        assert_eq!(view_at(&camera, -1.0), camera.start);
        assert!((view_at(&camera, 0.5).scale - 1.5).abs() < 1e-6);
        let linear = CameraMove {
            ease: Ease::Linear,
            ..camera
        };
        assert!((view_at(&linear, 0.25).scale - 1.25).abs() < 1e-6);
        assert!(view_at(&camera, 0.25).scale < 1.25);
    }
}
