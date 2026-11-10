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
