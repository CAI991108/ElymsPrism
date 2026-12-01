//! Pure segment timeline: playback tick -> (unit, frame).
//!
//! A timeline is host-owned shot data, not part of the bundle contract. It is
//! a pure mapping, so the render core never reads a clock: the host turns wall
//! time into a tick, and the timeline turns the tick into a playable frame.
//!
//! One timeline holds several tracks. Each track is one independent window;
//! all tracks share the same tick space, which is how several windows can play
//! different units against one shot.

use std::fmt;

use crate::bundle::Grid;

/// How a segment uses its frame range when the segment outlasts the range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Play the range once, then hold the last frame until the segment ends.
    Hold,
    /// Loop the range until the segment ends.
    Loop,
}

/// One segment of a track: a tick window plus a frame range.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// Unit slug.
    pub unit: String,
    /// First frame (inclusive).
    pub start: u32,
    /// One past the last frame (exclusive).
    pub end: u32,
    /// First tick (inclusive).
    pub t0: u64,
    /// One past the last tick (exclusive).
    pub t1: u64,
    pub fill: Fill,
    /// Sampling rate of the unit, resolved from the bundle.
    pub unit_fps: f64,
}

impl Segment {
    /// Number of frames in the segment's range.
    pub fn range(&self) -> u32 {
        self.end - self.start
    }
}

/// One track: a contiguous sequence of segments covering `[0, ticks)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub name: String,
    /// Grid shared by every unit on this track.
    pub grid: Grid,
    pub segments: Vec<Segment>,
}

/// A pure timeline over one or more tracks.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    /// Playback ticks per second.
    pub fps: f64,
    /// Total ticks; the playable tick range is `[0, ticks)`.
    pub ticks: u64,
    pub tracks: Vec<Track>,
}

/// The frame selected at one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRef<'a> {
    pub unit: &'a str,
    pub frame: u32,
}

/// A timeline failure, located at the track, segment, or field that caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineError {
    location: String,
    message: String,
}

impl TimelineError {
    pub fn new(location: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            location: location.into(),
            message: message.into(),
        }
    }

    pub fn location(&self) -> &str {
        &self.location
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for TimelineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.location, self.message)
    }
}

impl std::error::Error for TimelineError {}

impl Timeline {
    /// Find a track by name.
    pub fn track(&self, name: &str) -> Option<&Track> {
        self.tracks.iter().find(|track| track.name == name)
    }

    /// The tick a seek to `seconds` lands on.
    ///
    /// Floor, then clamp to the last tick: seeking past the end shows the final
    /// frame rather than failing. Negative or non-finite input is an error, not
    /// a silent zero. Nothing here reads a clock.
    pub fn tick_at(&self, seconds: f64) -> Result<u64, TimelineError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TimelineError::new(
                "seek",
                format!("time must be finite and >= 0, got {seconds}"),
            ));
        }
        let tick = (seconds * self.fps).floor() as u64;
        Ok(tick.min(self.ticks - 1))
    }

    /// The frame for `track` at `tick`.
    ///
    /// `tick` must be in `[0, ticks)`. The same timeline and tick always return
    /// the same unit and frame; nothing here reads a clock or the environment.
    pub fn frame_at(&self, track_name: &str, tick: u64) -> Result<FrameRef<'_>, TimelineError> {
        if !self.fps.is_finite() || self.fps <= 0.0 {
            return Err(TimelineError::new(
                "timeline",
                format!("fps must be finite and > 0, got {}", self.fps),
            ));
        }
        if tick >= self.ticks {
            return Err(TimelineError::new(
                "timeline",
                format!("tick {tick} is out of range [0, {})", self.ticks),
            ));
        }
        let track = self.track(track_name).ok_or_else(|| {
            TimelineError::new("timeline", format!("unknown track '{track_name}'"))
        })?;
        let segment = track
            .segments
            .iter()
            .find(|segment| segment.t0 <= tick && tick < segment.t1)
            .ok_or_else(|| {
                TimelineError::new(
                    format!("track '{}'", track.name),
                    format!("no segment covers tick {tick}"),
                )
            })?;

        let range = u64::from(segment.range());
        if range == 0 {
            return Err(TimelineError::new(
                format!("track '{}' segment '{}'", track.name, segment.unit),
                format!("frame range {}..{} is empty", segment.start, segment.end),
            ));
        }

        let local_ticks = tick - segment.t0;
        let local_seconds = local_ticks as f64 / self.fps;
        // The epsilon keeps an exact frame boundary from falling back to the
        // previous frame when the multiplication rounds down (for example
        // 30 ticks at 1/30 s then multiplied by 30).
        let offset = (local_seconds * segment.unit_fps + 1e-9).floor() as u64;
        let local_frame = match segment.fill {
            Fill::Hold => offset.min(range - 1),
            Fill::Loop => offset % range,
        };

        Ok(FrameRef {
            unit: &segment.unit,
            frame: segment.start + local_frame as u32,
        })
    }
}
