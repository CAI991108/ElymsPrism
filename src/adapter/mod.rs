//! Terminal surface adapters.
//!
//! L1 is the ANSI half-block adapter. L2/L3/L4 add their own adapters here;
//! the render core stays terminal-free.

mod ansi;

pub use ansi::{AnsiAdapter, AnsiError, FrameStats};
