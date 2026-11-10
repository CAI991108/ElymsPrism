//! ElymsPrism — framebuffer runtime.
//!
//! v0 scope: L1 ANSI half-block surface. The render core is a pure function;
//! the adapter writes bytes. No VT parsing, PTY, or terminal emulation.

/// Crate version, sourced from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
