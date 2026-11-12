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

Contract **v3** (transparency in unit meta, see `docs/adr/0002-contract-v3-transparency.md`)
is specified and covered by `fixtures/bundle-key`, but this parser still accepts
only major 2. The v3 parser and the L1 transparency encoding are issues #12 and
#13; until they land, `fixtures/bundle-key` is validated by
`tools/check_bundle.py` only.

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

## ANSI adapter (#4)

`src/adapter/ansi.rs` turns a `Framebuffer` into a terminal stream:

- `AnsiAdapter::enter` switches to the alternate screen, hides the cursor once, and clears;
- `AnsiAdapter::present` encodes one frame and calls `write_all` once; frame bytes are wrapped in DECSET 2026 sync markers;
- only dirty cells are emitted; adjacent dirty cells with the same fg/bg/glyph share one SGR and a glyph run;
- `AnsiAdapter::leave` resets SGR, shows the cursor, and restores the screen;
- L1 frames use 24-bit true-colour SGR plus U+2580 for two-tone cells; uniform
  cells emit a space with the shared colour. The space is what lets native
  terminal alpha/blur show through: a half-block painted in the same colour as
  its background is still opaque ink. A printable custom glyph is emitted as-is,
  and control-character glyphs are rejected;
- no sixel, kitty graphics, or OSC is emitted.

The adapter test decodes the ANSI subset back to RGB and rebuilds the fixture
PPM; the SHA-256 matches the source frame byte for byte. The 160x90 budget test
uses a synthetic content-like frame and checks the encoded size.

```bash
cargo test --test ansi_adapter
cargo bench --bench ansi_adapter
cargo run --example ansi_preview -- fixtures/bundle 0 4000
```

## Stage layout (#5)

`src/stage/` is the application-level pane layer:

- `Layout`: a binary tree of `Axis::Columns` / `Axis::Rows` splits; `Ratio` sets the first child's share and `border` reserves one cell;
- `PaneSpec` sets minimum cell sizes; the solver clamps a ratio to those minimums and returns `LayoutError` instead of producing a zero-cell pane;
- `Stage` owns one root `Framebuffer`; `PaneView` is a clipped pane-local view, so panes cannot draw into a neighbour or a border;
- the render core has no pane concept; the stage only uses public `Framebuffer` / `Cell` APIs.

`tests/stage_layout.rs` covers the 160x90 two-column layout (left: rendered
unit frame, right: static text), the one-cell minimum, nested splits, clipping,
and historical 960x360 / 1920x1080 synthetic canvases. stage_play loops a bundle
unit through the stage; stage_demo is a full 160x90 synthetic animation with no
bundle content. ansi_play plays one bundle unit at its native cell size; the
terminal must be at least unit.grid.cols by unit.grid.rows, so 320x90/120 need a
large terminal and 550x336 does not fit a typical terminal.

Composition does not compress: one adapter over the composed canvas tracks dirty
cells across panes, and simultaneous panes add their bytes. The historical
960x360 measurement (4.55 MB full, 1.1-1.6 MB dirty) remains in ADR-0001; that
unit is no longer current. Layout does not change the bandwidth fact.

```bash
cargo test --test stage_layout
cargo run --example stage_preview -- fixtures/bundle 0 4000
cargo run --example stage_play -- fixtures/bundle 0 8
cargo run --example stage_demo -- 8
cargo run --example ansi_play -- <bundle-dir> 0 12
```

## Performance envelope

- **L1 minimum (v0):** 160x90 cells, ANSI half-block encoding under 1 ms per
  frame. Budgets: steady dirty frame <= 100 KiB; full frame / scene cut <= 256 KiB.
  #4 measures 55,765 bytes full and 267 bytes for a 25-cell dirty frame; real
  content normalizes to about 190-238 KB full and 25-91 KB dirty. Real
  320x90 / 320x120 at 1 fps use per-size budgets: full 512 KiB / 768 KiB,
  dirty 160 KiB / 256 KiB; multiple panes add. The historical 960x360 row
  (5 MiB full / 2 MiB dirty) remains in ADR-0001 but that unit is no longer
  current. The largest current pose unit is 550x336 at 1 fps; larger or more
  detailed frames go to L2; no lossy quantization.
- **Core envelope:** 1920x1080 cells (the existing core envelope) and
  3840x1080 cells (contract-exact 4K UHD half-block, 3840x2160 pixels) at
  60 fps. This is a directional target for the pure render core, not an
  ANSI-terminal target; `benches/render_core.rs` measures the real
  `Framebuffer`/`Replayer`, and `benches/stack_probe.rs` keeps the synthetic
  fill/ANSI probe.
- **Asset scale:** multi-unit, multi-frame synthetic bundles. No upstream
  content or assets enter this repository; fixtures are synthetic.
- **Current upstream dimensions (metadata only, 2026-11-12):** 13 bundles /
  27 units / 740 frames. Animated units are 160x90 at 30 fps (6 clips, 315
  unique frames); pose units are 320x90, 320x120, 550x336, and 550x240 at
  1 fps; cutout units are 160x90 keyed versions. The former 960x360 unit was
  removed. The benchmark uses synthetic pixels at these dimensions; no upstream
  content enters this repository.
