//! Preview one bundle frame through the ANSI adapter.
//!
//! Usage: cargo run --example ansi_preview -- fixtures/bundle [frame] [hold_ms]
//!
//! Run this inside a terminal. The example enters the alternate screen, shows
//! one frame, waits, then restores the screen and cursor.

use std::env;
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::Bundle;
use elymsprism::render::{PlaybackState, Replayer, Time};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "fixtures/bundle".to_owned());
    let frame_index = args
        .next()
        .map(|value| value.parse::<u32>())
        .transpose()?
        .unwrap_or(0);
    let hold_ms = args
        .next()
        .map(|value| value.parse::<u64>())
        .transpose()?
        .unwrap_or(2000);

    let bundle = Bundle::load(path)?;
    let unit = bundle.units.first().expect("bundle has no units");
    let player = Replayer::new(&bundle);
    let frame = player.render(
        &PlaybackState::new(unit.slug.as_str(), frame_index),
        Time::ZERO,
    )?;

    let mut adapter = AnsiAdapter::new(unit.grid);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    adapter.enter(&mut out)?;
    let presented = adapter.present(&frame, &mut out);
    out.flush()?;
    if presented.is_ok() {
        thread::sleep(Duration::from_millis(hold_ms));
    }
    let left = adapter.leave(&mut out);
    out.flush()?;
    presented?;
    left?;
    Ok(())
}
