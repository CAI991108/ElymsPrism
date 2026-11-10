//! Synthetic 160x90 stage animation: patterned pane plus moving blocks.
//!
//! Usage: cargo run --example stage_demo -- [seconds]
//!
//! This example uses no bundle content. It exercises the stage, the cell
//! framebuffer, and the ANSI adapter at full L1 size.

use std::env;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::Grid;
use elymsprism::render::{Cell, Rgb};
use elymsprism::stage::{Axis, BorderStyle, Layout, PaneId, PaneSpec, PaneView, Ratio, Stage};

const CANVAS: Grid = Grid {
    cols: 160,
    rows: 90,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds = env::args()
        .nth(1)
        .map(|value| value.parse::<f64>())
        .transpose()?
        .unwrap_or(10.0);

    let mut stage = make_stage()?;
    paint_right_pane(&mut stage);

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut adapter = AnsiAdapter::new(CANVAS);
    adapter.enter(&mut out)?;
    let played = animate(&mut stage, &mut adapter, &mut out, seconds);
    let left = adapter.leave(&mut out);
    out.flush()?;
    played?;
    left?;
    Ok(())
}

fn make_stage() -> Result<Stage, Box<dyn std::error::Error>> {
    let left = PaneSpec::new(PaneId::new(0), 1, 1);
    let right = PaneSpec::new(PaneId::new(1), 1, 1);
    let layout = Layout::split(
        Axis::Columns,
        Ratio::new(0.62)?,
        true,
        Layout::pane(left),
        Layout::pane(right),
    );
    Ok(Stage::new(
        CANVAS,
        &layout,
        BorderStyle::single(Rgb::new(90, 90, 110), Rgb::new(0, 0, 0)),
    )?)
}

fn paint_right_pane(stage: &mut Stage) {
    let mut view = stage.pane_mut(PaneId::new(1)).expect("right pane");
    let background = Rgb::new(18, 18, 24);
    view.fill(Cell::new(Rgb::BLACK, background, Some(' ')));
    let style = Cell::new(Rgb::new(230, 230, 230), background, None);
    let text = "ELYMS PRISM\nSYNTHETIC STAGE\n\n160x90 cells\nmoving blocks\n\nno bundle content";
    let _ = view.write_text(1, 1, text, style);
}

fn paint_background(view: &mut PaneView<'_>) {
    let bands = [
        Rgb::new(16, 20, 32),
        Rgb::new(22, 28, 44),
        Rgb::new(28, 34, 52),
    ];
    let lower = Rgb::new(4, 6, 10);
    for y in 0..view.height() {
        for x in 0..view.width() {
            let band = ((x / 12 + y / 8) % 3) as usize;
            let _ = view.set(x, y, Cell::half_block(bands[band], lower));
        }
    }
}

fn paint_block(view: &mut PaneView<'_>, x: u32, y: u32, tick: u32) {
    let fg = Rgb::new(240, (40 + tick.wrapping_mul(7) % 200) as u8, 80);
    let bg = Rgb::new(80, 20, (40 + tick.wrapping_mul(5) % 200) as u8);
    for dy in 0..12 {
        for dx in 0..20 {
            let _ = view.set(x + dx, y + dy, Cell::half_block(fg, bg));
        }
    }
}

fn animate(
    stage: &mut Stage,
    adapter: &mut AnsiAdapter,
    out: &mut impl Write,
    seconds: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let mut tick = 0u32;
    while started.elapsed().as_secs_f64() < seconds {
        {
            let mut view = stage.pane_mut(PaneId::new(0)).expect("left pane");
            paint_background(&mut view);
            let max_x = view.width().saturating_sub(20);
            let span = max_x.saturating_mul(2).max(1);
            let phase = tick.wrapping_mul(3) % span;
            let x = if phase <= max_x { phase } else { span - phase };
            paint_block(&mut view, x, 18, tick);
            paint_block(&mut view, max_x.saturating_sub(x), 58, tick.wrapping_add(7));
        }

        adapter.present(stage.canvas(), out)?;
        out.flush()?;
        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}
