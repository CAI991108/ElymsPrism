//! Stage layout tree and cell-rectangle solver.
//!
//! The layout layer is application-level: it partitions a canvas into panes and
//! never asks the render core about panes. A split assigns a ratio of the
//! available content to its first child; the remaining cells go to the second.
//! A border reserves exactly one cell between the children.
//!
//! Minimum sizes are expressed in cells. The solver clamps a ratio to those
//! minimums, so a pane is never allocated zero cells.

use std::collections::BTreeSet;
use std::fmt;

use crate::bundle::Grid;

/// A cell-aligned rectangle in canvas coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> u32 {
        self.x + self.width
    }

    pub fn bottom(self) -> u32 {
        self.y + self.height
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn contains(self, x: u32, y: u32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// How a split spends the main axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Side-by-side columns; the separator is a vertical line.
    Columns,
    /// Stacked rows; the separator is a horizontal line.
    Rows,
}

impl Axis {
    fn main(self, rect: Rect) -> u32 {
        match self {
            Self::Columns => rect.width,
            Self::Rows => rect.height,
        }
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Columns => formatter.write_str("columns"),
            Self::Rows => formatter.write_str("rows"),
        }
    }
}

/// A proportion in the closed range 0.0..=1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratio(f64);

impl Ratio {
    /// Validate a split ratio.
    pub fn new(value: f64) -> Result<Self, LayoutError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(LayoutError::InvalidRatio { value });
        }
        Ok(Self(value))
    }

    pub const fn half() -> Self {
        Self(0.5)
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

/// Stable identity for a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(usize);

impl PaneId {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

impl fmt::Display for PaneId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// One pane leaf: identity plus its minimum content size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneSpec {
    pub id: PaneId,
    pub min_width: u32,
    pub min_height: u32,
}

impl PaneSpec {
    pub const fn new(id: PaneId, min_width: u32, min_height: u32) -> Self {
        Self {
            id,
            min_width,
            min_height,
        }
    }
}

/// A binary layout tree. Leaves are panes; splits are columns or rows.
#[derive(Debug, Clone, PartialEq)]
pub enum Layout {
    Pane(PaneSpec),
    Split {
        axis: Axis,
        ratio: Ratio,
        border: bool,
        first: Box<Layout>,
        second: Box<Layout>,
    },
}

impl Layout {
    pub fn pane(spec: PaneSpec) -> Self {
        Self::Pane(spec)
    }

    /// Split along axis. ratio is the first child's share of the content
    /// cells after the optional one-cell border is removed.
    pub fn split(axis: Axis, ratio: Ratio, border: bool, first: Layout, second: Layout) -> Self {
        Self::Split {
            axis,
            ratio,
            border,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// The smallest canvas this layout can occupy, including borders.
    pub fn minimums(&self) -> Result<Grid, LayoutError> {
        self.validate()?;
        let size = self.min_size()?;
        Ok(Grid {
            cols: size.width,
            rows: size.height,
        })
    }

    pub(crate) fn validate(&self) -> Result<(), LayoutError> {
        let mut seen = BTreeSet::new();
        self.validate_into(&mut seen)
    }

    fn validate_into(&self, seen: &mut BTreeSet<PaneId>) -> Result<(), LayoutError> {
        match self {
            Self::Pane(spec) => {
                if spec.min_width == 0 || spec.min_height == 0 {
                    return Err(LayoutError::InvalidPaneMinimum {
                        pane: spec.id,
                        width: spec.min_width,
                        height: spec.min_height,
                    });
                }
                if !seen.insert(spec.id) {
                    return Err(LayoutError::DuplicatePane { pane: spec.id });
                }
                Ok(())
            }
            Self::Split { first, second, .. } => {
                first.validate_into(seen)?;
                second.validate_into(seen)
            }
        }
    }

    fn min_size(&self) -> Result<MinSize, LayoutError> {
        match self {
            Self::Pane(spec) => {
                if spec.min_width == 0 || spec.min_height == 0 {
                    return Err(LayoutError::InvalidPaneMinimum {
                        pane: spec.id,
                        width: spec.min_width,
                        height: spec.min_height,
                    });
                }
                Ok(MinSize {
                    width: spec.min_width,
                    height: spec.min_height,
                })
            }
            Self::Split {
                axis,
                border,
                first,
                second,
                ..
            } => {
                let first = first.min_size()?;
                let second = second.min_size()?;
                let gap = u32::from(*border);
                Ok(match axis {
                    Axis::Columns => MinSize {
                        width: first.width.saturating_add(second.width).saturating_add(gap),
                        height: first.height.max(second.height),
                    },
                    Axis::Rows => MinSize {
                        width: first.width.max(second.width),
                        height: first
                            .height
                            .saturating_add(second.height)
                            .saturating_add(gap),
                    },
                })
            }
        }
    }

    pub(crate) fn solve(&self, rect: Rect) -> Result<Solution, LayoutError> {
        let mut solution = Solution::default();
        self.solve_into(rect, &mut solution)?;
        Ok(solution)
    }

    fn solve_into(&self, rect: Rect, solution: &mut Solution) -> Result<(), LayoutError> {
        match self {
            Self::Pane(spec) => {
                if rect.width < spec.min_width || rect.height < spec.min_height {
                    return Err(LayoutError::PaneTooSmall {
                        pane: spec.id,
                        width: rect.width,
                        height: rect.height,
                        min_width: spec.min_width,
                        min_height: spec.min_height,
                    });
                }
                solution.panes.push(PaneSlot { id: spec.id, rect });
                Ok(())
            }
            Self::Split {
                axis,
                ratio,
                border,
                first,
                second,
            } => {
                let gap = u32::from(*border);
                let available = axis.main(rect);
                let content = available.saturating_sub(gap);
                let first_min = first.min_size()?;
                let second_min = second.min_size()?;
                let first_main = match axis {
                    Axis::Columns => first_min.width,
                    Axis::Rows => first_min.height,
                };
                let second_main = match axis {
                    Axis::Columns => second_min.width,
                    Axis::Rows => second_min.height,
                };
                let required = first_main.saturating_add(second_main).saturating_add(gap);
                if content < first_main.saturating_add(second_main) {
                    return Err(LayoutError::TooSmall {
                        axis: *axis,
                        required,
                        available,
                    });
                }

                let desired = (f64::from(content) * ratio.get()).round() as u32;
                let first_size = desired.clamp(first_main, content - second_main);
                let second_size = content - first_size;
                let (first_rect, separator, second_rect) =
                    split_rect(rect, *axis, first_size, *border);
                if let Some(separator) = separator {
                    solution.separators.push(separator);
                }
                first.solve_into(first_rect, solution)?;
                second.solve_into(second_rect, solution)?;
                debug_assert_eq!(first_size + second_size + gap, available);
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MinSize {
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PaneSlot {
    pub(crate) id: PaneId,
    pub(crate) rect: Rect,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Separator {
    pub(crate) rect: Rect,
    pub(crate) axis: Axis,
}

#[derive(Debug, Default)]
pub(crate) struct Solution {
    pub(crate) panes: Vec<PaneSlot>,
    pub(crate) separators: Vec<Separator>,
}

fn split_rect(
    rect: Rect,
    axis: Axis,
    first_size: u32,
    border: bool,
) -> (Rect, Option<Separator>, Rect) {
    let gap = u32::from(border);
    match axis {
        Axis::Columns => {
            let first = Rect::new(rect.x, rect.y, first_size, rect.height);
            let second = Rect::new(
                rect.x + first_size + gap,
                rect.y,
                rect.width - first_size - gap,
                rect.height,
            );
            let separator = border.then(|| Separator {
                rect: Rect::new(rect.x + first_size, rect.y, 1, rect.height),
                axis,
            });
            (first, separator, second)
        }
        Axis::Rows => {
            let first = Rect::new(rect.x, rect.y, rect.width, first_size);
            let second = Rect::new(
                rect.x,
                rect.y + first_size + gap,
                rect.width,
                rect.height - first_size - gap,
            );
            let separator = border.then(|| Separator {
                rect: Rect::new(rect.x, rect.y + first_size, rect.width, 1),
                axis,
            });
            (first, separator, second)
        }
    }
}

/// A layout or stage construction failure.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutError {
    InvalidRatio {
        value: f64,
    },
    EmptyCanvas,
    InvalidPaneMinimum {
        pane: PaneId,
        width: u32,
        height: u32,
    },
    DuplicatePane {
        pane: PaneId,
    },
    TooSmall {
        axis: Axis,
        required: u32,
        available: u32,
    },
    PaneTooSmall {
        pane: PaneId,
        width: u32,
        height: u32,
        min_width: u32,
        min_height: u32,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRatio { value } => write!(
                formatter,
                "split ratio must be finite and in [0, 1], got {value}"
            ),
            Self::EmptyCanvas => formatter.write_str("canvas must have non-zero width and height"),
            Self::InvalidPaneMinimum {
                pane,
                width,
                height,
            } => write!(
                formatter,
                "pane {pane} minimum must be at least 1x1, got {width}x{height}"
            ),
            Self::DuplicatePane { pane } => {
                write!(formatter, "pane {pane} appears more than once")
            }
            Self::TooSmall {
                axis,
                required,
                available,
            } => write!(
                formatter,
                "{axis} split needs at least {required} cells along its main axis, got {available}"
            ),
            Self::PaneTooSmall {
                pane,
                width,
                height,
                min_width,
                min_height,
            } => write!(
                formatter,
                "pane {pane} got {width}x{height}, needs at least {min_width}x{min_height}"
            ),
        }
    }
}

impl std::error::Error for LayoutError {}
