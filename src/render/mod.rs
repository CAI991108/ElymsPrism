//! Pure render core: (PlaybackState, Time) -> Framebuffer.
//!
//! The core is deliberately small and terminal-free:
//!
//! - no ANSI, no terminal I/O, no std::io, std::os, or std::time;
//! - time is an explicit argument (Time), never read from a clock;
//! - replay reads only a validated Bundle already in memory;
//! - the same state and time always produce the same cells and bytes.
//!
//! Framebuffer is the flattened surface. Layer plus Framebuffer::paint provide
//! painter's order: later layers cover earlier opaque cells, and transparent
//! cells show what is underneath.

mod framebuffer;
mod replay;
mod timeline;

pub use framebuffer::{Cell, Framebuffer, GridMismatch, Layer, Rgb};
pub use replay::{PlaybackState, ReplayError, Replayer, Time};
pub use timeline::{Fill, FrameRef, Segment, Timeline, TimelineError, Track};
