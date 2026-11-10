# src

Rust 1.99.1 engine crate (`elymsprism`). The binary is a thin CLI; the render
core and adapters live in library modules under this directory.

## Toolchain

`rust-toolchain.toml` pins Rust 1.99.1, rustfmt, clippy, and the
`x86_64-unknown-linux-musl` target. The static binary is built with:

```bash
cargo build --release --target x86_64-unknown-linux-musl
```

Output: `target/x86_64-unknown-linux-musl/release/elymsprism`.

## Checks

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo bench --bench stack_probe
```

## Performance envelope

- **L1 minimum (v0):** 160x90 cells, ANSI half-block encoding under 1 ms per
  frame, byte budget under 100 KB per frame (#4 owns the real encoder).
- **Core envelope:** 1920x1080 cells = 3840x2160 pixels (4K UHD) at 60 fps.
  This is a directional target for the pure render core, not an ANSI-terminal
  target; `benches/stack_probe.rs` measures the headroom.
- **Asset scale:** multi-unit, multi-frame synthetic bundles. No upstream
  content or assets enter this repository; fixtures are synthetic.
- **Current upstream dimensions (metadata only):** 320x90, 320x120, and
  960x360 cells at 1 fps, 6 frames per unit. The benchmark uses synthetic
  pixels at these dimensions; no upstream content enters this repository.
