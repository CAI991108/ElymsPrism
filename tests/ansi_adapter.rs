//! ANSI adapter acceptance tests.
//!
//! The decoder below understands only the subset the adapter emits: CSI CUP,
//! true-colour SGR, U+2580 or a space, and the private sync markers. It is
//! deliberately strict so an unknown escape sequence fails the test instead of
//! being silently ignored.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use elymsprism::adapter::{AnsiAdapter, AnsiError, FrameStats};
use elymsprism::bundle::{Bundle, Grid, Transparency};
use elymsprism::render::{Cell, Framebuffer, PlaybackState, Replayer, Rgb, Time};
use sha2::{Digest, Sha256};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn demo() -> Bundle {
    Bundle::load(fixture("bundle")).expect("fixtures/bundle must parse")
}

#[derive(Default)]
struct CountingWriter {
    bytes: Vec<u8>,
    writes: usize,
}

impl Write for CountingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("intentional write failure"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One decoded cell. `None` means "terminal default": a transparent pixel
/// has no emitted RGB, and a fully transparent background is SGR 49, not a
/// colour the adapter guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DecodedCell {
    fg: Option<Rgb>,
    bg: Option<Rgb>,
    glyph: char,
}

struct Screen {
    cols: usize,
    rows: usize,
    cells: Vec<DecodedCell>,
    cursor_x: usize,
    cursor_y: usize,
    fg: Option<Rgb>,
    bg: Option<Rgb>,
}

impl Screen {
    fn new(grid: Grid) -> Self {
        Self {
            cols: grid.cols as usize,
            rows: grid.rows as usize,
            cells: vec![
                DecodedCell {
                    fg: None,
                    bg: None,
                    glyph: ' ',
                };
                grid.cols as usize * grid.rows as usize
            ],
            cursor_x: 0,
            cursor_y: 0,
            fg: None,
            bg: None,
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == 0x1b {
                index = self.feed_escape(bytes, index);
            } else {
                index = self.feed_char(bytes, index);
            }
        }
    }

    fn feed_escape(&mut self, bytes: &[u8], start: usize) -> usize {
        assert_eq!(bytes.get(start + 1), Some(&b'['), "expected CSI");
        let mut end = start + 2;
        while end < bytes.len() && !(0x40..=0x7e).contains(&bytes[end]) {
            end += 1;
        }
        assert!(end < bytes.len(), "truncated CSI");
        let params = &bytes[start + 2..end];
        match bytes[end] {
            b'H' => {
                let (row, column) = parse_cup(params);
                self.cursor_y = row - 1;
                self.cursor_x = column - 1;
            }
            b'm' => self.apply_sgr(params),
            b'h' | b'l' => {
                assert_eq!(
                    params, b"?2026",
                    "only the synchronized-update mode belongs to a frame"
                );
            }
            final_byte => panic!("unexpected CSI final byte: {}", final_byte as char),
        }
        end + 1
    }

    fn apply_sgr(&mut self, params: &[u8]) {
        let text = std::str::from_utf8(params).expect("SGR is ASCII");
        let mut values = text
            .split(';')
            .map(|value| value.parse::<u32>().expect("SGR number"));
        while let Some(value) = values.next() {
            match value {
                0 => {
                    self.fg = None;
                    self.bg = None;
                }
                39 => self.fg = None,
                49 => self.bg = None,
                38 => {
                    assert_eq!(values.next(), Some(2), "only true-colour fg");
                    let red = values.next().expect("red") as u8;
                    let green = values.next().expect("green") as u8;
                    let blue = values.next().expect("blue") as u8;
                    self.fg = Some(Rgb::new(red, green, blue));
                }
                48 => {
                    assert_eq!(values.next(), Some(2), "only true-colour bg");
                    let red = values.next().expect("red") as u8;
                    let green = values.next().expect("green") as u8;
                    let blue = values.next().expect("blue") as u8;
                    self.bg = Some(Rgb::new(red, green, blue));
                }
                _ => {}
            }
        }
    }

    fn feed_char(&mut self, bytes: &[u8], start: usize) -> usize {
        let length = utf8_len(bytes[start]);
        let text = std::str::from_utf8(&bytes[start..start + length]).expect("valid UTF-8");
        let glyph = text.chars().next().expect("one character");
        if glyph != ' ' {
            assert!(
                self.fg.is_some(),
                "a visible glyph must follow a foreground SGR"
            );
        }
        assert!(self.cursor_y < self.rows, "cursor row out of range");
        assert!(self.cursor_x < self.cols, "cursor column out of range");
        let index = self.cursor_y * self.cols + self.cursor_x;
        self.cells[index] = DecodedCell {
            fg: self.fg,
            bg: self.bg,
            glyph,
        };
        self.cursor_x += 1;
        if self.cursor_x == self.cols {
            self.cursor_x = 0;
            self.cursor_y += 1;
        }
        start + length
    }

    /// Rebuild RGB for an all-opaque frame. Transparent cells are intentionally
    /// not reconstructable here: their pixels have no emitted RGB.
    fn expand_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cells.len() * 6);
        for row in self.cells.chunks_exact(self.cols) {
            for cell in row {
                out.extend_from_slice(
                    &cell
                        .fg
                        .expect("opaque frame must emit a foreground colour")
                        .bytes(),
                );
            }
            for cell in row {
                out.extend_from_slice(
                    &cell
                        .bg
                        .expect("opaque frame must emit a background colour")
                        .bytes(),
                );
            }
        }
        out
    }
}

fn utf8_len(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte & 0xe0 == 0xc0 {
        2
    } else if byte & 0xf0 == 0xe0 {
        3
    } else if byte & 0xf8 == 0xf0 {
        4
    } else {
        panic!("invalid UTF-8 lead byte");
    }
}

fn parse_cup(params: &[u8]) -> (usize, usize) {
    let text = std::str::from_utf8(params).expect("CUP is ASCII");
    let mut values = text.split(';');
    let row = values.next().unwrap_or("1").parse::<usize>().expect("row");
    let column = values
        .next()
        .unwrap_or("1")
        .parse::<usize>()
        .expect("column");
    assert!(row >= 1 && column >= 1, "CUP is 1-based");
    (row, column)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn count_subslice(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

fn ppm(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = format!("P6\n{} {}\n255\n", width, height).into_bytes();
    out.extend_from_slice(rgb);
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest.iter() {
        out.push_str(&format!("{:02x}", *byte));
    }
    out
}

/// Encode every frame of one unit through a single stateful adapter and return
/// the SHA-256 plus length of the concatenated stream.
fn encoded_stream_sha256(bundle: &Bundle, unit_index: usize) -> (String, usize) {
    let unit = &bundle.units[unit_index];
    let player = Replayer::new(bundle);
    let mut adapter = AnsiAdapter::new(unit.grid);
    let mut stream = Vec::new();
    for index in 0..unit.frames.len() {
        let frame = player
            .render(
                &PlaybackState::new(unit.slug.as_str(), index as u32),
                Time::ZERO,
            )
            .expect("render fixture frame");
        adapter.encode(&frame).expect("encode fixture frame");
        stream.extend_from_slice(adapter.bytes());
    }
    (sha256_hex(&stream), stream.len())
}

fn rect(frame: &mut Framebuffer, x: u32, y: u32, width: u32, height: u32, fg: Rgb, bg: Rgb) {
    for row in y..y + height {
        for column in x..x + width {
            assert!(frame.set(column, row, Cell::half_block(fg, bg)));
        }
    }
}

fn stage() -> Framebuffer {
    let grid = Grid {
        cols: 160,
        rows: 90,
    };
    let mut frame = Framebuffer::new(grid);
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

fn assert_opaque_screen_matches(screen: &Screen, frame: &Framebuffer) {
    for (decoded, source) in screen.cells.iter().zip(frame.cells()) {
        assert!(!source.top_transparent && !source.bottom_transparent);
        assert_eq!(decoded.fg, Some(source.fg));
        assert_eq!(decoded.bg, Some(source.bg));
        let glyph = if source.fg == source.bg {
            ' '
        } else {
            source.glyph.unwrap_or(Cell::HALF_BLOCK)
        };
        assert_eq!(decoded.glyph, glyph);
    }
}

#[test]
fn fixture_frames_decode_to_the_same_ppm_sha256() {
    let bundle = demo();
    let unit = &bundle.units[0];
    let player = Replayer::new(&bundle);
    let mut adapter = AnsiAdapter::new(unit.grid);
    let mut screen = Screen::new(unit.grid);
    let mut writer = CountingWriter::default();

    for (index, frame) in unit.frames.iter().enumerate() {
        let framebuffer = player
            .render(
                &PlaybackState::new(unit.slug.as_str(), index as u32),
                Time::ZERO,
            )
            .expect("render fixture frame");
        let start = writer.bytes.len();
        let writes_before = writer.writes;
        let stats = adapter
            .present(&framebuffer, &mut writer)
            .expect("present fixture frame");
        assert_eq!(writer.writes, writes_before + 1, "one write per frame");
        assert_eq!(stats.bytes, writer.bytes.len() - start);
        screen.feed(&writer.bytes[start..]);

        for (decoded, source) in screen.cells.iter().zip(framebuffer.cells()) {
            assert!(
                !source.top_transparent && !source.bottom_transparent,
                "v2 fixture must stay opaque"
            );
            assert_eq!(
                decoded.fg,
                Some(source.fg),
                "fg mismatch for {}",
                frame.name
            );
            assert_eq!(
                decoded.bg,
                Some(source.bg),
                "bg mismatch for {}",
                frame.name
            );
            if source.fg != source.bg {
                assert_eq!(
                    decoded.glyph,
                    source.glyph.unwrap_or(Cell::HALF_BLOCK),
                    "two-tone glyph mismatch for {}",
                    frame.name
                );
            }
        }
        let decoded = screen.expand_rgb();
        assert_eq!(
            decoded, frame.rgb,
            "decoded raster mismatch for {}",
            frame.name
        );
        let rebuilt = ppm(frame.width, frame.height, &decoded);
        assert_eq!(
            sha256_hex(&rebuilt),
            frame.sha256,
            "rebuilt PPM sha256 mismatch for {}",
            frame.name
        );
    }
}

#[test]
fn uniform_cells_use_spaces_for_terminal_alpha() {
    let grid = Grid { cols: 4, rows: 1 };
    let background = Rgb::new(30, 30, 46);
    let mut frame = Framebuffer::new(grid);
    for x in 0..4 {
        assert!(frame.set(x, 0, Cell::half_block(background, background)));
    }

    let mut adapter = AnsiAdapter::new(grid);
    let stats = adapter.encode(&frame).expect("encode uniform cells");
    assert_eq!(stats.dirty_cells, 4);
    assert_eq!(
        count_subslice(adapter.bytes(), "▀".as_bytes()),
        0,
        "uniform cells must not paint an opaque half-block"
    );

    let mut screen = Screen::new(grid);
    screen.feed(adapter.bytes());
    assert_eq!(screen.expand_rgb(), frame.expand_rgb());
    assert!(
        screen.cells.iter().all(|cell| cell.glyph == ' '
            && cell.fg == Some(background)
            && cell.bg == Some(background)),
        "uniform cells should decode as coloured spaces"
    );
}

#[test]
fn content_like_160x90_full_frame_is_under_256_kib() {
    let frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let stats = adapter.encode(&frame).expect("encode 160x90 frame");

    assert!(
        stats.bytes < 256 * 1024,
        "160x90 full frame was {} bytes",
        stats.bytes
    );
    assert_eq!(stats.dirty_cells, 160 * 90);
    assert!(stats.runs < 160 * 90, "run-length must merge cells");

    let mut screen = Screen::new(frame.grid());
    screen.feed(adapter.bytes());
    assert_opaque_screen_matches(&screen, &frame);
    assert_eq!(
        count_subslice(adapter.bytes(), "▀".as_bytes()),
        160 * 90,
        "every cell must use the half-block glyph"
    );
    assert_eq!(screen.expand_rgb(), frame.expand_rgb());
}

#[test]
fn a_dirty_frame_repaints_only_changed_cells() {
    let mut frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let mut screen = Screen::new(frame.grid());
    let full = adapter.encode(&frame).expect("full frame");
    screen.feed(adapter.bytes());

    rect(
        &mut frame,
        5,
        5,
        5,
        5,
        Rgb::new(255, 30, 30),
        Rgb::new(90, 0, 0),
    );
    let dirty = adapter.encode(&frame).expect("dirty frame");

    assert_eq!(dirty.dirty_cells, 25);
    assert!(
        dirty.runs <= 5,
        "expected one run per row, got {}",
        dirty.runs
    );
    assert!(
        dirty.bytes < 2 * 1024,
        "dirty frame was {} bytes",
        dirty.bytes
    );
    assert!(dirty.bytes < full.bytes);

    screen.feed(adapter.bytes());
    assert_opaque_screen_matches(&screen, &frame);
    assert_eq!(screen.expand_rgb(), frame.expand_rgb());
}

#[test]
fn steady_state_160x90_dirty_frame_is_under_100_kib() {
    let mut frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let mut screen = Screen::new(frame.grid());
    let full = adapter.encode(&frame).expect("full frame");
    screen.feed(adapter.bytes());

    rect(
        &mut frame,
        20,
        20,
        80,
        45,
        Rgb::new(250, 40, 40),
        Rgb::new(100, 0, 0),
    );
    let dirty = adapter.encode(&frame).expect("steady dirty frame");

    assert_eq!(dirty.dirty_cells, 80 * 45);
    assert!(
        dirty.runs <= 45,
        "expected one run per row, got {}",
        dirty.runs
    );
    assert!(
        dirty.bytes < 100 * 1024,
        "steady dirty frame was {} bytes",
        dirty.bytes
    );
    assert!(dirty.bytes < full.bytes);

    screen.feed(adapter.bytes());
    assert_opaque_screen_matches(&screen, &frame);
    assert_eq!(screen.expand_rgb(), frame.expand_rgb());
}

#[test]
fn an_identical_frame_is_a_no_op_update() {
    let frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let first = adapter.encode(&frame).expect("first frame");
    let second = adapter.encode(&frame).expect("second frame");

    assert_eq!(second.dirty_cells, 0);
    assert_eq!(second.runs, 0);
    assert_eq!(second.bytes, 16, "only the two sync markers");
    assert!(first.bytes > second.bytes);
    assert_eq!(adapter.bytes().len(), 16);
}

#[test]
fn a_none_glyph_falls_back_to_the_half_block() {
    let grid = Grid { cols: 1, rows: 1 };
    let mut frame = Framebuffer::new(grid);
    assert!(frame.set(0, 0, Cell::new(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6), None)));
    let mut adapter = AnsiAdapter::new(grid);
    let stats = adapter.encode(&frame).expect("encode");
    assert_eq!(stats.dirty_cells, 1);
    assert_eq!(count_subslice(adapter.bytes(), "▀".as_bytes()), 1);

    let mut screen = Screen::new(grid);
    screen.feed(adapter.bytes());
    assert_eq!(screen.cells[0].glyph, Cell::HALF_BLOCK);
    assert_eq!(screen.cells[0].fg, Some(Rgb::new(1, 2, 3)));
    assert_eq!(screen.cells[0].bg, Some(Rgb::new(4, 5, 6)));
}

#[test]
fn adjacent_same_style_cells_share_one_sgr() {
    let grid = Grid { cols: 4, rows: 1 };
    let mut frame = Framebuffer::new(grid);
    let cell = Cell::half_block(Rgb::new(10, 20, 30), Rgb::new(40, 50, 60));
    for x in 0..4 {
        assert!(frame.set(x, 0, cell));
    }

    let mut adapter = AnsiAdapter::new(grid);
    let stats = adapter.encode(&frame).expect("encode run");
    assert_eq!(stats.runs, 1);
    assert_eq!(stats.dirty_cells, 4);
    assert_eq!(count_subslice(adapter.bytes(), b"38;2;"), 1);
    assert_eq!(count_subslice(adapter.bytes(), "▀".as_bytes()), 4);
    assert!(stats.bytes < 80, "run frame was {} bytes", stats.bytes);
}

#[test]
fn enter_and_leave_manage_fullscreen_and_cursor_once() {
    let grid = Grid { cols: 1, rows: 1 };
    let mut frame = Framebuffer::new(grid);
    assert!(frame.set(0, 0, Cell::half_block(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6))));
    let mut adapter = AnsiAdapter::new(grid);
    let mut writer = CountingWriter::default();

    adapter.enter(&mut writer).expect("enter");
    assert_eq!(writer.writes, 1);
    assert!(adapter.is_entered());
    assert!(contains(&writer.bytes, b"\x1b[?1049h"));
    assert!(contains(&writer.bytes, b"\x1b[?25l"));
    assert!(!contains(&writer.bytes, b"\x1b[?25h"));

    adapter.enter(&mut writer).expect("enter again");
    assert_eq!(writer.writes, 1, "enter is idempotent");

    let start = writer.bytes.len();
    let writes_before = writer.writes;
    adapter
        .present(&frame, &mut writer)
        .expect("present one frame");
    let frame_bytes = &writer.bytes[start..];
    assert_eq!(writer.writes, writes_before + 1, "one write per frame");
    assert!(frame_bytes.starts_with(b"\x1b[?2026h"));
    assert!(frame_bytes.ends_with(b"\x1b[?2026l"));
    assert!(!contains(frame_bytes, b"\x1b[?25l"));
    assert!(!contains(frame_bytes, b"\x1b[?25h"));

    adapter.leave(&mut writer).expect("leave");
    assert_eq!(writer.writes, 3);
    assert!(!adapter.is_entered());
    assert!(contains(&writer.bytes, b"\x1b[0m"));
    assert!(contains(&writer.bytes, b"\x1b[?25h"));
    assert!(contains(&writer.bytes, b"\x1b[?1049l"));

    adapter.leave(&mut writer).expect("leave again");
    assert_eq!(writer.writes, 3, "leave is idempotent");

    adapter.enter(&mut writer).expect("re-enter");
    let stats = adapter.encode(&frame).expect("encode after re-enter");
    assert_eq!(stats.dirty_cells, 1, "re-enter forces a full repaint");
}

#[test]
fn frame_bytes_use_only_truecolor_sgr_and_half_blocks() {
    let frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    adapter.encode(&frame).expect("encode");
    let bytes = adapter.bytes();

    std::str::from_utf8(bytes).expect("ANSI stream must stay valid UTF-8");
    for forbidden in [
        b"\x1bP".as_slice(),
        b"\x1b_G".as_slice(),
        b"\x1b]".as_slice(),
    ] {
        assert!(
            !contains(bytes, forbidden),
            "image or OSC protocol leaked: {:?}",
            forbidden
        );
    }
    for &byte in bytes {
        if byte == 0x1b {
            continue;
        }
        assert!(
            !byte.is_ascii_control(),
            "unexpected control byte {byte:#04x}"
        );
    }
}

#[test]
fn grid_mismatch_is_rejected_without_writing() {
    let mut adapter = AnsiAdapter::new(Grid { cols: 2, rows: 1 });
    let frame = Framebuffer::new(Grid { cols: 1, rows: 1 });
    let mut writer = CountingWriter::default();
    let error = adapter
        .present(&frame, &mut writer)
        .expect_err("grid mismatch must fail");
    assert!(matches!(error, AnsiError::GridMismatch(_)));
    assert_eq!(writer.writes, 0);
    assert!(writer.bytes.is_empty());
}

#[test]
fn control_glyph_is_rejected_without_writing() {
    let grid = Grid { cols: 1, rows: 1 };
    let mut frame = Framebuffer::new(grid);
    assert!(frame.set(
        0,
        0,
        Cell::new(Rgb::new(1, 2, 3), Rgb::new(4, 5, 6), Some('\x1b'))
    ));
    let mut adapter = AnsiAdapter::new(grid);
    let mut writer = CountingWriter::default();
    let error = adapter
        .present(&frame, &mut writer)
        .expect_err("control glyph must fail");
    assert!(matches!(
        error,
        AnsiError::ControlGlyph { glyph: '\x1b', .. }
    ));
    assert_eq!(writer.writes, 0);
    assert!(writer.bytes.is_empty());
    assert!(adapter.bytes().is_empty());
}

#[test]
fn a_write_failure_forces_a_full_repaint_on_retry() {
    let frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let error = adapter
        .present(&frame, &mut FailingWriter)
        .expect_err("write must fail");
    assert!(matches!(error, AnsiError::Io(_)));
    let stats = adapter.encode(&frame).expect("retry encode");
    assert_eq!(stats.dirty_cells, 160 * 90);
}

#[test]
fn invalidate_forces_a_full_repaint() {
    let frame = stage();
    let mut adapter = AnsiAdapter::new(frame.grid());
    let first: FrameStats = adapter.encode(&frame).expect("first frame");
    adapter.invalidate();
    let second = adapter.encode(&frame).expect("second frame");
    assert_eq!(second.dirty_cells, first.dirty_cells);
    assert_eq!(second.bytes, first.bytes);
}

#[test]
fn transparent_half_blocks_use_the_contract_glyphs_and_default_background() {
    let grid = Grid { cols: 4, rows: 1 };
    let key = Rgb::new(255, 0, 255);
    let cells = [
        Cell::half_block(key, key).with_transparency(true, true),
        Cell::half_block(key, Rgb::new(10, 20, 30)).with_transparency(true, false),
        Cell::half_block(Rgb::new(40, 50, 60), key).with_transparency(false, true),
        Cell::half_block(Rgb::new(70, 80, 90), Rgb::new(100, 110, 120)),
    ];
    let mut frame = Framebuffer::new(grid);
    for (x, cell) in cells.into_iter().enumerate() {
        assert!(frame.set(x as u32, 0, cell));
    }

    let mut adapter = AnsiAdapter::new(grid);
    let stats = adapter
        .encode(&frame)
        .expect("encode four transparency cases");

    assert_eq!(stats.dirty_cells, 4);
    assert_eq!(stats.runs, 4);
    let expected = concat!(
        "\x1b[?2026h",
        "\x1b[1;1H\x1b[49m ",
        "\x1b[38;2;10;20;30;49m▄",
        "\x1b[38;2;40;50;60;49m▀",
        "\x1b[38;2;70;80;90;48;2;100;110;120m▀",
        "\x1b[?2026l"
    );
    assert_eq!(
        std::str::from_utf8(adapter.bytes()).expect("ANSI stream is UTF-8"),
        expected
    );
    assert!(!contains(adapter.bytes(), b"255;0;255"));
}

#[test]
fn a_fully_transparent_cell_emits_no_foreground_colour() {
    let grid = Grid { cols: 1, rows: 1 };
    let key = Rgb::new(255, 0, 255);
    let mut frame = Framebuffer::new(grid);
    assert!(frame.set(
        0,
        0,
        Cell::half_block(key, key).with_transparency(true, true)
    ));

    let mut adapter = AnsiAdapter::new(grid);
    adapter.encode(&frame).expect("encode transparent cell");
    let bytes = adapter.bytes();

    assert_eq!(bytes, b"\x1b[?2026h\x1b[1;1H\x1b[49m \x1b[?2026l");
    assert!(!contains(bytes, b"38;2;"), "no foreground colour");
    assert!(!contains(bytes, b"48;2;"), "no RGB background colour");
    assert!(!contains(bytes, b"255;0;255"), "no key colour");
}

#[test]
fn dirty_comparison_includes_transparency_state() {
    let grid = Grid { cols: 1, rows: 1 };
    let key = Rgb::new(255, 0, 255);
    let opaque = Cell::half_block(key, key);
    let mut frame = Framebuffer::new(grid);
    assert!(frame.set(0, 0, opaque));

    let mut adapter = AnsiAdapter::new(grid);
    assert_eq!(adapter.encode(&frame).expect("opaque").dirty_cells, 1);
    assert_eq!(adapter.encode(&frame).expect("same opaque").dirty_cells, 0);

    // Same RGB, different transparency state: the cell is still dirty.
    assert!(frame.set(0, 0, opaque.with_transparency(true, true)));
    assert_eq!(
        adapter
            .encode(&frame)
            .expect("fully transparent")
            .dirty_cells,
        1
    );
    assert_eq!(
        adapter
            .encode(&frame)
            .expect("same fully transparent")
            .dirty_cells,
        0
    );

    assert!(frame.set(0, 0, opaque.with_transparency(true, false)));
    assert_eq!(
        adapter.encode(&frame).expect("top transparent").dirty_cells,
        1
    );
    assert!(frame.set(0, 0, opaque.with_transparency(false, true)));
    assert_eq!(
        adapter
            .encode(&frame)
            .expect("bottom transparent")
            .dirty_cells,
        1
    );
    assert!(frame.set(0, 0, opaque));
    assert_eq!(adapter.encode(&frame).expect("opaque again").dirty_cells, 1);
}

#[test]
fn transparent_160x90_frame_is_smaller_than_half_blocks_and_under_budget() {
    let grid = Grid {
        cols: 160,
        rows: 90,
    };
    let key = Rgb::new(255, 0, 255);
    let mut transparent = Framebuffer::new(grid);
    transparent.fill(Cell::half_block(key, key).with_transparency(true, true));
    let mut opaque = Framebuffer::new(grid);
    opaque.fill(Cell::half_block(Rgb::new(20, 20, 30), Rgb::new(10, 10, 15)));

    let mut opaque_adapter = AnsiAdapter::new(grid);
    let opaque_stats = opaque_adapter.encode(&opaque).expect("opaque frame");
    let mut transparent_adapter = AnsiAdapter::new(grid);
    let transparent_stats = transparent_adapter
        .encode(&transparent)
        .expect("transparent frame");

    assert_eq!(transparent_stats.dirty_cells, 160 * 90);
    assert!(
        transparent_stats.bytes < 256 * 1024,
        "transparent 160x90 frame was {} bytes",
        transparent_stats.bytes
    );
    assert!(
        transparent_stats.bytes < opaque_stats.bytes,
        "fully transparent ({}) must be smaller than half-blocks ({})",
        transparent_stats.bytes,
        opaque_stats.bytes
    );
    assert!(!contains(transparent_adapter.bytes(), b"255;0;255"));
}

#[test]
fn keyed_fixture_decodes_without_the_key_colour() {
    let bundle = Bundle::load(fixture("bundle-key")).expect("fixtures/bundle-key must parse");
    let unit = &bundle.units[0];
    let key = Rgb::new(255, 0, 255);
    assert_eq!(unit.transparency, Transparency::Key { color: key });

    let player = Replayer::new(&bundle);
    let mut adapter = AnsiAdapter::new(unit.grid);
    let mut screen = Screen::new(unit.grid);
    let mut writer = CountingWriter::default();
    let mut cases = [false; 4];

    for (index, frame) in unit.frames.iter().enumerate() {
        let framebuffer = player
            .render(
                &PlaybackState::new(unit.slug.as_str(), index as u32),
                Time::ZERO,
            )
            .expect("render keyed frame");
        let start = writer.bytes.len();
        adapter
            .present(&framebuffer, &mut writer)
            .expect("present keyed frame");
        let bytes = &writer.bytes[start..];

        assert!(
            !contains(bytes, b"255;0;255"),
            "key colour reached the terminal in {}",
            frame.name
        );
        assert!(
            contains(bytes, b"\x1b[49m"),
            "transparent pixels must use SGR 49 in {}",
            frame.name
        );
        screen.feed(bytes);

        for (decoded, source) in screen.cells.iter().zip(framebuffer.cells()) {
            assert_ne!(decoded.fg, Some(key));
            assert_ne!(decoded.bg, Some(key));
            match (source.top_transparent, source.bottom_transparent) {
                (true, true) => {
                    cases[0] = true;
                    assert_eq!(decoded.glyph, ' ', "fully transparent cell is a space");
                    assert_eq!(
                        decoded.bg, None,
                        "fully transparent cell uses the terminal default background"
                    );
                }
                (true, false) => {
                    cases[1] = true;
                    assert_eq!(
                        decoded.glyph,
                        Cell::LOWER_HALF_BLOCK,
                        "top transparent paints only the bottom pixel"
                    );
                    assert_eq!(decoded.fg, Some(source.bg));
                    assert_eq!(decoded.bg, None);
                }
                (false, true) => {
                    cases[2] = true;
                    assert_eq!(
                        decoded.glyph,
                        Cell::HALF_BLOCK,
                        "bottom transparent paints only the top pixel"
                    );
                    assert_eq!(decoded.fg, Some(source.fg));
                    assert_eq!(decoded.bg, None);
                }
                (false, false) => {
                    cases[3] = true;
                    assert_eq!(decoded.fg, Some(source.fg));
                    assert_eq!(decoded.bg, Some(source.bg));
                    let glyph = if source.fg == source.bg {
                        ' '
                    } else {
                        Cell::HALF_BLOCK
                    };
                    assert_eq!(decoded.glyph, glyph);
                }
            }
        }
    }

    assert_eq!(
        cases, [true; 4],
        "the keyed fixture must cover all four transparency cases"
    );
}

#[test]
fn none_transparency_streams_stay_byte_for_byte_unchanged() {
    // SHA-256 and byte counts captured from the v2/no-transparency encoder
    // before transparency support was added. Opaque cells must keep their
    // exact bytes, including uniform-cell spaces and SGR order.
    let cases = [
        (
            "bundle",
            0,
            "6b76c454af46cb42636ff9879591b9f83a335d824b0725ef82823d49413cc9be",
            11_881,
        ),
        (
            "bundle-multi",
            0,
            "64ce431d5f2e95fb019fd168a1848ad567203b3aa38d7270c1974a7c22d9f931",
            1_743,
        ),
        (
            "bundle-key",
            1,
            "c173a9684dafbbfc4e8f6ebeb8e19ec7a38e07954c6369f790d5ec7fe782472f",
            222,
        ),
    ];
    for (fixture_name, unit_index, expected_sha, expected_bytes) in cases {
        let bundle =
            Bundle::load(fixture(fixture_name)).expect("fixture must parse for regression");
        let (sha, bytes) = encoded_stream_sha256(&bundle, unit_index);
        assert_eq!(sha, expected_sha, "{fixture_name} stream changed");
        assert_eq!(bytes, expected_bytes, "{fixture_name} byte count changed");
    }
}
