//! ANSI half-block surface adapter for L1.
//!
//! The adapter is the only place that knows about terminal bytes. It encodes a
//! Framebuffer as true-colour SGR plus a glyph: U+2580 for two-tone cells and a
//! space for uniform cells. Spaces matter for native terminal transparency:
//! a half-block painted in the same colour as its background is still opaque
//! ink, so it blocks alpha/blur instead of letting it show through. The adapter
//! repaints only dirty cells and merges adjacent equal cells into runs.
//!
//! Frame bytes are wrapped in DECSET 2026 synchronized-update markers;
//! terminals that do not support the mode ignore it.
//!
//! Lifecycle: enter() switches to the alternate screen, hides the cursor once,
//! and clears. leave() resets SGR, shows the cursor, and restores the screen.
//! present() never toggles cursor visibility.

use std::fmt;
use std::io::{self, Write};

use crate::bundle::Grid;
use crate::render::{Cell, Framebuffer, GridMismatch, Rgb};

const SYNC_BEGIN: &[u8] = b"\x1b[?2026h";
const SYNC_END: &[u8] = b"\x1b[?2026l";
const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H";
const LEAVE: &[u8] = b"\x1b[0m\x1b[?25h\x1b[?1049l";

/// Per-frame encoding statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameStats {
    /// Bytes in the encoded frame, including the sync markers.
    pub bytes: usize,
    /// Cells that differed from the previous frame. The first frame after
    /// enter() or invalidate() marks every cell dirty.
    pub dirty_cells: usize,
    /// Number of SGR plus glyph runs emitted.
    pub runs: usize,
}

/// A frame or lifecycle failure.
#[derive(Debug)]
pub enum AnsiError {
    /// The frame grid does not match the adapter grid.
    GridMismatch(GridMismatch),
    /// A cell glyph is a control character and would corrupt the terminal
    /// stream if emitted.
    ControlGlyph { x: u32, y: u32, glyph: char },
    /// Writing the lifecycle sequence or a frame failed.
    Io(io::Error),
}

impl fmt::Display for AnsiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GridMismatch(mismatch) => mismatch.fmt(formatter),
            Self::ControlGlyph { x, y, glyph } => write!(
                formatter,
                "cell ({x}, {y}) has control glyph U+{:04X}",
                *glyph as u32
            ),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for AnsiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GridMismatch(mismatch) => Some(mismatch),
            Self::Io(error) => Some(error),
            Self::ControlGlyph { .. } => None,
        }
    }
}

impl From<io::Error> for AnsiError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A stateful ANSI half-block surface.
///
/// The adapter remembers the previous frame so it can repaint only changed
/// cells. It owns a reusable byte buffer, so repeated frames do not allocate
/// a new frame buffer.
pub struct AnsiAdapter {
    grid: Grid,
    previous: Vec<Cell>,
    has_previous: bool,
    buffer: Vec<u8>,
    entered: bool,
}

impl AnsiAdapter {
    /// Create an adapter for a fixed cell grid.
    ///
    /// # Panics
    ///
    /// Panics when the grid has a zero dimension.
    pub fn new(grid: Grid) -> Self {
        assert!(
            grid.cols > 0 && grid.rows > 0,
            "ANSI adapter grid must be non-empty, got {grid}"
        );
        let cells = grid.cols as usize * grid.rows as usize;
        Self {
            grid,
            previous: vec![Cell::BLANK; cells],
            has_previous: false,
            buffer: Vec::with_capacity(64 * 1024),
            entered: false,
        }
    }

    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// Whether enter() has succeeded and leave() has not run yet.
    pub fn is_entered(&self) -> bool {
        self.entered
    }

    /// Force the next frame to repaint every cell, for example after a
    /// terminal reset or a resize.
    pub fn invalidate(&mut self) {
        self.has_previous = false;
    }

    /// Enter the alternate screen, hide the cursor once, and clear.
    ///
    /// This is idempotent: a second enter() does not write anything.
    pub fn enter(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.entered {
            return Ok(());
        }
        out.write_all(ENTER)?;
        self.entered = true;
        self.has_previous = false;
        Ok(())
    }

    /// Reset SGR, show the cursor, and leave the alternate screen.
    ///
    /// This is idempotent: leave() without a successful enter() does nothing.
    pub fn leave(&mut self, out: &mut impl Write) -> io::Result<()> {
        if !self.entered {
            return Ok(());
        }
        out.write_all(LEAVE)?;
        self.entered = false;
        self.has_previous = false;
        Ok(())
    }

    /// Encode one frame into the internal buffer.
    ///
    /// The frame starts with the synchronized-update begin marker and ends
    /// with the end marker. Only dirty cells are emitted; adjacent dirty cells
    /// with the same fg/bg/glyph share one SGR and a glyph run.
    ///
    /// On error the previous-frame state is not advanced and the internal
    /// buffer is cleared.
    pub fn encode(&mut self, frame: &Framebuffer) -> Result<FrameStats, AnsiError> {
        self.buffer.clear();
        if frame.grid() != self.grid {
            return Err(AnsiError::GridMismatch(GridMismatch {
                expected: self.grid,
                actual: frame.grid(),
            }));
        }

        self.buffer.extend_from_slice(SYNC_BEGIN);
        let cols = self.grid.cols as usize;
        let rows = self.grid.rows as usize;
        let cells = frame.cells();
        let mut stats = FrameStats::default();
        let mut cursor: Option<(usize, usize)> = None;

        for y in 0..rows {
            let row_start = y * cols;
            let mut x = 0;
            while x < cols {
                let index = row_start + x;
                let dirty = !self.has_previous || self.previous[index] != cells[index];
                if !dirty {
                    x += 1;
                    continue;
                }

                let style = cells[index];
                let mut end = x + 1;
                while end < cols {
                    let next_index = row_start + end;
                    let next_dirty =
                        !self.has_previous || self.previous[next_index] != cells[next_index];
                    if !next_dirty || cells[next_index] != style {
                        break;
                    }
                    end += 1;
                }

                let glyph = match style.glyph {
                    Some(glyph) if glyph.is_control() => {
                        self.buffer.clear();
                        return Err(AnsiError::ControlGlyph {
                            x: x as u32,
                            y: y as u32,
                            glyph,
                        });
                    }
                    // A uniform cell has nothing for the half-block to
                    // separate. A space leaves only the background colour,
                    // which terminal alpha modes (e.g. foot's
                    // alpha-mode=matching) can make translucent. A half-block
                    // would paint opaque foreground ink and produce stripes.
                    _ if style.fg == style.bg => ' ',
                    Some(glyph) => glyph,
                    None => Cell::HALF_BLOCK,
                };

                if cursor != Some((x, y)) {
                    push_cup(&mut self.buffer, x, y);
                }
                push_sgr(&mut self.buffer, style.fg, style.bg);
                for _ in x..end {
                    push_char(&mut self.buffer, glyph);
                }

                stats.dirty_cells += end - x;
                stats.runs += 1;
                cursor = if end == cols { None } else { Some((end, y)) };
                x = end;
            }
        }

        self.buffer.extend_from_slice(SYNC_END);
        stats.bytes = self.buffer.len();
        self.previous.copy_from_slice(cells);
        self.has_previous = true;
        Ok(stats)
    }

    /// Encode and write one frame with a single write_all call.
    ///
    /// The terminal cursor is not touched; visibility belongs to enter() and
    /// leave(). This does not flush; the caller decides when to flush the
    /// writer. If the write fails, the next frame is forced to repaint
    /// everything so a retry is not silently skipped.
    pub fn present(
        &mut self,
        frame: &Framebuffer,
        out: &mut impl Write,
    ) -> Result<FrameStats, AnsiError> {
        let stats = self.encode(frame)?;
        if let Err(error) = out.write_all(&self.buffer) {
            self.has_previous = false;
            return Err(AnsiError::Io(error));
        }
        Ok(stats)
    }

    /// The bytes of the most recently encoded frame.
    pub fn bytes(&self) -> &[u8] {
        &self.buffer
    }
}

fn push_cup(out: &mut Vec<u8>, x: usize, y: usize) {
    out.extend_from_slice(b"\x1b[");
    push_u32(out, (y + 1) as u32);
    out.push(b';');
    push_u32(out, (x + 1) as u32);
    out.push(b'H');
}

fn push_sgr(out: &mut Vec<u8>, fg: Rgb, bg: Rgb) {
    out.extend_from_slice(b"\x1b[38;2;");
    push_u32(out, u32::from(fg.r));
    out.push(b';');
    push_u32(out, u32::from(fg.g));
    out.push(b';');
    push_u32(out, u32::from(fg.b));
    out.extend_from_slice(b";48;2;");
    push_u32(out, u32::from(bg.r));
    out.push(b';');
    push_u32(out, u32::from(bg.g));
    out.push(b';');
    push_u32(out, u32::from(bg.b));
    out.push(b'm');
}

fn push_char(out: &mut Vec<u8>, glyph: char) {
    let mut buffer = [0u8; 4];
    out.extend_from_slice(glyph.encode_utf8(&mut buffer).as_bytes());
}

fn push_u32(out: &mut Vec<u8>, mut value: u32) {
    let mut buffer = [0u8; 10];
    let mut index = buffer.len();
    loop {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out.extend_from_slice(&buffer[index..]);
}
