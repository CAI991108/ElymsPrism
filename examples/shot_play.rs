//! Play one track of a host-side segment timeline.
//!
//! Several processes can play different tracks of the same timeline. Each
//! player renders its own window; the host writes one shared start epoch after
//! every player has loaded, so all windows share a clock.
//!
//! Usage:
//!   shot_play --bundle <dir> --timeline <file> --track <name>
//!             [--wait-for <start-file>] [--ready <ready-file>]
//!             [--start-at <unix-seconds>] [--hold-ms <ms>]
//!             [--hash | --at <seconds>]
//!
//! `--hash` renders every tick without a terminal and prints one digest, for
//! determinism checks. `--at` renders one tick, for seek checks. Neither mode
//! reads the clock.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use elymsprism::adapter::AnsiAdapter;
use elymsprism::bundle::Bundle;
use elymsprism::playback;
use elymsprism::render::{Framebuffer, PlaybackState, Replayer, Time, Timeline};
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage: shot_play --bundle <dir> --timeline <file> --track <name>
                 [--wait-for <start-file>] [--ready <ready-file>]
                 [--start-at <unix-seconds>] [--hold-ms <ms>]
                 [--hash | --at <seconds>]";

struct Args {
    bundle: PathBuf,
    timeline: PathBuf,
    track: String,
    wait_for: Option<PathBuf>,
    ready: Option<PathBuf>,
    start_at: Option<f64>,
    hold_ms: u64,
    hash: bool,
    at: Option<f64>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("shot_play: {error}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse()?;
    let bundle = Bundle::load(&args.bundle)?;
    let timeline = playback::load(&args.timeline, &bundle)?;
    let track = timeline.track(&args.track).ok_or_else(|| {
        io::Error::other(format!(
            "track '{}' is not in {}",
            args.track,
            args.timeline.display()
        ))
    })?;
    let grid = track.grid;
    let player = Replayer::new(&bundle);

    if let Some(seconds) = args.at {
        let tick = tick_at(&timeline, seconds)?;
        let selected = timeline.frame_at(&args.track, tick)?;
        let mut framebuffer = Framebuffer::new(grid);
        player.render_into(
            &PlaybackState::new(selected.unit, selected.frame),
            Time::from_seconds(seconds),
            &mut framebuffer,
        )?;
        println!(
            "t={seconds:.6} tick={tick} unit={} frame={} sha256={}",
            selected.unit,
            selected.frame,
            hash_frame(&framebuffer)
        );
        return Ok(());
    }

    if args.hash {
        let mut hasher = Sha256::new();
        let mut framebuffer = Framebuffer::new(grid);
        for tick in 0..timeline.ticks {
            let selected = timeline.frame_at(&args.track, tick)?;
            player.render_into(
                &PlaybackState::new(selected.unit, selected.frame),
                Time::from_seconds(tick as f64 / timeline.fps),
                &mut framebuffer,
            )?;
            hasher.update(framebuffer.expand_rgb());
            hasher.update([0u8]);
        }
        println!(
            "track={} ticks={} sha256={}",
            args.track,
            timeline.ticks,
            hex(&hasher.finalize())
        );
        return Ok(());
    }

    let start_at = resolve_start(&args)?;
    let mut framebuffer = Framebuffer::new(grid);
    let mut adapter = AnsiAdapter::new(grid);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    adapter.enter(&mut out)?;

    // Show tick 0 during the pre-roll so a recorder that starts a little early
    // sees the first frame instead of a blank alternate screen.
    let first = timeline.frame_at(&args.track, 0)?;
    player.render_into(
        &PlaybackState::new(first.unit, first.frame),
        Time::ZERO,
        &mut framebuffer,
    )?;
    adapter.present(&framebuffer, &mut out)?;
    out.flush()?;

    wait_until(start_at)?;

    let mut failure = None;
    for tick in 0..timeline.ticks {
        let deadline = start_at + tick as f64 / timeline.fps;
        wait_until(deadline)?;
        let selected = match timeline.frame_at(&args.track, tick) {
            Ok(selected) => selected,
            Err(error) => {
                failure = Some(error);
                break;
            }
        };
        player.render_into(
            &PlaybackState::new(selected.unit, selected.frame),
            Time::from_seconds(tick as f64 / timeline.fps),
            &mut framebuffer,
        )?;
        adapter.present(&framebuffer, &mut out)?;
        out.flush()?;
    }

    thread::sleep(Duration::from_millis(args.hold_ms));
    let left = adapter.leave(&mut out);
    out.flush()?;
    if let Some(error) = failure {
        return Err(error.into());
    }
    left?;
    Ok(())
}

impl Args {
    fn parse() -> Result<Self, Box<dyn std::error::Error>> {
        let mut parsed = Self {
            bundle: PathBuf::new(),
            timeline: PathBuf::new(),
            track: String::new(),
            wait_for: None,
            ready: None,
            start_at: None,
            hold_ms: 500,
            hash: false,
            at: None,
        };
        let mut args = env::args().skip(1);
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--bundle" => parsed.bundle = PathBuf::from(value(&mut args, "--bundle")?),
                "--timeline" => {
                    parsed.timeline = PathBuf::from(value(&mut args, "--timeline")?);
                }
                "--track" => parsed.track = value(&mut args, "--track")?,
                "--wait-for" => {
                    parsed.wait_for = Some(PathBuf::from(value(&mut args, "--wait-for")?));
                }
                "--ready" => parsed.ready = Some(PathBuf::from(value(&mut args, "--ready")?)),
                "--start-at" => {
                    parsed.start_at =
                        Some(parse_f64(&value(&mut args, "--start-at")?, "--start-at")?);
                }
                "--hold-ms" => {
                    parsed.hold_ms = value(&mut args, "--hold-ms")?
                        .parse()
                        .map_err(|_| io::Error::other("--hold-ms expects a whole number"))?;
                }
                "--hash" => parsed.hash = true,
                "--at" => parsed.at = Some(parse_f64(&value(&mut args, "--at")?, "--at")?),
                "--help" | "-h" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                other => {
                    return Err(
                        io::Error::other(format!("unknown argument '{other}'\n{USAGE}")).into(),
                    );
                }
            }
        }

        if parsed.bundle.as_os_str().is_empty() {
            return Err(io::Error::other(format!("--bundle is required\n{USAGE}")).into());
        }
        if parsed.timeline.as_os_str().is_empty() {
            return Err(io::Error::other(format!("--timeline is required\n{USAGE}")).into());
        }
        if parsed.track.is_empty() {
            return Err(io::Error::other(format!("--track is required\n{USAGE}")).into());
        }
        if parsed.wait_for.is_some() && parsed.start_at.is_some() {
            return Err(io::Error::other("use either --wait-for or --start-at, not both").into());
        }
        Ok(parsed)
    }
}

fn value(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    args.next()
        .ok_or_else(|| io::Error::other(format!("{flag} requires a value")).into())
}

fn parse_f64(text: &str, flag: &str) -> Result<f64, Box<dyn std::error::Error>> {
    text.parse()
        .map_err(|_| io::Error::other(format!("{flag} expects a number, got '{text}'")).into())
}

fn resolve_start(args: &Args) -> Result<f64, Box<dyn std::error::Error>> {
    let Some(path) = &args.wait_for else {
        return Ok(args.start_at.unwrap_or_else(now_epoch));
    };

    if let Some(ready) = &args.ready {
        if let Some(parent) = ready.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(ready, b"ready\n")?;
    }

    loop {
        match fs::read_to_string(path) {
            Ok(text) => {
                let text = text.trim();
                if !text.is_empty() {
                    return text.parse().map_err(|_| {
                        io::Error::other(format!(
                            "{}: expected a Unix timestamp, got '{text}'",
                            path.display()
                        ))
                        .into()
                    });
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn wait_until(epoch: f64) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        let remaining = epoch - now_epoch();
        if remaining <= 0.0 {
            return Ok(());
        }
        if remaining > 0.002 {
            thread::sleep(Duration::from_secs_f64((remaining - 0.001).min(0.05)));
        } else {
            std::hint::spin_loop();
        }
    }
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before the Unix epoch")
        .as_secs_f64()
}

fn tick_at(timeline: &Timeline, seconds: f64) -> Result<u64, Box<dyn std::error::Error>> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(
            io::Error::other(format!("seek time must be finite and >= 0, got {seconds}")).into(),
        );
    }
    Ok(((seconds * timeline.fps).floor() as u64).min(timeline.ticks - 1))
}

fn hash_frame(framebuffer: &Framebuffer) -> String {
    let digest = Sha256::digest(framebuffer.expand_rgb());
    hex(&digest)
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
