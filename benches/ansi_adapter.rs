//! 160x90 ANSI adapter probe: full frame bytes/time and dirty-frame bytes/time.
//!
//! The frame is a synthetic stage of flat regions and blocks, not upstream
//! content. It exercises the 160x90 budgets: 100 KiB steady dirty frame and
//! 256 KiB full frame.
//!
//! Run with: cargo bench --bench ansi_adapter

use std::hint::black_box;
use std::time::Instant;

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::Grid;
use elymsprism::render::{Cell, Framebuffer, Rgb};

const COLS: u32 = 160;
const ROWS: u32 = 90;
const ITERATIONS: u32 = 200;

fn rect(frame: &mut Framebuffer, x: u32, y: u32, width: u32, height: u32, fg: Rgb, bg: Rgb) {
    for row in y..y + height {
        for column in x..x + width {
            assert!(frame.set(column, row, Cell::half_block(fg, bg)));
        }
    }
}

fn stage() -> Framebuffer {
    let mut frame = Framebuffer::new(Grid {
        cols: COLS,
        rows: ROWS,
    });
    frame.fill(Cell::half_block(Rgb::new(24, 28, 40), Rgb::new(8, 10, 16)));
    rect(
        &mut frame,
        0,
        64,
        160,
        26,
        Rgb::new(36, 72, 48),
        Rgb::new(12, 28, 18),
    );
    rect(
        &mut frame,
        12,
        18,
        34,
        20,
        Rgb::new(210, 90, 40),
        Rgb::new(90, 30, 20),
    );
    rect(
        &mut frame,
        56,
        10,
        28,
        30,
        Rgb::new(60, 150, 210),
        Rgb::new(20, 50, 80),
    );
    rect(
        &mut frame,
        96,
        22,
        40,
        18,
        Rgb::new(230, 210, 90),
        Rgb::new(90, 80, 30),
    );
    rect(
        &mut frame,
        130,
        14,
        22,
        34,
        Rgb::new(170, 70, 190),
        Rgb::new(60, 20, 70),
    );
    rect(
        &mut frame,
        24,
        44,
        20,
        18,
        Rgb::new(220, 220, 220),
        Rgb::new(80, 80, 80),
    );
    rect(
        &mut frame,
        78,
        48,
        18,
        14,
        Rgb::new(120, 220, 160),
        Rgb::new(40, 80, 60),
    );
    rect(
        &mut frame,
        110,
        52,
        26,
        10,
        Rgb::new(240, 120, 180),
        Rgb::new(90, 40, 70),
    );
    rect(
        &mut frame,
        140,
        40,
        14,
        20,
        Rgb::new(100, 100, 240),
        Rgb::new(40, 40, 90),
    );
    frame
}

fn main() {
    let frame_a = stage();
    let mut frame_b = stage();
    rect(
        &mut frame_b,
        5,
        5,
        5,
        5,
        Rgb::new(255, 30, 30),
        Rgb::new(90, 0, 0),
    );

    let mut adapter = AnsiAdapter::new(Grid {
        cols: COLS,
        rows: ROWS,
    });

    let mut full_bytes = 0;
    let mut full_runs = 0;
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        adapter.invalidate();
        let stats = adapter.encode(black_box(&frame_a)).expect("full encode");
        full_bytes = stats.bytes;
        full_runs = stats.runs;
        black_box(stats);
    }
    let full_s = start.elapsed().as_secs_f64() / f64::from(ITERATIONS);

    adapter.invalidate();
    adapter.encode(&frame_a).expect("warm-up");
    let mut dirty_bytes = 0;
    let mut dirty_runs = 0;
    let start = Instant::now();
    for index in 0..ITERATIONS {
        let frame = if index % 2 == 0 { &frame_b } else { &frame_a };
        let stats = adapter.encode(black_box(frame)).expect("dirty encode");
        dirty_bytes = stats.bytes;
        dirty_runs = stats.runs;
        black_box(stats);
    }
    let dirty_s = start.elapsed().as_secs_f64() / f64::from(ITERATIONS);

    println!("grid: {COLS}x{ROWS} cells");
    println!(
        "full frame:  {} bytes, {} runs, {:.3} ms/frame, {:.0} fps, full budget 256 KiB {}",
        full_bytes,
        full_runs,
        full_s * 1000.0,
        1.0 / full_s,
        if full_bytes < 256 * 1024 {
            "PASS"
        } else {
            "FAIL"
        }
    );
    println!(
        "dirty frame: {} bytes, {} runs, {:.3} ms/frame, {:.0} fps (25 dirty cells), steady budget 100 KiB {}",
        dirty_bytes,
        dirty_runs,
        dirty_s * 1000.0,
        1.0 / dirty_s,
        if dirty_bytes < 100 * 1024 {
            "PASS"
        } else {
            "FAIL"
        }
    );
}
