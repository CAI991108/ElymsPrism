//! Synthetic stack probe: framebuffer fill + worst-case ANSI half-block encoding.
//!
//! This is deliberately not the engine. #3 defines the real framebuffer type;
//! #4 has the real dirty-cell / run-length encoder. This probe keeps the
//! worst-case ceiling and only answers one question: does Rust have enough
//! headroom for the L1 and 4K performance envelopes?
//!
//! 320x90 / 320x120 / 960x360 are the current upstream bundle grids (dimensions
//! only; no upstream pixels or content are read here).
//!
//! Run with: cargo bench --bench stack_probe

use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Copy, Default)]
struct Cell {
    top: u32,
    bottom: u32,
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

fn fill(frame: &mut [Cell], cols: usize, rows: usize, frame_index: usize) {
    for y in 0..rows {
        for x in 0..cols {
            let r = ((x * 13 + y * 7 + frame_index * 3) & 0xff) as u8;
            let g = ((x * 5 + y * 17 + frame_index * 11) & 0xff) as u8;
            let b = ((x * 19 + y * 3 + frame_index * 23) & 0xff) as u8;
            let i = y * cols + x;
            frame[i] = Cell {
                top: rgb(r, g, b),
                bottom: rgb(b, r, g),
            };
        }
    }
}

fn push_u32(out: &mut Vec<u8>, mut n: u32) {
    let mut buf = [0u8; 10];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

fn push_rgb(out: &mut Vec<u8>, color: u32) {
    push_u32(out, (color >> 16) & 0xff);
    out.push(b';');
    push_u32(out, (color >> 8) & 0xff);
    out.push(b';');
    push_u32(out, color & 0xff);
}

fn encode_ansi(frame: &[Cell], out: &mut Vec<u8>) {
    out.clear();
    for cell in frame {
        out.extend_from_slice(b"\x1b[38;2;");
        push_rgb(out, cell.top);
        out.extend_from_slice(b";48;2;");
        push_rgb(out, cell.bottom);
        out.push(b'm');
        out.extend_from_slice("▀".as_bytes());
    }
    out.extend_from_slice(b"\x1b[0m");
}

fn main() {
    let cases = [
        (160usize, 90usize),
        (320, 90),
        (320, 120),
        (960, 360),
        (1920, 1080),
    ];

    println!(
        "{:<11} {:>10} {:>12} {:>10} {:>12} {:>12} {:>10}",
        "grid", "cells", "encode ms", "fps", "bytes/frame", "MiB/s", "fill ms"
    );
    println!("{}", "-".repeat(83));

    for (cols, rows) in cases {
        let cells = cols * rows;
        let mut frame = vec![Cell::default(); cells];
        fill(&mut frame, cols, rows, 0);
        let mut out = Vec::with_capacity(cells.saturating_mul(40));

        let encode_iters = (50_000_000 / cells).clamp(1, 10_000);
        let start = Instant::now();
        for _ in 0..encode_iters {
            encode_ansi(black_box(&frame), &mut out);
            black_box(out.len());
        }
        let encode_elapsed = start.elapsed();
        let encode_s = encode_elapsed.as_secs_f64() / encode_iters as f64;
        let bytes = out.len();
        let mib_s = (bytes as f64 / (1024.0 * 1024.0)) / encode_s;

        let fill_iters = (500_000_000 / cells).clamp(1, 100_000);
        let start = Instant::now();
        for i in 0..fill_iters {
            fill(&mut frame, cols, rows, i);
        }
        let fill_elapsed = start.elapsed();
        let fill_s = fill_elapsed.as_secs_f64() / fill_iters as f64;
        black_box(&frame);

        println!(
            "{:<11} {:>10} {:>12.3} {:>10.1} {:>12} {:>12.1} {:>10.3}",
            format!("{cols}x{rows}"),
            cells,
            encode_s * 1000.0,
            1.0 / encode_s,
            bytes,
            mib_s,
            fill_s * 1000.0
        );
    }
}
