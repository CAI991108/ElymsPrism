//! Play a two-column stage animation in a terminal.
//!
//! Usage: cargo run --example stage_play -- fixtures/bundle [unit_index] [seconds]
//!
//! The left pane loops the unit's frames at the bundle fps; the right pane is
//! static text. The example restores the alternate screen and cursor on exit.

use std::env;
use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::{Bundle, Grid, Unit};
use elymsprism::render::{Cell, Framebuffer, PlaybackState, Replayer, Rgb, Time};
use elymsprism::stage::{Axis, BorderStyle, Layout, PaneId, PaneSpec, Ratio, Stage};

const CANVAS: Grid = Grid {
    cols: 160,
    rows: 90,
};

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
    let mut stage = make_stage()?;
    paint_right_pane(&mut stage, unit_index, seconds);

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut adapter = AnsiAdapter::new(CANVAS);
    adapter.enter(&mut out)?;
    let played = play(&player, unit, &mut stage, &mut adapter, &mut out, seconds);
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

fn paint_right_pane(stage: &mut Stage, unit_index: usize, seconds: f64) {
    let mut view = stage.pane_mut(PaneId::new(1)).expect("right pane");
    let background = Rgb::new(18, 18, 24);
    view.fill(Cell::new(Rgb::BLACK, background, Some(' ')));
    let style = Cell::new(Rgb::new(230, 230, 230), background, None);
    let text = format!(
        "ELYMS PRISM\nSTAGE PLAY\n\nunit {unit_index}\n{seconds:.1}s loop\n\nleft: playback\nright: static text"
    );
    let _ = view.write_text(1, 1, &text, style);
}

fn play(
    player: &Replayer<'_>,
    unit: &Unit,
    stage: &mut Stage,
    adapter: &mut AnsiAdapter,
    out: &mut impl Write,
    seconds: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut source = Framebuffer::new(unit.grid);
    let frames = unit.frames.len() as u32;
    let frame_time = Duration::from_secs_f64(1.0 / unit.fps);
    let started = Instant::now();
    let mut frame_index = 0u32;

    while started.elapsed().as_secs_f64() < seconds {
        player.render_into(
            &PlaybackState::new(unit.slug.as_str(), frame_index),
            Time::from_seconds(started.elapsed().as_secs_f64()),
            &mut source,
        )?;

        {
            let mut view = stage.pane_mut(PaneId::new(0)).expect("left pane");
            let x = view.width().saturating_sub(source.width()) / 2;
            let y = view.height().saturating_sub(source.height()) / 2;
            view.blit(&source, x, y);
        }

        adapter.present(stage.canvas(), out)?;
        out.flush()?;
        frame_index = (frame_index + 1) % frames;
        thread::sleep(frame_time);
    }

    Ok(())
}
