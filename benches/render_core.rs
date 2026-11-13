//! Render-core probe using the real Framebuffer and Replayer.
//!
//! Two cell grids are measured:
//!
//! - 1920x1080 cells: the existing core envelope in ADR-0001 and
//!   benches/stack_probe.rs;
//! - 3840x1080 cells: contract-exact 4K UHD half-block (3840x2160 pixels),
//!   because CONTRACT.md defines one cell as 1 column by 2 pixels.
//!
//! Both frames are synthetic and generated here; no upstream content enters
//! this repository.
//!
//! Run with: cargo bench --bench render_core

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use elymsprism::bundle::{Bundle, Frame, Grid, PixelFormat, Public, Source, Transparency, Unit};
use elymsprism::render::{Framebuffer, PlaybackState, Replayer, Time};

const ITERATIONS: u32 = 10;

fn synthetic_bundle(cols: u32, rows: u32) -> Bundle {
    let width = cols;
    let height = rows * 2;
    let mut rgb = vec![0u8; (width as usize) * (height as usize) * 3];
    for (index, byte) in rgb.iter_mut().enumerate() {
        *byte = (index % 251) as u8;
    }

    let frame = Frame {
        name: "0001.ppm".to_owned(),
        width,
        height,
        sha256: String::new(),
        rgb,
    };
    let unit = Unit {
        version: "2.0".to_owned(),
        slug: "bench".to_owned(),
        grid: Grid { cols, rows },
        fps: 60.0,
        public: Public::True,
        license: "CC0".to_owned(),
        source: Source {
            repo: "synthetic".to_owned(),
            note: "render-core bench".to_owned(),
        },
        pixel_format: PixelFormat {
            encoding: "ppm-p6".to_owned(),
            maxval: 255,
            width,
            height,
        },
        transparency: Transparency::None,
        sha256: String::new(),
        frames: vec![frame],
    };
    Bundle {
        root: PathBuf::from("."),
        version: "2.0".to_owned(),
        generated_at: "2026-11-10T00:00:00Z".to_owned(),
        generated_by: "render-core bench".to_owned(),
        source_repo: "synthetic".to_owned(),
        source_commit: None,
        sha256: String::new(),
        units: vec![unit],
    }
}

fn run_case(label: &str, cols: u32, rows: u32) {
    let bundle = synthetic_bundle(cols, rows);
    let player = Replayer::new(&bundle);
    let state = PlaybackState::new("bench", 0);
    let mut framebuffer = Framebuffer::new(Grid { cols, rows });
    let mut raster = Vec::with_capacity((cols as usize) * (rows as usize) * 6);

    player
        .render_into(&state, Time::ZERO, &mut framebuffer)
        .expect("warm-up render");

    let start = Instant::now();
    for _ in 0..ITERATIONS {
        player
            .render_into(&state, Time::ZERO, &mut framebuffer)
            .expect("render");
        black_box(&framebuffer);
    }
    let render_s = start.elapsed().as_secs_f64() / f64::from(ITERATIONS);

    let start = Instant::now();
    for _ in 0..ITERATIONS {
        framebuffer.expand_rgb_into(&mut raster);
        black_box(&raster);
    }
    let expand_s = start.elapsed().as_secs_f64() / f64::from(ITERATIONS);

    println!("case: {label}");
    println!(
        "  grid: {cols}x{rows} cells ({}x{} pixels, {} cells)",
        cols,
        rows * 2,
        cols as u64 * u64::from(rows)
    );
    println!(
        "  render_into: {:.3} ms/frame, {:.1} fps, {:.1}x headroom over 60 fps",
        render_s * 1000.0,
        1.0 / render_s,
        (1.0 / 60.0) / render_s
    );
    println!(
        "  expand_rgb_into: {:.3} ms/frame, {:.1} fps",
        expand_s * 1000.0,
        1.0 / expand_s
    );
    println!("  raster bytes: {}", raster.len());
}

fn main() {
    run_case("ADR-0001 core envelope (1920x1080 cells)", 1920, 1080);
    run_case(
        "contract-exact 4K UHD half-block (3840x1080 cells)",
        3840,
        1080,
    );
}
