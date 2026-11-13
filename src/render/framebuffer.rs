//! Cell framebuffer and painter-ordered layers.
//!
//! The core works in character cells. A cell stores a foreground RGB, a
//! background RGB, an optional glyph, and whether each of its two pixels is
//! transparent. A Framebuffer is the flattened surface; a Layer is a sparse
//! paint operation. Framebuffer::paint copies opaque cells in call order, so
//! later layers cover earlier ones.
//!
//! Nothing here performs I/O, reads a clock, or knows about a terminal.

use std::fmt;

use crate::bundle::Grid;

/// A 24-bit RGB colour (no alpha).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Opaque black.
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// The colour as three bytes in RGB order.
    pub const fn bytes(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }
}

/// One character cell: foreground colour, background colour, optional glyph,
/// and the transparency of its two pixels.
///
/// None glyph means "use the surface's default glyph". The render core always
/// emits Some('▀') for replayed bundle frames: one cell is exactly one
/// upper/lower half-block pixel pair.
///
/// `top_transparent` and `bottom_transparent` are part of cell identity: a
/// pixel changing between opaque and transparent must repaint even when its
/// RGB bytes are unchanged. A transparent pixel keeps its source RGB so
/// `Framebuffer::expand_rgb` can reconstruct the original raster; surfaces
/// must not emit that colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub fg: Rgb,
    pub bg: Rgb,
    pub glyph: Option<char>,
    pub top_transparent: bool,
    pub bottom_transparent: bool,
}

impl Cell {
    /// The L1 half-block character, U+2580 UPPER HALF BLOCK.
    pub const HALF_BLOCK: char = '▀';

    /// The L1 lower-half character, U+2584 LOWER HALF BLOCK. Surfaces use it
    /// when only the bottom pixel is opaque.
    pub const LOWER_HALF_BLOCK: char = '▄';

    /// A blank cell: black foreground and background, no explicit glyph.
    pub const BLANK: Self = Self {
        fg: Rgb::BLACK,
        bg: Rgb::BLACK,
        glyph: None,
        top_transparent: false,
        bottom_transparent: false,
    };

    pub const fn new(fg: Rgb, bg: Rgb, glyph: Option<char>) -> Self {
        Self {
            fg,
            bg,
            glyph,
            top_transparent: false,
            bottom_transparent: false,
        }
    }

    /// A half-block cell whose foreground is the top pixel and whose
    /// background is the bottom pixel. Both pixels start opaque.
    pub const fn half_block(top: Rgb, bottom: Rgb) -> Self {
        Self {
            fg: top,
            bg: bottom,
            glyph: Some(Self::HALF_BLOCK),
            top_transparent: false,
            bottom_transparent: false,
        }
    }

    /// Mark which pixels are transparent. The colours stay in the cell for
    /// raster reconstruction, but adapters must not emit a transparent
    /// pixel's RGB.
    pub const fn with_transparency(mut self, top: bool, bottom: bool) -> Self {
        self.top_transparent = top;
        self.bottom_transparent = bottom;
        self
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self::BLANK
    }
}

/// A grid mismatch between two cell surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridMismatch {
    pub expected: Grid,
    pub actual: Grid,
}

impl fmt::Display for GridMismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "grid mismatch: expected {}, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for GridMismatch {}

/// A flattened cell grid. Row-major, y * width + x.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framebuffer {
    grid: Grid,
    cells: Vec<Cell>,
}

impl Framebuffer {
    /// Allocate a blank framebuffer.
    ///
    /// # Panics
    ///
    /// Panics when grid has a zero dimension; a framebuffer always has at
    /// least one cell.
    pub fn new(grid: Grid) -> Self {
        let count = cell_count(grid);
        Self {
            grid,
            cells: vec![Cell::BLANK; count],
        }
    }

    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// Width in character cells.
    pub fn width(&self) -> u32 {
        self.grid.cols
    }

    /// Height in character cells.
    pub fn height(&self) -> u32 {
        self.grid.rows
    }

    /// All cells in row-major order.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cell at (x, y), or None when outside the grid.
    pub fn get(&self, x: u32, y: u32) -> Option<Cell> {
        self.index(x, y).map(|index| self.cells[index])
    }

    /// Overwrite the cell at (x, y). Returns false when outside the grid.
    pub fn set(&mut self, x: u32, y: u32, cell: Cell) -> bool {
        match self.index(x, y) {
            Some(index) => {
                self.cells[index] = cell;
                true
            }
            None => false,
        }
    }

    /// Fill every cell with the same value.
    pub fn fill(&mut self, cell: Cell) {
        self.cells.fill(cell);
    }

    /// Paint one layer over this framebuffer.
    ///
    /// Opaque cells overwrite what is underneath; transparent None cells
    /// leave it untouched. Calling this again with another layer paints on
    /// top, so the last paint wins.
    pub fn paint(&mut self, layer: &Layer) -> Result<(), GridMismatch> {
        if self.grid != layer.grid {
            return Err(GridMismatch {
                expected: self.grid,
                actual: layer.grid,
            });
        }
        for (destination, source) in self.cells.iter_mut().zip(&layer.cells) {
            if let Some(cell) = source {
                *destination = *cell;
            }
        }
        Ok(())
    }

    /// Rebuild the RGB raster represented by the cells.
    ///
    /// One cell expands to two vertically stacked pixels: fg is the top
    /// pixel and bg is the bottom pixel. The result is exactly
    /// width * height * 2 * 3 bytes in PPM raster order, so for a bundle
    /// frame it must equal the original PPM raster byte for byte.
    pub fn expand_rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cells.len() * 6);
        self.expand_rgb_into(&mut out);
        out
    }

    /// Same as expand_rgb, reusing out.
    pub fn expand_rgb_into(&self, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(self.cells.len() * 6);
        let cols = self.grid.cols as usize;
        for row in self.cells.chunks_exact(cols) {
            for cell in row {
                out.extend_from_slice(&cell.fg.bytes());
            }
            for cell in row {
                out.extend_from_slice(&cell.bg.bytes());
            }
        }
    }

    pub(crate) fn cells_mut(&mut self) -> &mut [Cell] {
        &mut self.cells
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.grid.cols || y >= self.grid.rows {
            return None;
        }
        Some((y as usize) * (self.grid.cols as usize) + (x as usize))
    }
}

/// A sparse cell layer used for painter-ordered composition.
///
/// A layer has the same grid as the framebuffer it is painted onto. None
/// cells are transparent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    grid: Grid,
    cells: Vec<Option<Cell>>,
}

impl Layer {
    /// Allocate a fully transparent layer.
    ///
    /// # Panics
    ///
    /// Panics when grid has a zero dimension.
    pub fn new(grid: Grid) -> Self {
        let count = cell_count(grid);
        Self {
            grid,
            cells: vec![None; count],
        }
    }

    pub fn grid(&self) -> Grid {
        self.grid
    }

    pub fn width(&self) -> u32 {
        self.grid.cols
    }

    pub fn height(&self) -> u32 {
        self.grid.rows
    }

    /// The layer cells in row-major order.
    pub fn cells(&self) -> &[Option<Cell>] {
        &self.cells
    }

    /// The opaque cell at (x, y); None when the cell is transparent or
    /// outside the grid.
    pub fn get(&self, x: u32, y: u32) -> Option<Cell> {
        self.index(x, y).and_then(|index| self.cells[index])
    }

    /// Set an opaque cell. Returns false when outside the grid.
    pub fn set(&mut self, x: u32, y: u32, cell: Cell) -> bool {
        match self.index(x, y) {
            Some(index) => {
                self.cells[index] = Some(cell);
                true
            }
            None => false,
        }
    }

    /// Make a cell transparent again. Returns false when outside the grid.
    pub fn clear(&mut self, x: u32, y: u32) -> bool {
        match self.index(x, y) {
            Some(index) => {
                self.cells[index] = None;
                true
            }
            None => false,
        }
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.grid.cols || y >= self.grid.rows {
            return None;
        }
        Some((y as usize) * (self.grid.cols as usize) + (x as usize))
    }
}

fn cell_count(grid: Grid) -> usize {
    assert!(
        grid.cols > 0 && grid.rows > 0,
        "framebuffer grid must have non-zero width and height, got {grid}"
    );
    (grid.cols as usize)
        .checked_mul(grid.rows as usize)
        .expect("framebuffer grid cell count overflows usize")
}
