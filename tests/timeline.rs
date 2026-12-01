//! Segment timeline acceptance tests.
//!
//! The timeline is host-side data; these tests use the synthetic multi-unit
//! fixture so no real content is involved. They cover tick boundaries,
//! hold/loop fill, validation, and deterministic replay.

use std::path::{Path, PathBuf};

use elymsprism::bundle::{Bundle, Grid};
use elymsprism::playback;
use elymsprism::render::{
    Fill, Framebuffer, PlaybackState, Replayer, Segment, Time, Timeline, Track,
};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn multi() -> Bundle {
    Bundle::load(fixture("bundle-multi")).expect("fixtures/bundle-multi must parse")
}

const TIMELINE_JSON: &str = r#"{
  "version": 1,
  "fps": 4,
  "ticks": 20,
  "tracks": [
    {
      "name": "zeta",
      "segments": [
        {"unit": "zeta", "start": 0, "end": 3, "t0": 0, "t1": 8, "fill": "hold"},
        {"unit": "zeta", "start": 0, "end": 3, "t0": 8, "t1": 20, "fill": "loop"}
      ]
    },
    {
      "name": "alpha",
      "segments": [
        {"unit": "alpha", "start": 0, "end": 2, "t0": 0, "t1": 20, "fill": "loop"}
      ]
    }
  ]
}"#;

fn zeta_track() -> Track {
    Track {
        name: "zeta".to_owned(),
        grid: Grid { cols: 5, rows: 3 },
        segments: vec![
            Segment {
                unit: "zeta".to_owned(),
                start: 0,
                end: 3,
                t0: 0,
                t1: 8,
                fill: Fill::Hold,
                unit_fps: 2.0,
            },
            Segment {
                unit: "zeta".to_owned(),
                start: 0,
                end: 3,
                t0: 8,
                t1: 20,
                fill: Fill::Loop,
                unit_fps: 2.0,
            },
        ],
    }
}

fn alpha_track() -> Track {
    Track {
        name: "alpha".to_owned(),
        grid: Grid { cols: 8, rows: 4 },
        segments: vec![Segment {
            unit: "alpha".to_owned(),
            start: 0,
            end: 2,
            t0: 0,
            t1: 20,
            fill: Fill::Loop,
            unit_fps: 4.0,
        }],
    }
}

#[test]
fn hold_clamps_and_loop_wraps_on_exact_boundaries() {
    let timeline = Timeline {
        fps: 4.0,
        ticks: 20,
        tracks: vec![zeta_track(), alpha_track()],
    };

    let expected = [
        0, 0, 1, 1, 2, 2, 2, 2, // hold: frames 0..3, then hold frame 2
        0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 2, 2, // loop: frames 0..3 wrap
    ];
    for (tick, expected_frame) in expected.iter().enumerate() {
        let selected = timeline
            .frame_at("zeta", tick as u64)
            .expect("zeta tick must resolve");
        assert_eq!(selected.unit, "zeta");
        assert_eq!(
            selected.frame, *expected_frame,
            "tick {tick} must select frame {expected_frame}"
        );
    }

    for tick in 0..20u64 {
        let selected = timeline
            .frame_at("alpha", tick)
            .expect("alpha tick must resolve");
        assert_eq!(selected.unit, "alpha");
        assert_eq!(
            selected.frame,
            (tick % 2) as u32,
            "alpha with 4 fps sampling on a 4 fps timeline advances one frame per tick"
        );
    }
}

#[test]
fn frame_at_rejects_unknown_tracks_and_ticks_past_the_end() {
    let timeline = Timeline {
        fps: 4.0,
        ticks: 20,
        tracks: vec![zeta_track()],
    };

    let error = timeline.frame_at("nope", 0).expect_err("unknown track");
    assert!(error.to_string().contains("unknown track 'nope'"));

    let error = timeline.frame_at("zeta", 20).expect_err("tick past end");
    assert!(error.to_string().contains("out of range"));
}

#[test]
fn loader_resolves_units_and_tracks() {
    let timeline = playback::load_json(TIMELINE_JSON, &multi()).expect("timeline must load");

    assert_eq!(timeline.fps, 4.0);
    assert_eq!(timeline.ticks, 20);
    assert_eq!(timeline.tracks.len(), 2);

    let zeta = timeline.track("zeta").expect("zeta track");
    assert_eq!(zeta.grid, Grid { cols: 5, rows: 3 });
    assert_eq!(zeta.segments.len(), 2);
    assert_eq!(zeta.segments[0].unit_fps, 2.0);
    assert_eq!(zeta.segments[1].fill, Fill::Loop);

    let alpha = timeline.track("alpha").expect("alpha track");
    assert_eq!(alpha.grid, Grid { cols: 8, rows: 4 });
    assert_eq!(alpha.segments[0].unit_fps, 4.0);
}

#[test]
fn loader_rejects_a_gap_between_segments() {
    let json = TIMELINE_JSON.replacen("\"t0\": 8", "\"t0\": 9", 1);
    let error = playback::load_json(&json, &multi()).expect_err("gap must be rejected");
    let text = error.to_string();
    assert!(text.contains("contiguous"), "{text}");
    assert!(text.contains("previous end is 8"), "{text}");
}

#[test]
fn loader_rejects_unknown_units() {
    let json = TIMELINE_JSON.replacen("\"unit\": \"zeta\"", "\"unit\": \"nope\"", 1);
    let error = playback::load_json(&json, &multi()).expect_err("unknown unit must be rejected");
    let text = error.to_string();
    assert!(text.contains("unknown unit 'nope'"), "{text}");
    assert!(text.contains("tracks[0].segments[0]"), "{text}");
}

#[test]
fn loader_rejects_frame_ranges_past_the_unit() {
    let json = TIMELINE_JSON.replacen("\"end\": 3", "\"end\": 4", 1);
    let error = playback::load_json(&json, &multi()).expect_err("frame range must be rejected");
    let text = error.to_string();
    assert!(
        text.contains("exceeds unit 'zeta' with 3 frame(s)"),
        "{text}"
    );
}

#[test]
fn loader_rejects_mixed_grids_on_one_track() {
    let json = r#"{
      "version": 1,
      "fps": 4,
      "ticks": 20,
      "tracks": [
        {
          "name": "mixed",
          "segments": [
            {"unit": "zeta", "start": 0, "end": 3, "t0": 0, "t1": 8, "fill": "hold"},
            {"unit": "alpha", "start": 0, "end": 2, "t0": 8, "t1": 20, "fill": "loop"}
          ]
        }
      ]
    }"#;
    let error = playback::load_json(json, &multi()).expect_err("mixed grids must be rejected");
    let text = error.to_string();
    assert!(
        text.contains("grid 8x4 does not match track grid 5x3"),
        "{text}"
    );
}

#[test]
fn loader_rejects_a_short_timeline() {
    let json = TIMELINE_JSON.replacen("\"t1\": 20", "\"t1\": 19", 1);
    let error = playback::load_json(&json, &multi()).expect_err("short timeline must be rejected");
    let text = error.to_string();
    assert!(text.contains("must cover all 20 ticks"), "{text}");
}

#[test]
fn same_tick_renders_the_same_bytes() {
    let bundle = multi();
    let timeline = playback::load_json(TIMELINE_JSON, &bundle).expect("timeline must load");
    let player = Replayer::new(&bundle);
    let track = timeline.track("zeta").expect("zeta track");
    let mut framebuffer = Framebuffer::new(track.grid);

    for tick in [0u64, 7, 8, 19] {
        let selected = timeline.frame_at("zeta", tick).expect("tick must resolve");
        let state = PlaybackState::new(selected.unit, selected.frame);
        let time = Time::from_seconds(tick as f64 / timeline.fps);

        player
            .render_into(&state, time, &mut framebuffer)
            .expect("first render");
        let first = framebuffer.expand_rgb();

        player
            .render_into(&state, time, &mut framebuffer)
            .expect("second render");
        assert_eq!(
            first,
            framebuffer.expand_rgb(),
            "tick {tick} must be stable"
        );
    }
}

#[test]
fn seek_floors_to_a_tick_and_clamps_past_the_end() {
    // TIMELINE_JSON is 4 fps × 20 ticks.
    let timeline = playback::load_json(TIMELINE_JSON, &multi()).expect("timeline must load");

    // Exact tick boundaries and the interior of a tick.
    assert_eq!(timeline.tick_at(0.0).expect("in range"), 0);
    assert_eq!(timeline.tick_at(0.24).expect("inside tick 0"), 0);
    assert_eq!(timeline.tick_at(0.25).expect("tick 1"), 1);
    assert_eq!(timeline.tick_at(0.74).expect("inside tick 2"), 2);
    assert_eq!(timeline.tick_at(4.75).expect("last tick"), 19);

    // Past the end clamps to the final tick instead of failing.
    assert_eq!(timeline.tick_at(5.0).expect("clamps"), 19);
    assert_eq!(timeline.tick_at(1_000_000.0).expect("clamps"), 19);
}

#[test]
fn seek_rejects_negative_and_non_finite_times() {
    let timeline = playback::load_json(TIMELINE_JSON, &multi()).expect("timeline must load");

    for bad in [-0.001, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let error = timeline.tick_at(bad).expect_err("must reject");
        assert_eq!(error.location(), "seek");
        assert!(
            error.message().contains("finite and >= 0"),
            "unexpected message for {bad}: {}",
            error.message()
        );
    }
}
