use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_elymsprism"))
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
        "usage: elymsprism [--version | --help]\n"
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
