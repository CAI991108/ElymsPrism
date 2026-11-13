//! Golden tests for the reference fixtures.
//!
//! The digests below are the exact values printed by
//! `python3 tools/check_bundle.py`; the CLI prints the same lines, and CI
//! diffs the two outputs.

use std::path::{Path, PathBuf};

use elymsprism::bundle::{Bundle, Grid, Public, Transparency};
use elymsprism::render::Rgb;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

#[test]
fn single_unit_fixture_matches_golden_digests() {
    let bundle = Bundle::load(fixture("bundle")).expect("fixtures/bundle must parse");

    assert_eq!(bundle.version, "2.0");
    assert_eq!(bundle.generated_at, "2026-11-09T23:59:00+08:00");
    assert_eq!(bundle.generated_by, "project-elyms/tools/funnel (fixture)");
    assert_eq!(
        bundle.source_repo,
        "https://github.com/CAI991108/Project-Elyms"
    );
    assert_eq!(bundle.source_commit, None);
    assert_eq!(
        bundle.sha256,
        "61ed23ac9f7e6da5afd549714dd29bcf6718c407e9b05b364b76f3ce66b2185a"
    );
    assert_eq!(bundle.units.len(), 1);

    let unit = &bundle.units[0];
    assert_eq!(unit.slug, "demo");
    assert_eq!(unit.version, "2.0");
    assert_eq!(unit.grid, Grid { cols: 16, rows: 8 });
    assert_eq!(unit.fps, 8.0);
    assert_eq!(unit.public, Public::Undecided);
    assert!(!unit.public.is_publishable());
    assert_eq!(unit.license, "self-made");
    assert_eq!(
        unit.sha256,
        "c29344538f29ec3656b907331b9a29c4ab6d42e02455e5f288b778d860899086"
    );
    assert_eq!(unit.pixel_format.encoding, "ppm-p6");
    assert_eq!(unit.pixel_format.maxval, 255);
    assert_eq!(unit.pixel_format.width, 16);
    assert_eq!(unit.pixel_format.height, 16);
    assert_eq!(unit.frames.len(), 3);

    for (position, frame) in unit.frames.iter().enumerate() {
        assert_eq!(frame.name, format!("{:04}.ppm", position + 1));
        assert_eq!(frame.width, 16);
        assert_eq!(frame.height, 16);
        assert_eq!(frame.rgb.len(), 16 * 16 * 3);
        assert_eq!(frame.sha256.len(), 64);
    }
}

#[test]
fn multi_unit_fixture_covers_public_states_and_sorted_bundle_digest() {
    let bundle = Bundle::load(fixture("bundle-multi")).expect("fixtures/bundle-multi must parse");

    // The manifest deliberately lists zeta before alpha. Bundle digests sort
    // by slug, so the declared digest is over alpha then zeta.
    assert_eq!(
        bundle
            .units
            .iter()
            .map(|unit| unit.slug.as_str())
            .collect::<Vec<_>>(),
        ["zeta", "alpha"]
    );
    assert_eq!(
        bundle.sha256,
        "8ace9c3b4780ad846fda5c4439e2d10585a8672f1665ba73b3d5eae385fd3da2"
    );
    assert_eq!(bundle.units.len(), 2);
    assert_eq!(
        bundle
            .units
            .iter()
            .map(|unit| unit.frames.len())
            .sum::<usize>(),
        5
    );

    let zeta = &bundle.units[0];
    assert_eq!(zeta.slug, "zeta");
    assert_eq!(zeta.grid, Grid { cols: 5, rows: 3 });
    assert_eq!(zeta.fps, 2.0);
    assert_eq!(zeta.public, Public::Undecided);
    assert!(!zeta.public.is_publishable());
    assert_eq!(zeta.frames.len(), 3);
    assert_eq!(zeta.pixel_format.width, 5);
    assert_eq!(zeta.pixel_format.height, 6);

    let alpha = &bundle.units[1];
    assert_eq!(alpha.slug, "alpha");
    assert_eq!(alpha.grid, Grid { cols: 8, rows: 4 });
    assert_eq!(alpha.fps, 4.0);
    assert_eq!(alpha.public, Public::True);
    assert!(alpha.public.is_publishable());
    assert_eq!(alpha.frames.len(), 2);
    assert_eq!(alpha.pixel_format.width, 8);
    assert_eq!(alpha.pixel_format.height, 8);
}

#[test]
fn v3_fixture_exposes_transparency_modes() {
    let bundle = Bundle::load(fixture("bundle-key")).expect("fixtures/bundle-key must parse");

    assert_eq!(bundle.version, "3.0");
    assert_eq!(
        bundle.sha256,
        "75b867b9e0b35af6ade9bc9cdab80a1efc55dd8389fee5b3b2664b874ea2312a"
    );
    assert_eq!(bundle.units.len(), 2);
    assert_eq!(
        bundle.units[0].transparency,
        Transparency::Key {
            color: Rgb::new(255, 0, 255)
        }
    );
    assert_eq!(bundle.units[1].transparency, Transparency::None);
    assert_eq!(
        bundle
            .units
            .iter()
            .map(|unit| unit.frames.len())
            .sum::<usize>(),
        5
    );
}

#[test]
fn publish_path_accepts_only_true() {
    assert!(Public::True.is_publishable());
    assert!(!Public::False.is_publishable());
    assert!(!Public::Undecided.is_publishable());
}
