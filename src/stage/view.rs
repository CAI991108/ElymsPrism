//! A clipped view into one stage pane.

use crate::bundle::Grid;
use crate::render::{Cell, Framebuffer};

use super::layout::Rect;

/// A pane-local write surface backed by the stage's root framebuffer.
///
/// Coordinates are local to the pane. Writes outside the pane's rectangle are
/// clipped, so a view can never draw into a neighbour or a border.
pub struct PaneView<'a> {
    framebuffer: &'a mut Framebuffer,
    rect: Rect,
}

impl<'a> PaneView<'a> {
    pub(crate) fn new(framebuffer: &'a mut Framebuffer, rect: Rect) -> Self {
        Self { framebuffer, rect }
    }

    pub fn width(&self) -> u32 {
        self.rect.width
    }

    pub fn height(&self) -> u32 {
        self.rect.height
    }

    pub fn grid(&self) -> Grid {
        Grid {
            cols: self.rect.width,
            rows: self.rect.height,
        }
    }

    /// Read a pane-local cell, or None when outside the pane.
    pub fn get(&self, x: u32, y: u32) -> Option<Cell> {
        if x >= self.rect.width || y >= self.rect.height {
            return None;
        }
        self.framebuffer.get(self.rect.x + x, self.rect.y + y)
    }

    /// Write a pane-local cell. Returns false when outside the pane.
    pub fn set(&mut self, x: u32, y: u32, cell: Cell) -> bool {
        if x >= self.rect.width || y >= self.rect.height {
            return false;
        }
        self.framebuffer.set(self.rect.x + x, self.rect.y + y, cell)
    }

    /// Fill the whole pane with one cell.
    pub fn fill(&mut self, cell: Cell) {
        for y in 0..self.rect.height {
            for x in 0..self.rect.width {
                let _ = self.set(x, y, cell);
            }
        }
    }

    /// Write text with an explicit newline; no automatic wrapping.
    ///
    /// Characters outside the pane are clipped. Returns the number of cells
    /// actually written. The style's glyph is replaced per character.
    pub fn write_text(&mut self, x: u32, y: u32, text: &str, style: Cell) -> usize {
        let mut cursor_x = x;
        let mut cursor_y = y;
        let mut written = 0;
        for character in text.chars() {
            if character == '\n' {
                cursor_x = x;
                cursor_y = cursor_y.saturating_add(1);
                continue;
            }
            if cursor_x < self.rect.width && cursor_y < self.rect.height {
                let mut cell = style;
                cell.glyph = Some(character);
                if self.set(cursor_x, cursor_y, cell) {
                    written += 1;
                }
            }
            cursor_x = cursor_x.saturating_add(1);
        }
        written
    }

    /// Copy a framebuffer into this pane at pane-local (x, y), clipping to the
    /// pane. Returns the number of cells copied.
    pub fn blit(&mut self, source: &Framebuffer, x: u32, y: u32) -> usize {
        let mut copied = 0;
        for source_y in 0..source.height() {
            for source_x in 0..source.width() {
                let Some(cell) = source.get(source_x, source_y) else {
                    continue;
                };
                let Some(target_x) = x.checked_add(source_x) else {
                    continue;
                };
                let Some(target_y) = y.checked_add(source_y) else {
                    continue;
                };
                if self.set(target_x, target_y, cell) {
                    copied += 1;
                }
            }
        }
        copied
    }
}
