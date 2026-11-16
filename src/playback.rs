//! Host-side segment timeline files.
//!
//! The bundle contract describes pixels; it does not describe playback. A shot
//! timeline is a host-owned JSON file passed to the player next to a bundle.
//! This module validates that file against a loaded [`Bundle`] and resolves the
//! unit fps/grid before building the pure [`Timeline`].
//!
//! File shape (version 1):
//!
//! ```json
//! {
//!   "version": 1,
//!   "fps": 30,
//!   "ticks": 584,
//!   "tracks": [
//!     {
//!       "name": "char-1",
//!       "segments": [
//!         {"unit": "pose-01-idle", "start": 0, "end": 90,
//!          "t0": 0, "t1": 90, "fill": "hold"},
//!         {"unit": "pose-01-talk", "start": 0, "end": 180,
//!          "t0": 90, "t1": 584, "fill": "loop"}
//!       ]
//!     }
//!   ]
//! }
//! ```
//!
//! `t0`/`t1` are playback ticks; `start`/`end` are unit frame indices. Tracks
//! must cover every tick exactly once and every unit on a track must share the
//! same grid, because one terminal window cannot resize mid-shot.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::bundle::{Bundle, Grid};
use crate::render::{Fill, Segment, Timeline, TimelineError, Track};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTimeline {
    version: u32,
    fps: f64,
    ticks: u64,
    tracks: Vec<RawTrack>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrack {
    name: String,
    segments: Vec<RawSegment>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSegment {
    unit: String,
    start: u32,
    end: u32,
    t0: u64,
    t1: u64,
    fill: RawFill,
}

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RawFill {
    Hold,
    Loop,
}

impl From<RawFill> for Fill {
    fn from(fill: RawFill) -> Self {
        match fill {
            RawFill::Hold => Self::Hold,
            RawFill::Loop => Self::Loop,
        }
    }
}

/// Read and validate a timeline file against `bundle`.
pub fn load(path: impl AsRef<Path>, bundle: &Bundle) -> Result<Timeline, TimelineError> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).map_err(|error| {
        TimelineError::new(
            path.display().to_string(),
            format!("cannot read timeline: {error}"),
        )
    })?;
    load_json(&text, bundle).map_err(|error| {
        TimelineError::new(
            format!("{}: {}", path.display(), error.location()),
            error.message().to_owned(),
        )
    })
}

/// Validate an in-memory timeline JSON document against `bundle`.
pub fn load_json(json: &str, bundle: &Bundle) -> Result<Timeline, TimelineError> {
    let raw: RawTimeline = serde_json::from_str(json)
        .map_err(|error| TimelineError::new("timeline", format!("invalid JSON: {error}")))?;

    if raw.version != 1 {
        return Err(TimelineError::new(
            "timeline.version",
            format!("expected 1, got {}", raw.version),
        ));
    }
    if !raw.fps.is_finite() || raw.fps <= 0.0 {
        return Err(TimelineError::new(
            "timeline.fps",
            format!("expected a finite number > 0, got {}", raw.fps),
        ));
    }
    if raw.ticks == 0 {
        return Err(TimelineError::new(
            "timeline.ticks",
            "expected a positive tick count",
        ));
    }
    if raw.tracks.is_empty() {
        return Err(TimelineError::new(
            "timeline.tracks",
            "expected at least one track",
        ));
    }

    let mut tracks = Vec::with_capacity(raw.tracks.len());
    for (index, raw_track) in raw.tracks.iter().enumerate() {
        let track_location = format!("timeline.tracks[{index}]");
        if raw_track.name.is_empty() {
            return Err(TimelineError::new(
                format!("{track_location}.name"),
                "track name must not be empty",
            ));
        }
        if tracks
            .iter()
            .any(|track: &Track| track.name == raw_track.name)
        {
            return Err(TimelineError::new(
                format!("{track_location}.name"),
                format!("duplicate track name '{}'", raw_track.name),
            ));
        }
        if raw_track.segments.is_empty() {
            return Err(TimelineError::new(
                format!("{track_location}.segments"),
                "expected at least one segment",
            ));
        }

        let mut segments = Vec::with_capacity(raw_track.segments.len());
        let mut grid: Option<Grid> = None;
        let mut cursor = 0u64;

        for (segment_index, raw_segment) in raw_track.segments.iter().enumerate() {
            let segment_location = format!("{track_location}.segments[{segment_index}]");
            let unit = bundle
                .units
                .iter()
                .find(|unit| unit.slug == raw_segment.unit)
                .ok_or_else(|| {
                    TimelineError::new(
                        format!("{segment_location}.unit"),
                        format!("unknown unit '{}'", raw_segment.unit),
                    )
                })?;

            if raw_segment.start >= raw_segment.end {
                return Err(TimelineError::new(
                    segment_location.clone(),
                    format!(
                        "frame range {}..{} must satisfy start < end",
                        raw_segment.start, raw_segment.end
                    ),
                ));
            }
            if raw_segment.end as usize > unit.frames.len() {
                return Err(TimelineError::new(
                    segment_location.clone(),
                    format!(
                        "frame range {}..{} exceeds unit '{}' with {} frame(s)",
                        raw_segment.start,
                        raw_segment.end,
                        unit.slug,
                        unit.frames.len()
                    ),
                ));
            }
            if raw_segment.t0 != cursor {
                return Err(TimelineError::new(
                    format!("{segment_location}.t0"),
                    format!(
                        "segments must be contiguous: previous end is {cursor}, this t0 is {}",
                        raw_segment.t0
                    ),
                ));
            }
            if raw_segment.t1 <= raw_segment.t0 {
                return Err(TimelineError::new(
                    segment_location.clone(),
                    format!(
                        "tick range {}..{} must satisfy t0 < t1",
                        raw_segment.t0, raw_segment.t1
                    ),
                ));
            }
            if raw_segment.t1 > raw.ticks {
                return Err(TimelineError::new(
                    format!("{segment_location}.t1"),
                    format!(
                        "tick {} is past the timeline end {}",
                        raw_segment.t1, raw.ticks
                    ),
                ));
            }
            match grid {
                Some(grid) if grid != unit.grid => {
                    return Err(TimelineError::new(
                        segment_location.clone(),
                        format!(
                            "unit '{}' grid {} does not match track grid {}",
                            unit.slug, unit.grid, grid
                        ),
                    ));
                }
                None => grid = Some(unit.grid),
                _ => {}
            }

            segments.push(Segment {
                unit: raw_segment.unit.clone(),
                start: raw_segment.start,
                end: raw_segment.end,
                t0: raw_segment.t0,
                t1: raw_segment.t1,
                fill: raw_segment.fill.into(),
                unit_fps: unit.fps,
            });
            cursor = raw_segment.t1;
        }

        if cursor != raw.ticks {
            return Err(TimelineError::new(
                format!("{track_location}.segments"),
                format!(
                    "segments must cover all {} ticks, last t1 is {cursor}",
                    raw.ticks
                ),
            ));
        }

        tracks.push(Track {
            name: raw_track.name.clone(),
            grid: grid.expect("non-empty segments set the grid"),
            segments,
        });
    }

    Ok(Timeline {
        fps: raw.fps,
        ticks: raw.ticks,
        tracks,
    })
}
