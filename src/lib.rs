//! ElymsPrism — framebuffer runtime.
//!
//! v0 scope: L1 ANSI half-block surface. The render core is a pure function;
//! the adapter writes bytes. No VT parsing, PTY, or terminal emulation.

pub mod bundle;

pub use bundle::{Bundle, Error as BundleError, Frame, Grid, PixelFormat, Public, Source, Unit};

/// Crate version, sourced from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
