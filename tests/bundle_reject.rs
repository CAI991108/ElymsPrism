//! Strictness tests: each case starts from `fixtures/bundle`, changes one
//! thing in a temporary copy, and asserts the parser's exact location. The
//! four core negative cases are unknown field, missing frame, changed frame
//! byte, and unsupported contract major; the rest cover the other strictness
//! rules in CONTRACT.md §6. Committed fixtures never carry `public: false`;
//! that state is exercised only in a temporary copy.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use elymsprism::bundle::{Bundle, Error, Public};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempBundle {
    path: PathBuf,
}

impl TempBundle {
    fn from_fixture(fixture: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "elymsprism-bundle-test-{}-{}-{fixture}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&path);
        copy_dir(&fixture_path(fixture), &path);
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn read(&self, relative: &str) -> Vec<u8> {
        fs::read(self.path.join(relative)).expect("read temporary bundle file")
    }

    fn write(&self, relative: &str, bytes: &[u8]) {
        fs::write(self.path.join(relative), bytes).expect("write temporary bundle file");
    }

    fn edit_text(&self, relative: &str, old: &str, new: &str) {
        let text = String::from_utf8(self.read(relative)).expect("fixture JSON is UTF-8");
        assert!(text.contains(old), "fixture does not contain `{old}`");
        self.write(relative, text.replacen(old, new, 1).as_bytes());
    }
}

impl Drop for TempBundle {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("create temporary bundle directory");
    for entry in fs::read_dir(source).expect("read fixture directory") {
        let entry = entry.expect("read fixture entry");
        let target = destination.join(entry.file_name());
        if entry.file_type().expect("fixture file type").is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy fixture file");
        }
    }
}

fn load_error(bundle: &TempBundle) -> Error {
    Bundle::load(bundle.path()).expect_err("tampered bundle must be rejected")
}

fn assert_rejected(bundle: &TempBundle, location: &str, message_fragment: &str) -> Error {
    let error = load_error(bundle);
    assert_eq!(
        error.location, location,
        "unexpected error location for {error}"
    );
    assert!(
        error.message.contains(message_fragment),
        "error message `{}` does not contain `{message_fragment}`",
        error.message
    );
    error
}

#[test]
fn unknown_field_in_bundle_json_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "  \"version\": \"2.0\",\n",
        "  \"version\": \"2.0\",\n  \"extra\": true,\n",
    );
    assert_rejected(&bundle, "bundle.json", "unknown field `extra`");
}

#[test]
fn missing_frame_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    fs::remove_file(bundle.path().join("units/demo/frames/0003.ppm"))
        .expect("remove fixture frame");
    assert_rejected(
        &bundle,
        "units/demo/frames",
        "missing frame `0003.ppm` (meta.frames=3)",
    );
}

#[test]
fn changed_frame_byte_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    let relative = "units/demo/frames/0002.ppm";
    let mut bytes = bundle.read(relative);
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    bundle.write(relative, &bytes);
    assert_rejected(&bundle, "units/demo", "sha256 mismatch");
}

#[test]
fn unsupported_major_is_rejected() {
    for version in ["1.0", "4.0"] {
        let bundle = TempBundle::from_fixture("bundle");
        bundle.edit_text(
            "bundle.json",
            "  \"version\": \"2.0\",\n",
            &format!("  \"version\": \"{version}\",\n"),
        );
        let error = assert_rejected(&bundle, "bundle.version", "supports contract 2.x and 3.x");
        assert!(
            error
                .message
                .contains(&format!("contract {version} is not supported")),
            "error should name the rejected version: {error}"
        );
    }
}

#[test]
fn index_meta_mismatch_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text("units/demo/meta.json", "  \"fps\": 8,\n", "  \"fps\": 7,\n");
    assert_rejected(
        &bundle,
        "units/demo",
        "bundle index fps=8 does not match meta.json fps=7",
    );
}

#[test]
fn duplicate_json_key_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "  \"version\": \"2.0\",\n",
        "  \"version\": \"2.0\",\n  \"version\": \"2.0\",\n",
    );
    assert_rejected(&bundle, "bundle.json", "duplicate field `version`");
}

#[test]
fn missing_public_is_rejected_instead_of_defaulting() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text("bundle.json", "      \"public\": null,\n", "");
    assert_rejected(&bundle, "bundle.json", "missing field `public`");
}

#[test]
fn public_must_be_true_false_or_null() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "      \"public\": null,\n",
        "      \"public\": \"true\",\n",
    );
    assert_rejected(&bundle, "bundle.json", "invalid type: string");
}

#[test]
fn public_false_is_preserved_and_not_publishable() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "      \"public\": null,\n",
        "      \"public\": false,\n",
    );
    bundle.edit_text(
        "units/demo/meta.json",
        "  \"public\": null,\n",
        "  \"public\": false,\n",
    );

    let bundle = Bundle::load(bundle.path()).expect("public:false is valid contract v2");
    assert_eq!(bundle.units[0].public, Public::False);
    assert!(!bundle.units[0].public.is_publishable());
}

#[test]
fn missing_source_commit_is_rejected_instead_of_defaulting() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text("bundle.json", "  \"source_commit\": null,\n", "");
    assert_rejected(&bundle, "bundle.json", "missing field `source_commit`");
}

#[test]
fn floating_point_frame_count_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "      \"frames\": 3,\n",
        "      \"frames\": 3.0,\n",
    );
    assert_rejected(&bundle, "bundle.json", "invalid type: floating point `3.0`");
}

#[test]
fn extra_frame_file_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    let source = bundle.path().join("units/demo/frames/0001.ppm");
    let extra = bundle.path().join("units/demo/frames/0004.ppm");
    fs::copy(source, extra).expect("copy fixture frame");
    assert_rejected(&bundle, "units/demo/frames", "unexpected file `0004.ppm`");
}

#[test]
fn extra_bundle_root_entry_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.write("notes.txt", b"synthetic note\n");
    assert_rejected(&bundle, "bundle", "unexpected entry `notes.txt`");
}

#[test]
fn ppm_dimensions_must_match_meta() {
    let bundle = TempBundle::from_fixture("bundle");
    let mut ppm = b"P6\n15 16\n255\n".to_vec();
    ppm.resize(ppm.len() + 15 * 16 * 3, 0);
    bundle.write("units/demo/frames/0001.ppm", &ppm);
    assert_rejected(
        &bundle,
        "units/demo/frames/0001.ppm",
        "PPM header is 15x16, but pixel_format declares 16x16",
    );
}

#[test]
fn unknown_field_in_meta_json_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "units/demo/meta.json",
        "  \"version\": \"2.0\",\n",
        "  \"version\": \"2.0\",\n  \"extra\": true,\n",
    );
    assert_rejected(&bundle, "units/demo/meta.json", "unknown field `extra`");
}

#[test]
fn unsupported_major_in_meta_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "units/demo/meta.json",
        "  \"version\": \"2.0\",\n",
        "  \"version\": \"4.0\",\n",
    );
    assert_rejected(
        &bundle,
        "units/demo/meta.json.version",
        "supports contract 2.x and 3.x",
    );
}

#[test]
fn meta_version_must_equal_bundle_version() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "units/demo/meta.json",
        "  \"version\": \"2.0\",\n",
        "  \"version\": \"3.0\",\n",
    );
    assert_rejected(
        &bundle,
        "units/demo/meta.json.version",
        "must equal bundle.version",
    );
}

#[test]
fn index_meta_frame_count_mismatch_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "units/demo/meta.json",
        "  \"frames\": 3,\n",
        "  \"frames\": 2,\n",
    );
    assert_rejected(
        &bundle,
        "units/demo",
        "bundle index frames=3 does not match meta.json frames=2",
    );
}

#[test]
fn appended_ppm_byte_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    let relative = "units/demo/frames/0001.ppm";
    let mut bytes = bundle.read(relative);
    bytes.push(0);
    bundle.write(relative, &bytes);
    assert_rejected(
        &bundle,
        "units/demo/frames/0001.ppm",
        "unexpected trailing data",
    );
}

#[test]
fn ppm_maxval_must_be_255() {
    let bundle = TempBundle::from_fixture("bundle");
    let mut ppm = b"P6\n16 16\n254\n".to_vec();
    ppm.resize(ppm.len() + 16 * 16 * 3, 0);
    bundle.write("units/demo/frames/0001.ppm", &ppm);
    assert_rejected(
        &bundle,
        "units/demo/frames/0001.ppm",
        "maxval must be 255, got 254",
    );
}

#[test]
fn bundle_digest_mismatch_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "bundle.json",
        "61ed23ac9f7e6da5afd549714dd29bcf6718c407e9b05b364b76f3ce66b2185a",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );
    assert_rejected(&bundle, "bundle.sha256", "sha256 mismatch");
}

#[test]
fn v3_missing_transparency_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text(
        "units/keyed-demo/meta.json",
        r##"  "transparency": {
    "mode": "key",
    "color": "#FF00FF"
  },
"##,
        "",
    );
    assert_rejected(
        &bundle,
        "units/keyed-demo/meta.json.transparency",
        "requires",
    );
}

#[test]
fn v2_meta_with_transparency_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle");
    bundle.edit_text(
        "units/demo/meta.json",
        r#"  "sha256":"#,
        r#"  "transparency": {
    "mode": "none"
  },
  "sha256":"#,
    );
    assert_rejected(
        &bundle,
        "units/demo/meta.json.transparency",
        "does not allow",
    );
}

#[test]
fn v3_unknown_transparency_mode_is_rejected() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text(
        "units/keyed-demo/meta.json",
        r#""mode": "key""#,
        r#""mode": "magenta""#,
    );
    assert_rejected(
        &bundle,
        "units/keyed-demo/meta.json.transparency.mode",
        "unknown transparency mode",
    );
}

#[test]
fn v3_key_color_must_be_uppercase() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text("units/keyed-demo/meta.json", "#FF00FF", "#ff00ff");
    assert_rejected(
        &bundle,
        "units/keyed-demo/meta.json.transparency.color",
        "uppercase",
    );
}

#[test]
fn v3_none_must_not_have_color() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text(
        "units/solid-demo/meta.json",
        r#""mode": "none""#,
        r##""mode": "none",
    "color": "#FF00FF""##,
    );
    assert_rejected(
        &bundle,
        "units/solid-demo/meta.json.transparency.color",
        "must not have",
    );
}

#[test]
fn v3_key_requires_color() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text(
        "units/keyed-demo/meta.json",
        r##"    "mode": "key",
    "color": "#FF00FF"
"##,
        r##"    "mode": "key"
"##,
    );
    assert_rejected(
        &bundle,
        "units/keyed-demo/meta.json.transparency.color",
        "requires",
    );
}

#[test]
fn v3_meta_version_must_equal_bundle_version() {
    let bundle = TempBundle::from_fixture("bundle-key");
    bundle.edit_text(
        "units/keyed-demo/meta.json",
        "\"version\": \"3.0\"",
        "\"version\": \"2.0\"",
    );
    assert_rejected(
        &bundle,
        "units/keyed-demo/meta.json.version",
        "must equal bundle.version",
    );
}
