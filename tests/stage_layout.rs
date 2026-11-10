//! Stage layout acceptance tests.
//!
//! The two-column test draws a real unit frame into the left pane and a
//! static text block into the right pane, then checks the composed canvas.

use std::path::{Path, PathBuf};

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::{Bundle, Grid};
use elymsprism::render::{Cell, Framebuffer, PlaybackState, Replayer, Rgb, Time};
use elymsprism::stage::{
    Axis, BorderStyle, Layout, LayoutError, PaneId, PaneSpec, Ratio, Rect, Stage,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn two_columns(ratio: f64, border: bool) -> Layout {
    let left = PaneSpec::new(PaneId::new(0), 1, 1);
    let right = PaneSpec::new(PaneId::new(1), 1, 1);
    Layout::split(
        Axis::Columns,
        Ratio::new(ratio).expect("valid ratio"),
        border,
        Layout::pane(left),
        Layout::pane(right),
    )
}

fn border_style() -> BorderStyle {
    BorderStyle::single(Rgb::new(80, 80, 90), Rgb::new(0, 0, 0))
}

fn text_style() -> Cell {
    Cell::new(Rgb::new(220, 220, 220), Rgb::new(20, 20, 20), None)
}

#[test]
fn two_column_stage_draws_playback_and_text_at_160x90() {
    let layout = two_columns(0.62, true);
    let canvas = Grid {
        cols: 160,
        rows: 90,
    };
    let mut stage = Stage::new(canvas, &layout, border_style()).expect("stage");

    let left = stage.pane_rect(PaneId::new(0)).expect("left pane");
    let right = stage.pane_rect(PaneId::new(1)).expect("right pane");
    assert!(left.width >= 1 && left.height >= 1);
    assert!(right.width >= 1 && right.height >= 1);
    assert_eq!(left.x + left.width + 1 + right.width, canvas.cols);
    assert_eq!(left.height, canvas.rows);
    assert_eq!(right.height, canvas.rows);
    assert_eq!(right.x, left.x + left.width + 1);

    let bundle = Bundle::load(fixture("bundle")).expect("fixture must parse");
    let unit = &bundle.units[0];
    let player = Replayer::new(&bundle);
    let frame = player
        .render(&PlaybackState::new(unit.slug.as_str(), 0), Time::ZERO)
        .expect("render frame");
    let frame_cells = (frame.width() * frame.height()) as usize;

    {
        let mut view = stage.pane_mut(PaneId::new(0)).expect("left view");
        view.fill(Cell::half_block(Rgb::new(5, 5, 5), Rgb::new(0, 0, 0)));
        assert_eq!(view.blit(&frame, 0, 0), frame_cells);
    }
    {
        let mut view = stage.pane_mut(PaneId::new(1)).expect("right view");
        view.fill(Cell::new(
            Rgb::new(10, 10, 10),
            Rgb::new(0, 0, 0),
            Some(' '),
        ));
        let written = view.write_text(1, 1, "STATUS\nREADY", text_style());
        assert_eq!(written, 11);
    }

    let border_x = left.x + left.width;
    assert_eq!(
        stage.canvas().get(border_x, 0).expect("border cell").glyph,
        Some('│')
    );

    for y in 0..frame.height() {
        for x in 0..frame.width() {
            assert_eq!(
                stage.canvas().get(left.x + x, left.y + y),
                frame.get(x, y),
                "left pane must contain the unit frame at {x},{y}"
            );
        }
    }

    assert_eq!(
        stage
            .canvas()
            .get(right.x + 1, right.y + 1)
            .expect("text cell")
            .glyph,
        Some('S')
    );
    assert_eq!(
        stage
            .canvas()
            .get(right.x + 1, right.y + 2)
            .expect("text cell")
            .glyph,
        Some('R')
    );
    assert_eq!(stage.canvas().grid(), canvas);

    let mut adapter = AnsiAdapter::new(canvas);
    let stats = adapter
        .encode(stage.canvas())
        .expect("encode composed stage");
    assert!(stats.bytes > 0);
}

#[test]
fn minimum_pane_width_is_one_cell() {
    let layout = two_columns(0.5, true);
    assert_eq!(
        layout.minimums().expect("minimums"),
        Grid { cols: 3, rows: 1 }
    );

    let stage = Stage::new(Grid { cols: 3, rows: 1 }, &layout, border_style())
        .expect("3x1 canvas fits two one-cell panes and a border");
    let left = stage.pane_rect(PaneId::new(0)).expect("left");
    let right = stage.pane_rect(PaneId::new(1)).expect("right");
    assert_eq!(left.width, 1);
    assert_eq!(left.height, 1);
    assert_eq!(right.width, 1);
    assert_eq!(right.height, 1);

    let error = Stage::new(Grid { cols: 2, rows: 1 }, &layout, border_style())
        .expect_err("2x1 cannot fit two panes plus a border");
    assert!(matches!(error, LayoutError::TooSmall { .. }));
}

#[test]
fn ratios_clamp_to_pane_minimums() {
    for (ratio, expected_left, expected_right) in [(0.0, 1, 8), (1.0, 8, 1)] {
        let layout = two_columns(ratio, true);
        let stage = Stage::new(Grid { cols: 10, rows: 1 }, &layout, border_style()).expect("stage");
        assert_eq!(
            stage.pane_rect(PaneId::new(0)).expect("left").width,
            expected_left
        );
        assert_eq!(
            stage.pane_rect(PaneId::new(1)).expect("right").width,
            expected_right
        );
    }
}

#[test]
fn nested_rows_and_columns_partition_without_overlap() {
    let left = Layout::pane(PaneSpec::new(PaneId::new(0), 1, 1));
    let top = Layout::pane(PaneSpec::new(PaneId::new(1), 1, 1));
    let bottom = Layout::pane(PaneSpec::new(PaneId::new(2), 1, 1));
    let right = Layout::split(Axis::Rows, Ratio::half(), true, top, bottom);
    let layout = Layout::split(
        Axis::Columns,
        Ratio::new(0.6).expect("ratio"),
        true,
        left,
        right,
    );
    let canvas = Grid {
        cols: 160,
        rows: 90,
    };
    let stage = Stage::new(canvas, &layout, border_style()).expect("nested stage");

    let panes: Vec<(PaneId, Rect)> = stage.panes().collect();
    assert_eq!(panes.len(), 3);
    for (_, rect) in &panes {
        assert!(rect.width >= 1 && rect.height >= 1);
        assert!(rect.right() <= canvas.cols);
        assert!(rect.bottom() <= canvas.rows);
    }
    for (index, (_, first)) in panes.iter().enumerate() {
        for (_, second) in panes.iter().skip(index + 1) {
            assert!(!first.overlaps(*second), "panes must not overlap");
        }
    }

    let left_rect = stage.pane_rect(PaneId::new(0)).expect("left");
    let top_rect = stage.pane_rect(PaneId::new(1)).expect("top");
    let bottom_rect = stage.pane_rect(PaneId::new(2)).expect("bottom");
    assert_eq!(top_rect.x, bottom_rect.x);
    assert_eq!(top_rect.width, bottom_rect.width);
    assert_eq!(top_rect.y + top_rect.height + 1, bottom_rect.y);
    assert_eq!(left_rect.x + left_rect.width + 1, top_rect.x);
    assert_eq!(
        stage
            .canvas()
            .get(left_rect.x + left_rect.width, 0)
            .expect("vertical border")
            .glyph,
        Some('│')
    );
    assert_eq!(
        stage
            .canvas()
            .get(top_rect.x, top_rect.y + top_rect.height)
            .expect("horizontal border")
            .glyph,
        Some('─')
    );
}

#[test]
fn large_canvas_layout_holds() {
    for canvas in [
        Grid {
            cols: 960,
            rows: 360,
        },
        Grid {
            cols: 1920,
            rows: 1080,
        },
    ] {
        let layout = two_columns(0.62, true);
        let mut stage = Stage::new(canvas, &layout, border_style()).expect("large stage");
        let left = stage.pane_rect(PaneId::new(0)).expect("left");
        let right = stage.pane_rect(PaneId::new(1)).expect("right");
        assert!(left.width >= 1 && right.width >= 1);
        assert_eq!(left.width + right.width + 1, canvas.cols);
        assert_eq!(left.height, canvas.rows);
        assert_eq!(right.height, canvas.rows);

        let cell = Cell::half_block(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6));
        {
            let mut view = stage.pane_mut(PaneId::new(1)).expect("right view");
            assert!(view.set(right.width - 1, right.height - 1, cell));
            assert!(!view.set(right.width, 0, cell));
        }
        assert_eq!(
            stage.canvas().get(canvas.cols - 1, canvas.rows - 1),
            Some(cell)
        );
    }
}

#[test]
fn duplicate_pane_ids_are_rejected() {
    let pane = PaneSpec::new(PaneId::new(0), 1, 1);
    let layout = Layout::split(
        Axis::Columns,
        Ratio::half(),
        true,
        Layout::pane(pane),
        Layout::pane(pane),
    );
    let error = Stage::new(Grid { cols: 10, rows: 3 }, &layout, border_style())
        .expect_err("duplicate pane must fail");
    assert!(matches!(error, LayoutError::DuplicatePane { pane } if pane == PaneId::new(0)));
}

#[test]
fn invalid_minimums_and_empty_canvases_are_rejected() {
    let zero_minimum = Layout::pane(PaneSpec::new(PaneId::new(0), 0, 1));
    let error = Stage::new(Grid { cols: 10, rows: 3 }, &zero_minimum, border_style())
        .expect_err("zero minimum must fail");
    assert!(matches!(error, LayoutError::InvalidPaneMinimum { .. }));

    let pane = Layout::pane(PaneSpec::new(PaneId::new(0), 1, 1));
    let error = Stage::new(Grid { cols: 0, rows: 3 }, &pane, border_style())
        .expect_err("empty canvas must fail");
    assert_eq!(error, LayoutError::EmptyCanvas);
}

#[test]
fn pane_view_clips_writes_to_its_rect() {
    let layout = two_columns(0.5, true);
    let mut stage = Stage::new(Grid { cols: 10, rows: 4 }, &layout, border_style()).expect("stage");
    let rect = stage.pane_rect(PaneId::new(0)).expect("left");
    let cell = Cell::half_block(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6));

    {
        let mut view = stage.pane_mut(PaneId::new(0)).expect("view");
        assert_eq!(view.width(), rect.width);
        assert_eq!(view.height(), rect.height);
        assert_eq!(
            view.grid(),
            Grid {
                cols: rect.width,
                rows: rect.height
            }
        );
        assert!(view.set(0, 0, cell));
        assert!(!view.set(rect.width, 0, cell));
        assert!(!view.set(0, rect.height, cell));
        assert_eq!(view.get(0, 0), Some(cell));
        assert_eq!(view.get(rect.width, 0), None);

        view.fill(Cell::BLANK);
        let written = view.write_text(rect.width - 1, 0, "AB", text_style());
        assert_eq!(written, 1);

        let source = Framebuffer::new(Grid {
            cols: rect.width + 5,
            rows: rect.height + 5,
        });
        let copied = view.blit(&source, 0, 0);
        assert_eq!(copied, (rect.width * rect.height) as usize);
    }

    assert_eq!(stage.canvas().get(rect.x, rect.y), Some(Cell::BLANK));
}

#[test]
fn borderless_splits_still_reserve_the_gap() {
    let layout = two_columns(0.5, true);
    let stage = Stage::new(Grid { cols: 10, rows: 3 }, &layout, BorderStyle::None).expect("stage");
    let left = stage.pane_rect(PaneId::new(0)).expect("left");
    let right = stage.pane_rect(PaneId::new(1)).expect("right");
    assert_eq!(left.width + right.width + 1, 10);
    assert_eq!(
        stage
            .canvas()
            .get(left.x + left.width, 0)
            .expect("gap cell")
            .glyph,
        None
    );
}

#[test]
fn minimums_account_for_nested_borders() {
    let left = Layout::pane(PaneSpec::new(PaneId::new(0), 2, 1));
    let top = Layout::pane(PaneSpec::new(PaneId::new(1), 1, 2));
    let bottom = Layout::pane(PaneSpec::new(PaneId::new(2), 1, 2));
    let right = Layout::split(Axis::Rows, Ratio::half(), true, top, bottom);
    let layout = Layout::split(
        Axis::Columns,
        Ratio::new(0.5).expect("ratio"),
        true,
        left,
        right,
    );
    assert_eq!(
        layout.minimums().expect("minimums"),
        Grid { cols: 4, rows: 5 }
    );
}
