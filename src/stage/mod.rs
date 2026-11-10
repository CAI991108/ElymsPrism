//! Stage panes: application-level partitioning of one canvas.
//!
//! The stage owns one Framebuffer and hands out clipped PaneViews. The render
//! core has no pane concept; the stage only uses public Framebuffer/Cell APIs,
//! so layout changes do not touch the core.
//!
//! Composition does not compress. One adapter over the composed canvas sees all
//! panes, and simultaneous panes add their bytes: real 960x360 frames measured
//! at 4.55 MB full and 1.1-1.6 MB dirty, so large canvases are a bandwidth
//! concern, not a layout concern.

mod layout;
mod view;

use crate::bundle::Grid;
use crate::render::{Cell, Framebuffer, Rgb};

pub use layout::{Axis, Layout, LayoutError, PaneId, PaneSpec, Ratio, Rect};
pub use view::PaneView;

/// How split separators are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    /// Leave the one-cell separator gap blank.
    None,
    /// Draw vertical, horizontal, and crossing separators.
    Single { fg: Rgb, bg: Rgb },
}

impl BorderStyle {
    pub const fn single(fg: Rgb, bg: Rgb) -> Self {
        Self::Single { fg, bg }
    }
}

/// A composed canvas plus the pane rectangles that partition it.
#[derive(Debug)]
pub struct Stage {
    canvas: Framebuffer,
    panes: Vec<layout::PaneSlot>,
}

impl Stage {
    /// Build a stage from a canvas size and a layout tree.
    ///
    /// The layout is solved against the canvas; a split that cannot satisfy
    /// its pane minimums returns an error instead of producing a zero-cell
    /// pane.
    pub fn new(canvas: Grid, layout: &Layout, border: BorderStyle) -> Result<Self, LayoutError> {
        if canvas.cols == 0 || canvas.rows == 0 {
            return Err(LayoutError::EmptyCanvas);
        }
        layout.validate()?;
        let solution = layout.solve(Rect::new(0, 0, canvas.cols, canvas.rows))?;
        let mut framebuffer = Framebuffer::new(canvas);
        draw_borders(&mut framebuffer, &solution.separators, border);
        Ok(Self {
            canvas: framebuffer,
            panes: solution.panes,
        })
    }

    /// The composed root framebuffer, ready for an adapter.
    pub fn canvas(&self) -> &Framebuffer {
        &self.canvas
    }

    pub fn canvas_grid(&self) -> Grid {
        self.canvas.grid()
    }

    /// The rectangle of one pane in canvas coordinates.
    pub fn pane_rect(&self, id: PaneId) -> Option<Rect> {
        self.panes
            .iter()
            .find(|pane| pane.id == id)
            .map(|pane| pane.rect)
    }

    /// All pane ids and rectangles in tree order.
    pub fn panes(&self) -> impl Iterator<Item = (PaneId, Rect)> + '_ {
        self.panes.iter().map(|pane| (pane.id, pane.rect))
    }

    /// A clipped, pane-local write view over the root framebuffer.
    ///
    /// Only one view can exist at a time because it borrows the stage
    /// mutably. Draw one pane, drop the view, then draw the next.
    pub fn pane_mut(&mut self, id: PaneId) -> Option<PaneView<'_>> {
        let rect = self.panes.iter().find(|pane| pane.id == id)?.rect;
        Some(PaneView::new(&mut self.canvas, rect))
    }
}

fn draw_borders(canvas: &mut Framebuffer, separators: &[layout::Separator], style: BorderStyle) {
    let BorderStyle::Single { fg, bg } = style else {
        return;
    };

    let width = canvas.width() as usize;
    let height = canvas.height() as usize;
    let mut vertical = vec![false; width * height];
    let mut horizontal = vec![false; width * height];

    for separator in separators {
        for y in separator.rect.y..separator.rect.bottom() {
            for x in separator.rect.x..separator.rect.right() {
                let index = y as usize * width + x as usize;
                match separator.axis {
                    Axis::Columns => vertical[index] = true,
                    Axis::Rows => horizontal[index] = true,
                }
            }
        }
    }

    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let glyph = match (vertical[index], horizontal[index]) {
                (true, true) => Some('┼'),
                (true, false) => Some('│'),
                (false, true) => Some('─'),
                (false, false) => None,
            };
            if let Some(glyph) = glyph {
                let _ = canvas.set(x as u32, y as u32, Cell::new(fg, bg, Some(glyph)));
            }
        }
    }
}
