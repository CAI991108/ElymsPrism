//! Bundle-to-framebuffer replay.
//!
//! The replayer reads only an already-loaded Bundle. It never touches a
//! terminal, filesystem, or clock: Time is an explicit argument. A unit's
//! declared transparency marks exact key-colour pixels on the output cells;
//! the RGB bytes stay in place for raster reconstruction.

use std::fmt;

use super::framebuffer::{Cell, Framebuffer, GridMismatch, Rgb};
use crate::bundle::{Bundle, Unit};

/// A point in playback time, in seconds.
///
/// The render core never reads a wall clock. v0 samples whole frames, so
/// Time is accepted and recorded as part of the input contract but does not
/// change the selected frame; sub-frame effects can consume it later without
/// changing the (state, time) signature.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Time {
    seconds: f64,
}

impl Time {
    pub const ZERO: Self = Self { seconds: 0.0 };

    pub const fn from_seconds(seconds: f64) -> Self {
        Self { seconds }
    }

    pub const fn seconds(self) -> f64 {
        self.seconds
    }
}

/// The complete discrete input to replay: which unit and which frame.
///
/// frame is a zero-based index into Unit::frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackState<'a> {
    pub unit: &'a str,
    pub frame: u32,
}

impl<'a> PlaybackState<'a> {
    pub const fn new(unit: &'a str, frame: u32) -> Self {
        Self { unit, frame }
    }
}

/// A pure replayer over an in-memory bundle.
#[derive(Debug, Clone, Copy)]
pub struct Replayer<'a> {
    bundle: &'a Bundle,
}

impl<'a> Replayer<'a> {
    pub fn new(bundle: &'a Bundle) -> Self {
        Self { bundle }
    }

    /// The bundle this replayer borrows.
    pub fn bundle(&self) -> &'a Bundle {
        self.bundle
    }

    /// Render one frame into a fresh framebuffer.
    ///
    /// This is the convenient entry point. Use render_into on the hot path to
    /// reuse a caller-owned framebuffer.
    pub fn render(
        &self,
        state: &PlaybackState<'_>,
        time: Time,
    ) -> Result<Framebuffer, ReplayError> {
        let unit = self.unit(state)?;
        let mut framebuffer = Framebuffer::new(unit.grid);
        self.write(unit, state.frame, time, &mut framebuffer)?;
        Ok(framebuffer)
    }

    /// Render one frame into an existing framebuffer without reallocating.
    ///
    /// The framebuffer grid must equal the selected unit's grid. On success
    /// every cell is overwritten.
    pub fn render_into(
        &self,
        state: &PlaybackState<'_>,
        time: Time,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), ReplayError> {
        let unit = self.unit(state)?;
        if framebuffer.grid() != unit.grid {
            return Err(ReplayError::GridMismatch(GridMismatch {
                expected: unit.grid,
                actual: framebuffer.grid(),
            }));
        }
        self.write(unit, state.frame, time, framebuffer)
    }

    fn unit(&self, state: &PlaybackState<'_>) -> Result<&'a Unit, ReplayError> {
        self.bundle
            .units
            .iter()
            .find(|unit| unit.slug == state.unit)
            .ok_or_else(|| ReplayError::UnknownUnit {
                slug: state.unit.to_owned(),
            })
    }

    fn write(
        &self,
        unit: &Unit,
        frame_index: u32,
        time: Time,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), ReplayError> {
        let frame =
            unit.frames
                .get(frame_index as usize)
                .ok_or_else(|| ReplayError::FrameOutOfRange {
                    slug: unit.slug.clone(),
                    frame: frame_index,
                    frames: unit.frames.len(),
                })?;

        let expected_width = u64::from(unit.grid.cols);
        let expected_height = u64::from(unit.grid.rows) * 2;
        if u64::from(frame.width) != expected_width || u64::from(frame.height) != expected_height {
            return Err(ReplayError::InvalidFrame {
                slug: unit.slug.clone(),
                frame: frame.name.clone(),
                reason: format!(
                    "frame is {}x{}, unit grid {} needs {}x{}",
                    frame.width, frame.height, unit.grid, expected_width, expected_height
                ),
            });
        }

        let expected_bytes = u64::from(frame.width) * u64::from(frame.height) * 3;
        if frame.rgb.len() as u64 != expected_bytes {
            return Err(ReplayError::InvalidFrame {
                slug: unit.slug.clone(),
                frame: frame.name.clone(),
                reason: format!(
                    "raster has {} bytes, {}x{} RGB needs {}",
                    frame.rgb.len(),
                    frame.width,
                    frame.height,
                    expected_bytes
                ),
            });
        }

        // v0 samples whole frames: state.frame selects the frame and time is
        // the sub-frame phase. Keeping time in the input contract makes
        // determinism explicit: the same (state, time) always yields the same
        // cells and bytes.
        let _ = time;

        let cols = unit.grid.cols as usize;
        let rows = unit.grid.rows as usize;
        let width = frame.width as usize;
        let cells = framebuffer.cells_mut();
        for y in 0..rows {
            let row_start = y * cols;
            for (x, cell) in cells[row_start..row_start + cols].iter_mut().enumerate() {
                let top_offset = ((y * 2) * width + x) * 3;
                let bottom_offset = ((y * 2 + 1) * width + x) * 3;
                let top = Rgb::new(
                    frame.rgb[top_offset],
                    frame.rgb[top_offset + 1],
                    frame.rgb[top_offset + 2],
                );
                let bottom = Rgb::new(
                    frame.rgb[bottom_offset],
                    frame.rgb[bottom_offset + 1],
                    frame.rgb[bottom_offset + 2],
                );
                *cell = Cell::half_block(top, bottom).with_transparency(
                    unit.transparency.is_transparent(top),
                    unit.transparency.is_transparent(bottom),
                );
            }
        }

        Ok(())
    }
}

/// A replay failure, located at the unit/frame that caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    /// PlaybackState::unit is not in the bundle.
    UnknownUnit { slug: String },
    /// PlaybackState::frame is past the unit's last frame.
    FrameOutOfRange {
        slug: String,
        frame: u32,
        frames: usize,
    },
    /// A hand-built Frame does not match its unit's grid or raster size.
    InvalidFrame {
        slug: String,
        frame: String,
        reason: String,
    },
    /// The caller's framebuffer does not match the unit grid.
    GridMismatch(GridMismatch),
}

impl fmt::Display for ReplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownUnit { slug } => {
                write!(formatter, "unit '{slug}' is not in the bundle")
            }
            Self::FrameOutOfRange {
                slug,
                frame,
                frames,
            } => write!(
                formatter,
                "unit '{slug}' has {frames} frame(s); frame {frame} is out of range"
            ),
            Self::InvalidFrame {
                slug,
                frame,
                reason,
            } => write!(formatter, "unit '{slug}' frame '{frame}': {reason}"),
            Self::GridMismatch(mismatch) => mismatch.fmt(formatter),
        }
    }
}

impl std::error::Error for ReplayError {}
