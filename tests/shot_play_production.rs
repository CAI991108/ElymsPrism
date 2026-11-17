//! Production-shaped replay tests for Shot 1.
//!
//! Shot 1 (2026-11-17) played two host-side timelines through `shot_play`:
//! `seg1-axis.json` with 148 ticks and `seg2-axis.json` with 436 ticks, both
//! 30 fps, one track named `char`, one `hold` segment spanning the whole track.
//! Those timelines live in the content repo, together with the character frames
//! — so the exact configuration that went into the delivered film had no test
//! here.
//!
//! These tests rebuild that configuration from the synthetic `fixtures/bundle`
//! fixture (3 frames, 16×8 cells) and lock a digest for it. No content crosses
//! the repo boundary: the shapes are pinned, not the pixels.
//!
//! If a digest changes, that is a contract-level event — decide it against
//! `docs/CONTRACT.md` and record why; do not just re-bless the constant.

use std::fs;
use std::path::{Path, PathBuf};

use elymsprism::bundle::Bundle;
use elymsprism::playback;
use elymsprism::render::{Framebuffer, PlaybackState, Replayer, Time, Timeline};
use sha2::{Digest, Sha256};

/// The two tick counts Shot 1 actually played.
const SEG1_TICKS: u64 = 148;
const SEG2_TICKS: u64 = 436;
const FPS: f64 = 30.0;

/// Locked 2026-11-17 against the production timeline shape.
const SEG1_DIGEST: &str = "063e5d4606318375573244494fce10e7b105ec1b26d4b65d0135ff42cb431b0d";
const SEG2_DIGEST: &str = "551232843d6dea882075f355353b51c0ed55fb6417492983e897bd07749641f1";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn demo() -> Bundle {
    Bundle::load(fixture("bundle")).expect("fixtures/bundle must parse")
}

/// One `hold` segment covering the whole timeline — the shape both
/// `seg1-axis.json` and `seg2-axis.json` have.
fn production_timeline(ticks: u64) -> String {
    format!(
        r#"{{
  "version": 1,
  "fps": {FPS},
  "ticks": {ticks},
  "tracks": [
    {{
      "name": "char",
      "segments": [
        {{"unit": "demo", "start": 0, "end": 3, "t0": 0, "t1": {ticks}, "fill": "hold"}}
      ]
    }}
  ]
}}"#
    )
}

fn write_timeline(tag: &str, contents: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "elymsprism-shot-play-{}-{tag}.json",
        std::process::id()
    ));
    fs::write(&path, contents).expect("write temp timeline");
    path
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// The walk `shot_play --hash` does: every tick, same order, same separator.
fn replay_digest(bundle: &Bundle, timeline: &Timeline, track: &str) -> String {
    let player = Replayer::new(bundle);
    let source = timeline.track(track).expect("track must exist");
    let mut framebuffer = Framebuffer::new(source.grid);
    let mut hasher = Sha256::new();
    for tick in 0..timeline.ticks {
        let selected = timeline
            .frame_at(track, tick)
            .unwrap_or_else(|error| panic!("frame_at({tick}) failed: {error}"));
        player
            .render_into(
                &PlaybackState::new(selected.unit, selected.frame),
                Time::from_seconds(tick as f64 / timeline.fps),
                &mut framebuffer,
            )
            .unwrap_or_else(|error| panic!("render at tick {tick} failed: {error}"));
        hasher.update(framebuffer.expand_rgb());
        hasher.update([0u8]);
    }
    hex(&hasher.finalize())
}

#[test]
fn production_timeline_shape_loads() {
    let bundle = demo();
    for ticks in [SEG1_TICKS, SEG2_TICKS] {
        let path = write_timeline(&format!("shape-{ticks}"), &production_timeline(ticks));
        let timeline = playback::load(&path, &bundle)
            .unwrap_or_else(|error| panic!("{ticks}-tick timeline must load: {error}"));
        fs::remove_file(&path).ok();

        assert_eq!(timeline.ticks, ticks, "tick count must survive the loader");
        assert_eq!(timeline.fps, FPS);
        let track = timeline
            .track("char")
            .expect("the production track is named 'char'");
        assert_eq!(
            track.segments.len(),
            1,
            "one hold segment spans the whole shot"
        );
        assert_eq!(track.grid.cols, 16);
        assert_eq!(track.grid.rows, 8);
    }
}

#[test]
fn production_hold_clamps_at_the_last_frame() {
    // `demo` runs at 8 fps inside a 30 fps timeline, so frames advance every
    // ~3.75 ticks and then clamp: hold never wraps and never reads past `end`.
    let bundle = demo();
    let path = write_timeline("clamp", &production_timeline(SEG2_TICKS));
    let timeline = playback::load(&path, &bundle).expect("timeline must load");
    fs::remove_file(&path).ok();

    let frames: Vec<u32> = (0..SEG2_TICKS)
        .map(|tick| timeline.frame_at("char", tick).expect("in range").frame)
        .collect();

    assert_eq!(frames[0], 0, "tick 0 shows the first frame");
    assert_eq!(frames[3], 0, "tick 3 is still inside frame 0");
    assert_eq!(frames[4], 1, "tick 4 crosses into frame 1");
    assert_eq!(
        frames[SEG2_TICKS as usize - 1],
        2,
        "the tail clamps on the last frame"
    );
    assert!(
        frames.iter().all(|&frame| frame < 3),
        "hold must never index past the unit"
    );
    assert!(
        frames.windows(2).all(|pair| pair[0] <= pair[1]),
        "hold only moves forward, then stays put"
    );
}

#[test]
fn production_replay_digests_are_stable() {
    for (ticks, expected) in [(SEG1_TICKS, SEG1_DIGEST), (SEG2_TICKS, SEG2_DIGEST)] {
        let bundle = demo();
        let path = write_timeline(&format!("digest-{ticks}"), &production_timeline(ticks));

        // Two independent loads: file parsing must not affect the output.
        let first = playback::load(&path, &bundle).expect("timeline must load");
        let second = playback::load(&path, &bundle).expect("timeline must load");
        fs::remove_file(&path).ok();

        let digest = replay_digest(&bundle, &first, "char");
        assert_eq!(
            digest,
            replay_digest(&bundle, &second, "char"),
            "{ticks}-tick replay must be deterministic across loads"
        );
        assert_eq!(
            digest, expected,
            "{ticks}-tick digest drifted; see this file's header before changing it"
        );
    }
}

#[test]
fn file_and_inline_loading_agree() {
    // `playback::load` reads a file, `playback::load_json` takes a string.
    // Both feed the same delivery path; they must not disagree.
    let bundle = demo();
    let json = production_timeline(SEG2_TICKS);
    let path = write_timeline("inline", &json);

    let from_file = playback::load(&path, &bundle).expect("timeline must load");
    fs::remove_file(&path).ok();
    let from_memory = playback::load_json(&json, &bundle).expect("timeline must parse");

    assert_eq!(
        replay_digest(&bundle, &from_file, "char"),
        replay_digest(&bundle, &from_memory, "char")
    );
}
