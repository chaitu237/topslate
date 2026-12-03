//! THROWAWAY EXPERIMENT (phase 0, spike 1). Not product code.
//!
//! Question: can frames drawn in Rust reach a Dioxus desktop window fast
//! enough for a 960x540 preview at 24 frames per second or better, and does
//! Dioxus keep up with a dense, keyboard-driven timeline?
//!
//! Candidate A, measured here: the page asks for each frame over a custom
//! protocol, receives raw RGBA bytes, and paints them on a canvas.
//!
//! The page runs for a fixed time, then reports its numbers back over the same
//! protocol; the program writes them to `results.txt` and exits.

use std::borrow::Cow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use dioxus::desktop::wry::http::Response;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap,
    PixmapPaint, Point, Rect, SpreadMode, Transform,
};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;
const SCENES: usize = 200;

static RENDER_NANOS: AtomicU64 = AtomicU64::new(0);
static RENDER_COUNT: AtomicU64 = AtomicU64::new(0);

fn main() {
    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("Spike 1: preview path")
                .with_inner_size(LogicalSize::new(1280.0, 900.0)),
        )
        .with_custom_protocol("frame", |_id, request| {
            let uri = request.uri().to_string();
            let path = request.uri().path().trim_start_matches('/').to_string();
            if path.starts_with("report") {
                write_report(&uri);
                std::process::exit(0);
            }
            let n: u64 = path.parse().unwrap_or(0);
            let started = Instant::now();
            let bytes = render_frame(n);
            RENDER_NANOS.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
            RENDER_COUNT.fetch_add(1, Ordering::Relaxed);
            Response::builder()
                .header("Access-Control-Allow-Origin", "*")
                .header("Content-Type", "application/octet-stream")
                .body(Cow::Owned(bytes))
                .expect("valid response")
        });
    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(app);
}

/// Stand-in for the compositor: a moving gradient, a scaled and filtered
/// picture with a slow push-in, a caption bar and a moving block.
fn render_frame(n: u64) -> Vec<u8> {
    let mut pixmap = Pixmap::new(WIDTH, HEIGHT).expect("pixmap");
    let t = n as f32 / 24.0;

    let mut paint = Paint::default();
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(WIDTH as f32, HEIGHT as f32),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(18, 24, 40, 255)),
            GradientStop::new((0.5 + 0.4 * (t * 0.7).sin()).clamp(0.05, 0.95), Color::from_rgba8(255, 176, 32, 255)),
            GradientStop::new(1.0, Color::from_rgba8(12, 80, 120, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .expect("gradient");
    pixmap.fill_rect(
        Rect::from_xywh(0.0, 0.0, WIDTH as f32, HEIGHT as f32).expect("rect"),
        &paint,
        Transform::identity(),
        None,
    );

    // A "picture" drawn with scaling and bilinear filtering, like a keyframe with a camera move.
    let picture = source_picture();
    let scale = 1.6 + 0.2 * (t * 0.3).sin();
    let picture_paint =
        PixmapPaint { opacity: 0.85, quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    pixmap.draw_pixmap(
        0,
        0,
        picture.as_ref(),
        &picture_paint,
        Transform::from_scale(scale, scale).post_translate(60.0 - 20.0 * t.sin(), 30.0),
        None,
    );

    // Caption scrim and a moving highlight.
    let mut scrim = Paint::default();
    scrim.set_color_rgba8(0, 0, 0, 150);
    pixmap.fill_rect(Rect::from_xywh(0.0, 420.0, WIDTH as f32, 120.0).expect("rect"), &scrim, Transform::identity(), None);
    let mut highlight = Paint::default();
    highlight.set_color_rgba8(255, 200, 60, 255);
    highlight.anti_alias = true;
    let x = 80.0 + ((n % 240) as f32 / 240.0) * 760.0;
    let mut builder = PathBuilder::new();
    builder.push_circle(x, 480.0, 22.0);
    if let Some(path) = builder.finish() {
        pixmap.fill_path(&path, &highlight, FillRule::Winding, Transform::identity(), None);
    }

    pixmap.take()
}

fn source_picture() -> &'static Pixmap {
    static PICTURE: std::sync::OnceLock<Pixmap> = std::sync::OnceLock::new();
    PICTURE.get_or_init(|| {
        let mut pixmap = Pixmap::new(512, 288).expect("pixmap");
        for (i, pixel) in pixmap.pixels_mut().iter_mut().enumerate() {
            let (x, y) = ((i % 512) as u32, (i / 512) as u32);
            let checker = ((x / 32 + y / 32) % 2) as u8;
            let c = tiny_skia::ColorU8::from_rgba(
                (x / 2) as u8,
                (y * 255 / 288) as u8,
                100 + checker * 100,
                255,
            );
            *pixel = c.premultiply();
        }
        pixmap
    })
}

fn write_report(uri: &str) {
    let count = RENDER_COUNT.load(Ordering::Relaxed).max(1);
    let render_ms = RENDER_NANOS.load(Ordering::Relaxed) as f64 / count as f64 / 1e6;
    let query = uri.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut out = String::from("candidate=A custom protocol, raw RGBA to canvas\n");
    out.push_str(&format!("frame_size={WIDTH}x{HEIGHT}\nframes_rendered={count}\nrust_render_ms_avg={render_ms:.2}\n"));
    for pair in query.split('&') {
        out.push_str(&pair.replace('=', "="));
        out.push('\n');
    }
    let path = std::env::var("SPIKE_RESULTS").unwrap_or_else(|_| "results.txt".to_string());
    let _ = std::fs::write(path, out);
}

const CSS: &str = "
body { margin: 0; background: #0b0e14; color: #e2e8f0; font: 13px -apple-system, sans-serif; }
canvas { display: block; margin: 12px auto; background: #000; }
#stats { text-align: center; height: 20px; }
#timeline { display: flex; flex-wrap: wrap; gap: 2px; padding: 12px; }
.scene { width: 56px; height: 34px; background: #1e2636; border: 1px solid #334155; border-radius: 4px;
         display: flex; align-items: center; justify-content: center; }
.scene:focus { outline: 2px solid #fbbf24; }
.sel { background: #fbbf24; color: #0b0e14; }
";

const SCRIPT: &str = r#"
(async () => {
  const W = 960, H = 540, RUN_MS = 20000;
  const canvas = document.getElementById('preview');
  const ctx = canvas.getContext('2d');
  const image = ctx.createImageData(W, H);
  const stats = document.getElementById('stats');
  const gaps = [], fetchMs = [];
  let n = 0;
  const start = performance.now();
  let last = start;
  while (performance.now() - start < RUN_MS) {
    const t0 = performance.now();
    const response = await fetch(`frame://localhost/${n}`);
    const bytes = new Uint8ClampedArray(await response.arrayBuffer());
    fetchMs.push(performance.now() - t0);
    image.data.set(bytes);
    ctx.putImageData(image, 0, 0);
    await new Promise(requestAnimationFrame);
    const now = performance.now();
    gaps.push(now - last);
    last = now;
    n++;
    if (n % 24 === 0) stats.textContent = `${(n / ((now - start) / 1000)).toFixed(1)} frames per second`;
  }
  const elapsed = (performance.now() - start) / 1000;
  const sorted = (a) => [...a].sort((x, y) => x - y);
  const pct = (a, p) => sorted(a)[Math.min(a.length - 1, Math.floor(a.length * p))];
  const over = gaps.filter((g) => g > 1000 / 24).length;

  // Timeline: time from a key press to the selection moving, 100 times.
  const keyMs = [];
  for (let i = 0; i < 100; i++) {
    const current = document.querySelector('[aria-selected="true"]');
    if (!current) break;
    current.focus();
    const before = current.id;
    const t0 = performance.now();
    current.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', code: 'ArrowRight', bubbles: true, cancelable: true }));
    let moved = false;
    for (let tries = 0; tries < 500; tries++) {
      await new Promise((r) => setTimeout(r, 0));
      const after = document.querySelector('[aria-selected="true"]');
      if (after && after.id !== before) { moved = true; break; }
    }
    if (!moved) break;
    keyMs.push(performance.now() - t0);
  }

  const q = [
    `frames_shown=${n}`,
    `seconds=${elapsed.toFixed(2)}`,
    `fps_avg=${(n / elapsed).toFixed(2)}`,
    `frame_gap_ms_p50=${pct(gaps, 0.5).toFixed(2)}`,
    `frame_gap_ms_p95=${pct(gaps, 0.95).toFixed(2)}`,
    `frame_gap_ms_max=${Math.max(...gaps).toFixed(2)}`,
    `frames_slower_than_24fps=${over}`,
    `fetch_and_copy_ms_p50=${pct(fetchMs, 0.5).toFixed(2)}`,
    `fetch_and_copy_ms_p95=${pct(fetchMs, 0.95).toFixed(2)}`,
    `timeline_scenes=${document.querySelectorAll('.scene').length}`,
    `key_moves_measured=${keyMs.length}`,
    `key_to_selection_ms_p50=${keyMs.length ? pct(keyMs, 0.5).toFixed(2) : 'none'}`,
    `key_to_selection_ms_p95=${keyMs.length ? pct(keyMs, 0.95).toFixed(2) : 'none'}`,
  ].join('&');
  await fetch(`frame://localhost/report?${q}`).catch(() => {});
})();
"#;

fn app() -> Element {
    let mut selected = use_signal(|| 0usize);
    use_effect(|| {
        document::eval(SCRIPT);
    });

    rsx! {
        style { {CSS} }
        canvas { id: "preview", width: "{WIDTH}", height: "{HEIGHT}" }
        div { id: "stats", role: "status", "starting" }
        div { id: "timeline", role: "listbox", aria_label: "Timeline",
            for i in 0..SCENES {
                div {
                    key: "{i}",
                    id: "scene-{i}",
                    class: if selected() == i { "scene sel" } else { "scene" },
                    role: "option",
                    tabindex: if selected() == i { "0" } else { "-1" },
                    aria_selected: if selected() == i { "true" } else { "false" },
                    aria_label: "Scene {i + 1} of {SCENES}, starts at {i * 6} seconds, 6 seconds long",
                    onclick: move |_| selected.set(i),
                    onkeydown: move |event: KeyboardEvent| match event.key() {
                        Key::ArrowRight => selected.set((i + 1).min(SCENES - 1)),
                        Key::ArrowLeft => selected.set(i.saturating_sub(1)),
                        _ => {}
                    },
                    "{i + 1}"
                }
            }
        }
    }
}
