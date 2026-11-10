//! Preview a two-column stage: unit playback on the left, static text on the
//! right.
//!
//! Usage: cargo run --example stage_preview -- fixtures/bundle [frame] [hold_ms]
//!
//! Run inside a terminal. The example enters the alternate screen, shows the
//! composed 160x90 stage, waits, then restores the screen and cursor.

use std::env;
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::{Bundle, Grid};
use elymsprism::render::{Cell, PlaybackState, Replayer, Rgb, Time};
use elymsprism::stage::{Axis, BorderStyle, Layout, PaneId, PaneSpec, Ratio, Stage};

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

    let left = PaneSpec::new(PaneId::new(0), 1, 1);
    let right = PaneSpec::new(PaneId::new(1), 1, 1);
    let layout = Layout::split(
        Axis::Columns,
        Ratio::new(0.62)?,
        true,
        Layout::pane(left),
        Layout::pane(right),
    );
    let canvas = Grid {
        cols: 160,
        rows: 90,
    };
    let mut stage = Stage::new(
        canvas,
        &layout,
        BorderStyle::single(Rgb::new(90, 90, 110), Rgb::new(0, 0, 0)),
    )?;

    {
        let mut view = stage.pane_mut(PaneId::new(0)).expect("left pane");
        view.fill(Cell::new(Rgb::BLACK, Rgb::new(8, 8, 12), Some(' ')));
        let x = view.width().saturating_sub(frame.width()) / 2;
        let y = view.height().saturating_sub(frame.height()) / 2;
        let _ = view.blit(&frame, x, y);
    }
    {
        let mut view = stage.pane_mut(PaneId::new(1)).expect("right pane");
        let background = Rgb::new(18, 18, 24);
        view.fill(Cell::new(Rgb::BLACK, background, Some(' ')));
        let style = Cell::new(Rgb::new(230, 230, 230), background, None);
        let text = format!(
            "ELYMS PRISM\nSTAGE / 2 PANES\n\nLEFT  unit playback\nRIGHT static text\n\nframe {frame_index}"
        );
        let _ = view.write_text(1, 1, &text, style);
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut adapter = AnsiAdapter::new(canvas);
    adapter.enter(&mut out)?;
    let presented = adapter.present(stage.canvas(), &mut out);
    out.flush()?;
    if presented.is_ok() {
        thread::sleep(Duration::from_millis(hold_ms));
    }
    let leave_result = adapter.leave(&mut out);
    out.flush()?;
    presented?;
    leave_result?;
    Ok(())
}
