use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_elymsprism"))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

#[test]
fn version_prints_crate_version() {
    let out = bin().arg("--version").output().expect("run elymsprism");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        format!("elymsprism {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn help_prints_usage() {
    let out = bin().arg("--help").output().expect("run elymsprism");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        "usage: elymsprism [--version | --help | check <bundle-dir>]\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn unknown_argument_exits_with_code_2() {
    let out = bin().arg("--nope").output().expect("run elymsprism");
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .expect("utf-8 stderr")
            .contains("unknown argument: --nope")
    );
}

#[test]
fn check_prints_the_same_summary_as_the_reference_checker() {
    let out = bin()
        .arg("check")
        .arg(fixture("bundle"))
        .output()
        .expect("run elymsprism check");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        concat!(
            "unit demo: 3 frame(s), 16x16 px, sha256 ",
            "c29344538f29ec3656b907331b9a29c4ab6d42e02455e5f288b778d860899086",
            " OK\n",
            "OK: 1 unit(s), 3 frame(s), contract 2.0, bundle sha256 ",
            "61ed23ac9f7e6da5afd549714dd29bcf6718c407e9b05b364b76f3ce66b2185a",
            "\n"
        )
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn check_prints_multi_unit_summary_in_manifest_order() {
    let out = bin()
        .arg("check")
        .arg(fixture("bundle-multi"))
        .output()
        .expect("run elymsprism check");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        concat!(
            "unit zeta: 3 frame(s), 5x6 px, sha256 ",
            "9011e70108ed2c0d1a77f412e675cd0c5986d1a354c7fada70461991a801169f",
            " OK\n",
            "unit alpha: 2 frame(s), 8x8 px, sha256 ",
            "1244d0588998e32d7fb3abff80757b12b37d19366e4608e8f4e7fb79312ff672",
            " OK\n",
            "OK: 2 unit(s), 5 frame(s), contract 2.0, bundle sha256 ",
            "8ace9c3b4780ad846fda5c4439e2d10585a8672f1665ba73b3d5eae385fd3da2",
            "\n"
        )
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn check_prints_v3_summary_matching_the_checker() {
    let out = bin()
        .arg("check")
        .arg(fixture("bundle-key"))
        .output()
        .expect("run elymsprism check");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).expect("utf-8 stdout"),
        concat!(
            "unit keyed-demo: 3 frame(s), 8x8 px, sha256 ",
            "15805b957115318a2320b0e6842da0f64248e748e8c62d911519f22aa8afb26a",
            " OK\n",
            "unit solid-demo: 2 frame(s), 4x4 px, sha256 ",
            "82017066251d0a1645d48d59f3ab75c8d3dc373677c90ee3357d2b1c063edcd1",
            " OK\n",
            "OK: 2 unit(s), 5 frame(s), contract 3.0, bundle sha256 ",
            "75b867b9e0b35af6ade9bc9cdab80a1efc55dd8389fee5b3b2664b874ea2312a",
            "\n"
        )
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn check_without_directory_exits_with_code_2() {
    let out = bin().arg("check").output().expect("run elymsprism check");
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .expect("utf-8 stderr")
            .contains("check requires exactly one bundle directory")
    );
}

#[test]
fn check_missing_directory_exits_with_code_1() {
    let out = bin()
        .arg("check")
        .arg(fixture("does-not-exist"))
        .output()
        .expect("run elymsprism check");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .expect("utf-8 stderr")
            .contains("FAIL: bundle: directory not found")
    );
}
