//! ElymsPrism — framebuffer runtime.
//!
//! v0 scope: L1 ANSI half-block surface. The render core is a pure function;
//! the adapter writes bytes. No VT parsing, PTY, or terminal emulation.

pub mod adapter;
pub mod bundle;
pub mod playback;
pub mod render;
pub mod stage;

pub use adapter::{AnsiAdapter, AnsiError, FrameStats};
pub use bundle::{
    Bundle, Error as BundleError, Frame, Grid, PixelFormat, Public, Source, Transparency, Unit,
};
pub use render::{
    Cell, Fill, FrameRef, Framebuffer, GridMismatch, Layer, PlaybackState, ReplayError, Replayer,
    Rgb, Segment, Time, Timeline, TimelineError, Track,
};
pub use stage::{
    Axis, BorderStyle, Layout, LayoutError, PaneId, PaneSpec, PaneView, Ratio, Rect, Stage,
};

/// Crate version, sourced from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
