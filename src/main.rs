use std::process::ExitCode;

use elymsprism::VERSION;
use elymsprism::bundle::Bundle;

const USAGE: &str = "usage: elymsprism [--version | --help | check <bundle-dir>]";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") | Some("-V") => {
            println!("elymsprism {VERSION}");
            ExitCode::SUCCESS
        }
        Some("--help") | Some("-h") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("check") => match args.next() {
            Some(dir) if args.next().is_none() => check(&dir),
            _ => {
                eprintln!("check requires exactly one bundle directory");
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        Some(other) => {
            eprintln!("unknown argument: {other}");
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check(dir: &str) -> ExitCode {
    match Bundle::load(dir) {
        Ok(bundle) => {
            for unit in &bundle.units {
                println!(
                    "unit {}: {} frame(s), {}x{} px, sha256 {} OK",
                    unit.slug,
                    unit.frames.len(),
                    unit.pixel_format.width,
                    unit.pixel_format.height,
                    unit.sha256
                );
            }
            let frame_count: usize = bundle.units.iter().map(|unit| unit.frames.len()).sum();
            println!(
                "OK: {} unit(s), {} frame(s), contract {}, bundle sha256 {}",
                bundle.units.len(),
                frame_count,
                bundle.version,
                bundle.sha256
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("FAIL: {error}");
            ExitCode::from(1)
        }
    }
}
