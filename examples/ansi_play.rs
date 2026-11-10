//! Play one bundle unit at its native cell size.
//!
//! Usage: cargo run --example ansi_play -- <bundle-dir> [unit_index] [seconds]
//!
//! The terminal must be at least unit.grid.cols by unit.grid.rows cells. The
//! example loops the unit's frames at the bundle fps, then restores the screen
//! and cursor. It writes only the terminal stream; no frame data is saved.

use std::env;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::{Bundle, Unit};
use elymsprism::render::{Framebuffer, PlaybackState, Replayer, Time};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "fixtures/bundle".to_owned());
    let unit_index = args
        .next()
        .map(|value| value.parse::<usize>())
        .transpose()?
        .unwrap_or(0);
    let seconds = args
        .next()
        .map(|value| value.parse::<f64>())
        .transpose()?
        .unwrap_or(8.0);

    let bundle = Bundle::load(path)?;
    let unit = bundle
        .units
        .get(unit_index)
        .expect("unit index out of range");
    let player = Replayer::new(&bundle);
    let mut frame = Framebuffer::new(unit.grid);
    let mut adapter = AnsiAdapter::new(unit.grid);

    let stdout = io::stdout();
    let mut out = stdout.lock();
    adapter.enter(&mut out)?;
    let played = play(&player, unit, &mut frame, &mut adapter, &mut out, seconds);
    let left = adapter.leave(&mut out);
    out.flush()?;
    played?;
    left?;
    Ok(())
}

fn play(
    player: &Replayer<'_>,
    unit: &Unit,
    frame: &mut Framebuffer,
    adapter: &mut AnsiAdapter,
    out: &mut impl Write,
    seconds: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let frames = unit.frames.len() as u32;
    let frame_time = Duration::from_secs_f64(1.0 / unit.fps);
    let started = Instant::now();
    let mut frame_index = 0u32;

    while started.elapsed().as_secs_f64() < seconds {
        player.render_into(
            &PlaybackState::new(unit.slug.as_str(), frame_index),
            Time::from_seconds(started.elapsed().as_secs_f64()),
            frame,
        )?;
        adapter.present(frame, out)?;
        out.flush()?;
        frame_index = (frame_index + 1) % frames;
        thread::sleep(frame_time);
    }

    Ok(())
}
