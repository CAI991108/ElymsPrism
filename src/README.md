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
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 tools/check_bundle.py fixtures/bundle
python3 tools/check_bundle.py fixtures/bundle-multi
cargo bench --bench stack_probe
```

## Bundle parser (#2)

`src/bundle/` is the strict contract-v2 reader:

- exact keys, duplicate keys rejected, unknown contract major rejected;
- integer fields stay integers (`frames: 3.0` is an error);
- `public` is a three-state enum (`true` / `false` / `null`);
- `bundle.json` and every `units/<slug>/meta.json` are cross-checked;
- frames are strict PPM P6 (`maxval == 255`, exact `width * height * 3` raster);
- unit and bundle SHA-256 follow CONTRACT.md §5.

Library entry point: `elymsprism::bundle::Bundle::load(path)`.

The CLI exposes the same reader:

```bash
cargo run -- check fixtures/bundle
cargo run -- check fixtures/bundle-multi
```

Successful output is line-for-line identical to `tools/check_bundle.py`;
CI diffs the two. Bad bundles fail with `FAIL: <location>: <reason>` and exit 1.

## Render core (#3)

`src/render/` is the pure core: `(PlaybackState, Time) -> Framebuffer`.

- `Framebuffer`: cell grid with foreground/background RGB and an optional glyph;
- `Layer` + `Framebuffer::paint`: painter's order; later layers cover earlier opaque cells, and `None` cells are transparent;
- `Replayer::render` / `render_into`: read only an in-memory `Bundle`; no terminal, no I/O, no clock;
- `Time` is an explicit input; v0 samples whole frames, so `t` is reserved for sub-frame effects and does not change pixels yet;
- `render_into` reuses the caller's framebuffer, so the hot path does not allocate per frame;
- `Framebuffer::expand_rgb` reconstructs the PPM raster (one cell = one top/bottom pixel pair).

Golden tests in `tests/render_core.rs` replay all three `fixtures/bundle`
frames and compare every reconstructed byte with the PPM raster; a separate
test runs the same `(state, t)` twice and compares the resulting cells and
bytes.

```bash
cargo test --test render_core
cargo bench --bench render_core
```

## Performance envelope

- **L1 minimum (v0):** 160x90 cells, ANSI half-block encoding under 1 ms per
  frame, byte budget under 100 KB per frame (#4 owns the real encoder).
- **Core envelope:** 1920x1080 cells (the existing core envelope) and
  3840x1080 cells (contract-exact 4K UHD half-block, 3840x2160 pixels) at
  60 fps. This is a directional target for the pure render core, not an
  ANSI-terminal target; `benches/render_core.rs` measures the real
  `Framebuffer`/`Replayer`, and `benches/stack_probe.rs` keeps the synthetic
  fill/ANSI probe.
- **Asset scale:** multi-unit, multi-frame synthetic bundles. No upstream
  content or assets enter this repository; fixtures are synthetic.
- **Current upstream dimensions (metadata only):** 320x90, 320x120, and
  960x360 cells at 1 fps, 6 frames per unit. The benchmark uses synthetic
  pixels at these dimensions; no upstream content enters this repository.
