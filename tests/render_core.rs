//! Render-core acceptance tests.
//!
//! These tests deliberately use only the library: no terminal, no process
//! spawning, no clock. The fixture is the synthetic three-frame bundle from
//! fixtures/bundle.

use std::path::{Path, PathBuf};

use elymsprism::bundle::{Bundle, Grid, Transparency};
use elymsprism::render::{
    Cell, Framebuffer, Layer, PlaybackState, ReplayError, Replayer, Rgb, Time,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn demo() -> Bundle {
    Bundle::load(fixture("bundle")).expect("fixtures/bundle must parse")
}

#[test]
fn first_frame_reconstructs_0001_byte_for_byte_and_cell_for_cell() {
    let bundle = demo();
    let player = Replayer::new(&bundle);
    let unit = &bundle.units[0];
    let frame = &unit.frames[0];
    let state = PlaybackState::new(&unit.slug, 0);
    let framebuffer = player.render(&state, Time::ZERO).expect("render frame 0");

    assert_eq!(framebuffer.grid(), unit.grid);
    assert_eq!(
        framebuffer.expand_rgb(),
        frame.rgb,
        "frame 0001 must reconstruct byte for byte"
    );

    let width = frame.width as usize;
    for y in 0..unit.grid.rows {
        for x in 0..unit.grid.cols {
            let cell = framebuffer.get(x, y).expect("cell in bounds");
            let top = (((y as usize) * 2) * width + x as usize) * 3;
            let bottom = (((y as usize) * 2 + 1) * width + x as usize) * 3;
            let top_pixel = Rgb::new(frame.rgb[top], frame.rgb[top + 1], frame.rgb[top + 2]);
            let bottom_pixel = Rgb::new(
                frame.rgb[bottom],
                frame.rgb[bottom + 1],
                frame.rgb[bottom + 2],
            );
            assert_eq!(cell, Cell::half_block(top_pixel, bottom_pixel));
        }
    }
}

#[test]
fn all_three_fixture_frames_reconstruct_byte_for_byte() {
    let bundle = demo();
    let player = Replayer::new(&bundle);
    let unit = &bundle.units[0];
    assert_eq!(unit.frames.len(), 3);

    for (index, frame) in unit.frames.iter().enumerate() {
        let state = PlaybackState::new(&unit.slug, index as u32);
        let time = Time::from_seconds(index as f64 / unit.fps);
        let framebuffer = player.render(&state, time).expect("render fixture frame");
        assert_eq!(
            framebuffer.expand_rgb(),
            frame.rgb,
            "frame {} must match its PPM raster",
            frame.name
        );
    }
}

#[test]
fn keyed_fixture_marks_exact_key_pixels_transparent() {
    let bundle = Bundle::load(fixture("bundle-key")).expect("fixtures/bundle-key must parse");
    let player = Replayer::new(&bundle);
    let key = Rgb::new(255, 0, 255);

    let keyed = &bundle.units[0];
    assert_eq!(keyed.transparency, Transparency::Key { color: key });
    for (index, frame) in keyed.frames.iter().enumerate() {
        let framebuffer = player
            .render(
                &PlaybackState::new(keyed.slug.as_str(), index as u32),
                Time::ZERO,
            )
            .expect("render keyed frame");
        assert_eq!(
            framebuffer.expand_rgb(),
            frame.rgb,
            "{} must still reconstruct its source raster",
            frame.name
        );

        let width = frame.width as usize;
        for y in 0..keyed.grid.rows {
            for x in 0..keyed.grid.cols {
                let cell = framebuffer.get(x, y).expect("cell in bounds");
                let top = (((y as usize) * 2) * width + x as usize) * 3;
                let bottom = (((y as usize) * 2 + 1) * width + x as usize) * 3;
                let top = Rgb::new(frame.rgb[top], frame.rgb[top + 1], frame.rgb[top + 2]);
                let bottom = Rgb::new(
                    frame.rgb[bottom],
                    frame.rgb[bottom + 1],
                    frame.rgb[bottom + 2],
                );
                assert_eq!(cell.fg, top);
                assert_eq!(cell.bg, bottom);
                assert_eq!(cell.top_transparent, top == key);
                assert_eq!(cell.bottom_transparent, bottom == key);
            }
        }
    }

    let solid = &bundle.units[1];
    assert_eq!(solid.transparency, Transparency::None);
    for (index, _frame) in solid.frames.iter().enumerate() {
        let framebuffer = player
            .render(
                &PlaybackState::new(solid.slug.as_str(), index as u32),
                Time::ZERO,
            )
            .expect("render solid frame");
        assert!(
            framebuffer
                .cells()
                .iter()
                .all(|cell| !cell.top_transparent && !cell.bottom_transparent),
            "mode none must leave every pixel opaque"
        );
    }
}

#[test]
fn same_state_and_time_produce_identical_bytes() {
    let bundle = demo();
    let player = Replayer::new(&bundle);
    let state = PlaybackState::new("demo", 1);
    let time = Time::from_seconds(0.125);

    let first = player.render(&state, time).expect("first render");
    let second = player.render(&state, time).expect("second render");
    assert_eq!(first, second);
    assert_eq!(first.cells(), second.cells());
    assert_eq!(first.expand_rgb(), second.expand_rgb());

    let reloaded = demo();
    let third = Replayer::new(&reloaded)
        .render(&state, time)
        .expect("render from reloaded bundle");
    assert_eq!(first, third);
}

#[test]
fn render_into_reuses_the_callers_framebuffer() {
    let bundle = demo();
    let player = Replayer::new(&bundle);
    let unit = &bundle.units[0];
    let mut framebuffer = Framebuffer::new(unit.grid);
    let address = framebuffer.cells().as_ptr();

    for (index, frame) in unit.frames.iter().enumerate() {
        let state = PlaybackState::new(&unit.slug, index as u32);
        player
            .render_into(&state, Time::ZERO, &mut framebuffer)
            .expect("render_into fixture frame");
        assert_eq!(framebuffer.expand_rgb(), frame.rgb);
        assert_eq!(
            framebuffer.cells().as_ptr(),
            address,
            "render_into must not reallocate the framebuffer"
        );
    }
}

#[test]
fn later_layers_cover_earlier_layers_and_transparent_cells_show_through() {
    let grid = Grid { cols: 2, rows: 1 };
    let mut framebuffer = Framebuffer::new(grid);
    framebuffer.fill(Cell::new(Rgb::new(1, 1, 1), Rgb::new(2, 2, 2), None));

    let mut back = Layer::new(grid);
    assert!(back.set(
        0,
        0,
        Cell::half_block(Rgb::new(10, 0, 0), Rgb::new(20, 0, 0))
    ));
    assert!(back.set(
        1,
        0,
        Cell::half_block(Rgb::new(30, 0, 0), Rgb::new(40, 0, 0))
    ));

    let mut front = Layer::new(grid);
    assert!(front.set(
        1,
        0,
        Cell::half_block(Rgb::new(50, 0, 0), Rgb::new(60, 0, 0))
    ));

    framebuffer.paint(&back).expect("paint back layer");
    framebuffer.paint(&front).expect("paint front layer");

    assert_eq!(
        framebuffer.get(0, 0),
        Some(Cell::half_block(Rgb::new(10, 0, 0), Rgb::new(20, 0, 0))),
        "transparent front cell leaves the back layer visible"
    );
    assert_eq!(
        framebuffer.get(1, 0),
        Some(Cell::half_block(Rgb::new(50, 0, 0), Rgb::new(60, 0, 0))),
        "the later layer covers the earlier one"
    );
}

#[test]
fn grid_mismatch_is_an_error() {
    let grid = Grid { cols: 2, rows: 1 };
    let mut framebuffer = Framebuffer::new(grid);
    let layer = Layer::new(Grid { cols: 1, rows: 1 });
    let error = framebuffer.paint(&layer).expect_err("mismatch must fail");
    assert_eq!(error.expected, grid);
    assert_eq!(error.actual, Grid { cols: 1, rows: 1 });

    let bundle = demo();
    let player = Replayer::new(&bundle);
    let mut wrong = Framebuffer::new(Grid { cols: 1, rows: 1 });
    let error = player
        .render_into(&PlaybackState::new("demo", 0), Time::ZERO, &mut wrong)
        .expect_err("grid mismatch must fail");
    assert!(matches!(error, ReplayError::GridMismatch(_)));
}

#[test]
fn unknown_unit_and_out_of_range_frame_are_explicit() {
    let bundle = demo();
    let player = Replayer::new(&bundle);

    let error = player
        .render(&PlaybackState::new("missing", 0), Time::ZERO)
        .expect_err("unknown unit must fail");
    assert_eq!(
        error,
        ReplayError::UnknownUnit {
            slug: "missing".to_owned()
        }
    );

    let error = player
        .render(&PlaybackState::new("demo", 3), Time::ZERO)
        .expect_err("out-of-range frame must fail");
    assert_eq!(
        error,
        ReplayError::FrameOutOfRange {
            slug: "demo".to_owned(),
            frame: 3,
            frames: 3
        }
    );
}

#[test]
fn a_hand_built_frame_with_a_bad_raster_is_rejected() {
    let mut bundle = demo();
    bundle.units[0].frames[0].rgb.pop();
    let player = Replayer::new(&bundle);
    let error = player
        .render(&PlaybackState::new("demo", 0), Time::ZERO)
        .expect_err("bad raster must fail");
    assert!(matches!(error, ReplayError::InvalidFrame { .. }));
}

#[test]
fn drawing_outside_the_grid_fails_without_panicking() {
    let grid = Grid { cols: 1, rows: 1 };
    let mut framebuffer = Framebuffer::new(grid);
    let cell = Cell::half_block(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6));

    assert!(!framebuffer.set(1, 0, cell));
    assert_eq!(framebuffer.get(1, 0), None);
    assert!(framebuffer.set(0, 0, cell));
    assert_eq!(framebuffer.get(0, 0), Some(cell));

    let mut layer = Layer::new(grid);
    assert!(!layer.set(0, 1, cell));
    assert!(layer.set(0, 0, cell));
    assert_eq!(layer.get(0, 0), Some(cell));
    assert!(layer.clear(0, 0));
    assert_eq!(layer.get(0, 0), None);
}

#[test]
fn render_core_imports_no_terminal_clock_or_filesystem_modules() {
    let sources = [
        include_str!("../src/render/mod.rs"),
        include_str!("../src/render/framebuffer.rs"),
        include_str!("../src/render/replay.rs"),
    ];
    let forbidden = [
        "std::io",
        "std::os",
        "std::time",
        "std::fs",
        "std::env",
        "std::process",
        "std::net",
        "std::thread",
    ];

    for source in sources {
        for line in source.lines() {
            let line = line.trim();
            if !line.starts_with("use ") {
                continue;
            }
            for needle in forbidden {
                assert!(
                    !line.contains(needle),
                    "render core must not import {needle}: {line}"
                );
            }
        }
    }
}
