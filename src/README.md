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

`src/bundle/` is the strict contract-v2/v3 reader:

- exact keys, duplicate keys rejected, unknown contract major rejected;
- majors 2 and 3 are accepted; v3 requires exactly one `transparency` object;
- integer fields stay integers (`frames: 3.0` is an error);
- `public` is a three-state enum (`true` / `false` / `null`);
- `bundle.json` and every `units/<slug>/meta.json` are cross-checked;
- `bundle.version` must equal every meta version; v2 must not declare transparency;
- `transparency.mode` is `none` (no color) or `key` (uppercase `#RRGGBB`);
- frames are strict PPM P6 (`maxval == 255`, exact `width * height * 3` raster);
- unit and bundle SHA-256 follow CONTRACT.md §5.

Library entry point: `elymsprism::bundle::Bundle::load(path)`.

Contract **v3** (transparency in unit meta, see `docs/adr/0002-contract-v3-transparency.md`)
is parsed by this crate; `fixtures/bundle-key` is a golden/negative fixture.
The CLI and `tools/check_bundle.py` accept the same 2 + 3 window. The parser
exposes `Transparency`, and the L1 adapter consumes it (#13).

The CLI exposes the same reader:

```bash
cargo run -- check fixtures/bundle
cargo run -- check fixtures/bundle-multi
cargo run -- check fixtures/bundle-key
```

Successful output is line-for-line identical to `tools/check_bundle.py`;
CI diffs the two. Bad bundles fail with `FAIL: <location>: <reason>` and exit 1.

## Render core (#3)

`src/render/` is the pure core: `(PlaybackState, Time) -> Framebuffer`.

- `Framebuffer`: cell grid with foreground/background RGB, an optional glyph, and per-pixel transparency flags;
- `Layer` + `Framebuffer::paint`: painter's order; later layers cover earlier opaque cells, and `None` cells are transparent;
- `Replayer::render` / `render_into`: read only an in-memory `Bundle`; no terminal, no I/O, no clock;
- `Time` is an explicit input; v0 samples whole frames, so `t` is reserved for sub-frame effects and does not change pixels yet;
- `render_into` reuses the caller's framebuffer, so the hot path does not allocate per frame;
- the replayer marks exact key-colour pixels transparent; the source RGB stays in the cell only so `expand_rgb` can reconstruct the PPM raster;
- `Framebuffer::expand_rgb` reconstructs the PPM raster (one cell = one top/bottom pixel pair), including key pixels.

Golden tests in `tests/render_core.rs` replay all three `fixtures/bundle`
frames and compare every reconstructed byte with the PPM raster; a separate
test runs the same `(state, t)` twice and compares the resulting cells and
bytes; `fixtures/bundle-key` verifies exactly which pixels become transparent.

```bash
cargo test --test render_core
cargo bench --bench render_core
```

## ANSI adapter (#4)

`src/adapter/ansi.rs` turns a `Framebuffer` into a terminal stream:

- `AnsiAdapter::enter` switches to the alternate screen, hides the cursor once, and clears;
- `AnsiAdapter::present` encodes one frame and calls `write_all` once; frame bytes are wrapped in DECSET 2026 sync markers;
- only dirty cells are emitted; adjacent dirty cells with the same fg/bg/glyph and transparency state share one SGR and a glyph run;
- `AnsiAdapter::leave` resets SGR, shows the cursor, and restores the screen;
- each cell has a top and bottom pixel; transparency turns them into four cases:
  both transparent → a space with `SGR 49` and no foreground; top transparent →
  U+2584 with the bottom colour and `SGR 49`; bottom transparent → U+2580 with
  the top colour and `SGR 49`; both opaque → U+2580 with top as foreground and
  bottom as background. A transparent pixel's RGB is never emitted, so the key
  colour never reaches the screen;
- uniform opaque cells emit a space with the shared colour. The space is what
  lets native terminal alpha/blur show through: a half-block painted in the same
  colour as its background is still opaque ink. A printable custom glyph is
  emitted as-is, and control-character glyphs are rejected;
- dirty comparison includes transparency state, so opaque → transparent (or the
  reverse) repaints even when the RGB bytes are unchanged;
- no sixel, kitty graphics, or OSC is emitted.

The adapter test decodes the ANSI subset (including `SGR 49` and `SGR 39`) back
to cells. For `fixtures/bundle` it rebuilds the PPM and matches the source
SHA-256 byte for byte; for `fixtures/bundle-key` it asserts all four
transparency cases, absence of the key colour, and `SGR 49`. A frozen v2/v3
`mode: none` stream hash guards byte-for-byte regression. The 160x90 budget test
checks both a content-like opaque frame and a fully transparent frame.

```bash
cargo test --test ansi_adapter
cargo bench --bench ansi_adapter
cargo run --example ansi_preview -- fixtures/bundle 0 4000
cargo run --example ansi_preview -- fixtures/bundle-key 0 4000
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

## Segment timeline (#15, draft)

`src/render/timeline.rs` is the pure playback mapping on top of the replayer:

- a `Timeline` has one `fps`, a tick count, and one or more `Track`s;
- a `Track` is a contiguous sequence of `Segment`s covering `[0, ticks)`;
- a `Segment` names a unit, a frame range `start..end`, a tick range `t0..t1`,
  and `Fill::Hold` (play once, hold the last frame) or `Fill::Loop` (loop the
  range until the segment ends);
- `Timeline::frame_at(track, tick)` is the only entry point: same timeline and
  tick always select the same unit/frame. It never reads a clock or the
  environment. The host turns wall time into a tick.

The timeline is **host-side shot data, not bundle contract**. `src/playback.rs`
reads the JSON below, validates it against a loaded `Bundle`, and resolves each
segment's unit fps and grid:

```json
{
  "version": 1,
  "fps": 30,
  "ticks": 584,
  "tracks": [
    {
      "name": "window-a",
      "segments": [
        {"unit": "pose-01-idle", "start": 0, "end": 90,
         "t0": 0, "t1": 90, "fill": "hold"},
        {"unit": "pose-01-talk", "start": 0, "end": 180,
         "t0": 90, "t1": 584, "fill": "loop"}
      ]
    }
  ]
}
```

Every track must cover every tick exactly once, and all units on one track must
share a grid: one terminal window cannot resize mid-shot. Unknown keys, gaps,
overlaps, empty ranges, and frame ranges past a unit are rejected with the
track/segment location.

`examples/shot_play.rs` plays one track per process:

```bash
cargo build --release --example shot_play
target/release/examples/shot_play \
  --bundle <bundle-dir> --timeline <axis.json> --track window-a \
  --wait-for /tmp/start --ready /tmp/ready-a
```

The host writes one shared Unix start epoch to `--wait-for` after every player
has written its `--ready` file, so several windows play different tracks against
one clock.

That wait is **bounded**: `--wait-timeout <seconds>` sets the deadline (default
30 s). If the host never writes the file the player exits with

```
shot_play: /tmp/start: host did not write a start timestamp within 30.0s
```

instead of hanging forever — a dead host must not leave a recording process
stuck. `playback::resolve_start` owns this; `tests/playback_start.rs` covers the
deadline, a late file, a blank file, and non-numeric content.

`--hash` renders every tick without a terminal and prints one digest;
`--at <seconds>` renders one tick for seek checks, resolved by
`Timeline::tick_at` (floor, then clamp to the last tick; negative or non-finite
input is an error). `tests/timeline.rs` covers hold/loop boundaries, validation,
seek rounding and clamping, and the same tick rendering the same bytes on the
synthetic `fixtures/bundle-multi`.

## Performance envelope

- **L1 minimum (v0):** 160x90 cells, ANSI half-block encoding under 1 ms per
  frame. Budgets: steady dirty frame <= 100 KiB; full frame / scene cut <= 256 KiB.
  #4 measures 55,765 bytes full and 267 bytes for a 25-cell dirty frame; real
  content normalizes to about 190-238 KB full and 25-91 KB dirty. The current
  shot0 bundle is 160 cells wide and 54-97 rows at 30 fps with
  `transparency: none`; 160x97 is 8% above the 160x90 budget, and the
  historical 320x90 / 550x336 / 960x360 measurements remain in ADR-0001.
  Larger or more detailed frames go to L2; no lossy quantization.
- **Core envelope:** 1920x1080 cells (the existing core envelope) and
  3840x1080 cells (contract-exact 4K UHD half-block, 3840x2160 pixels) at
  60 fps. This is a directional target for the pure render core, not an
  ANSI-terminal target; `benches/render_core.rs` measures the real
  `Framebuffer`/`Replayer`, and `benches/stack_probe.rs` keeps the synthetic
  fill/ANSI probe.
- **Asset scale:** multi-unit, multi-frame synthetic bundles. No upstream
  content or assets enter this repository; fixtures are synthetic.
- **Current upstream dimensions (metadata only, 2026-11-13):** one bundle,
  `shot0-2026-11-13`: 19 units / 1,783 frames / contract 3.0 /
  `transparency: none`. All units are 160 cells wide at 30 fps; row counts are
  90, 97, 72, 54 (and 69). The old 13-bundle / 27-unit baseline is retired
  from upstream git. The benchmark uses synthetic pixels at these dimensions;
  no upstream content enters this repository.
