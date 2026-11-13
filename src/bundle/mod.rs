//! Strict content-bundle parser for contract v2 and v3.
//!
//! The rules come from `docs/CONTRACT.md`:
//!
//! - exact keys everywhere; unknown keys are errors, never ignored;
//! - contract majors 2 and 3 are accepted (v3 adds required `transparency`);
//! - `bundle.json` and `units/<slug>/meta.json` are both read and
//!   cross-checked field by field;
//! - frames are PPM P6, `maxval == 255`, `width == grid.cols`,
//!   `height == grid.rows * 2`, with exactly `width * height * 3` RGB bytes;
//! - unit and bundle SHA-256 use the canonical sequence in §5.
//!
//! Any failure stops the load. There is no best-effort fallback.

mod digest;
mod json;
mod ppm;

use std::collections::BTreeSet;
use std::fmt;
use std::fs::{self, FileType};
use std::path::{Path, PathBuf};

use crate::render::Rgb;

pub use json::Public;
use json::{
    Present, RawBundle, RawGrid, RawPixelFormat, RawTransparency, RawUnitIndex, RawUnitMeta,
};

const SUPPORTED_MAJORS: &[&str] = &["2", "3"];
const KIND: &str = "pixel-frames+ppm-p6";
const FRAME_PATTERN: &str = "frames/%04d.ppm";
const PIXEL_ENCODING: &str = "ppm-p6";
const MAX_FRAMES: u32 = 9999;

/// A parse or contract violation, located at the exact file/field/entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Logical location, always with `/` separators and relative to the bundle
    /// root (for example `units/demo/meta.json.fps` or
    /// `units/demo/frames/0002.ppm`).
    pub location: String,
    /// What is wrong at that location.
    pub message: String,
}

impl Error {
    pub(super) fn new(location: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            location: location.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.location, self.message)
    }
}

impl std::error::Error for Error {}

/// Character grid dimensions, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Grid {
    pub cols: u32,
    pub rows: u32,
}

impl fmt::Display for Grid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}x{}", self.cols, self.rows)
    }
}

/// Pixel layout declared by a unit's `meta.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelFormat {
    pub encoding: String,
    pub maxval: u32,
    pub width: u32,
    pub height: u32,
}

/// Human-readable provenance from `meta.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub repo: String,
    pub note: String,
}

/// One decoded frame. `rgb` is tightly packed RGB, three bytes per pixel.
#[derive(Debug, Clone)]
pub struct Frame {
    /// Frame file name relative to `frames/`, for example `0001.ppm`.
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// SHA-256 of the complete frame file, including its PPM header.
    pub sha256: String,
    pub rgb: Vec<u8>,
}

/// How a unit declares transparent pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transparency {
    /// No transparent pixels (`mode: "none"`, or any v2 unit).
    None,
    /// Exact key-colour transparency (`mode: "key"`).
    Key { color: Rgb },
}

impl Transparency {
    /// Whether `color` is exactly the declared transparent key.
    ///
    /// Matching is exact: no tolerance, no fuzz, no approximate colour.
    pub fn is_transparent(self, color: Rgb) -> bool {
        matches!(self, Self::Key { color: key } if key == color)
    }
}

/// One validated unit, with its frames decoded in memory.
#[derive(Debug, Clone)]
pub struct Unit {
    pub version: String,
    pub slug: String,
    pub grid: Grid,
    pub fps: f64,
    pub public: Public,
    pub license: String,
    pub source: Source,
    pub pixel_format: PixelFormat,
    pub transparency: Transparency,
    /// Verified unit digest.
    pub sha256: String,
    pub frames: Vec<Frame>,
}

/// A fully validated content bundle.
#[derive(Debug, Clone)]
pub struct Bundle {
    pub root: PathBuf,
    pub version: String,
    pub generated_at: String,
    pub generated_by: String,
    pub source_repo: String,
    pub source_commit: Option<String>,
    /// Verified bundle digest.
    pub sha256: String,
    /// Units in manifest order (which need not be slug order).
    pub units: Vec<Unit>,
}

impl Bundle {
    /// Load and verify a bundle directory.
    ///
    /// All files are read and every declared digest is checked against the
    /// bytes on disk. A returned `Bundle` is fully validated; on error no
    /// partial result is exposed.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let root = path.as_ref();
        if !root.is_dir() {
            return Err(Error::new(
                "bundle",
                format!("directory not found: {}", root.display()),
            ));
        }

        let root_entries = read_entries(root, "bundle")?;
        let mut has_manifest = false;
        let mut has_units = false;
        for (name, file_type) in &root_entries {
            match name.as_str() {
                "bundle.json" if file_type.is_file() => has_manifest = true,
                "units" if file_type.is_dir() => has_units = true,
                _ => {
                    return Err(Error::new(
                        "bundle",
                        format!("unexpected entry `{name}` (expected only bundle.json and units/)"),
                    ));
                }
            }
        }
        if !has_manifest {
            return Err(Error::new("bundle", "missing bundle.json"));
        }
        if !has_units {
            return Err(Error::new("bundle", "missing units/ directory"));
        }

        let manifest_file = root.join("bundle.json");
        let manifest_bytes = read_file(&manifest_file, "bundle.json")?;
        let manifest: RawBundle = json::parse(&manifest_bytes, "bundle.json")?;
        let bundle_major = validate_manifest(&manifest)?;

        let units = load_units(root, &manifest, bundle_major)?;

        let unit_pairs = units
            .iter()
            .map(|unit| (unit.slug.clone(), unit.sha256.clone()))
            .collect();
        let bundle_sha = digest::pairs_digest(unit_pairs);
        if bundle_sha != manifest.sha256 {
            return Err(Error::new(
                "bundle.sha256",
                format!(
                    "sha256 mismatch (computed {bundle_sha}, declared {})",
                    manifest.sha256
                ),
            ));
        }

        Ok(Self {
            root: root.to_path_buf(),
            version: manifest.version,
            generated_at: manifest.generated_at,
            generated_by: manifest.generated_by,
            source_repo: manifest.source_repo,
            source_commit: manifest.source_commit.0,
            sha256: bundle_sha,
            units,
        })
    }
}

fn validate_manifest(manifest: &RawBundle) -> Result<&str, Error> {
    let major = validate_version(&manifest.version, "bundle.version")?;
    require_non_empty(&manifest.generated_at, "bundle.generated_at")?;
    require_non_empty(&manifest.generated_by, "bundle.generated_by")?;
    require_non_empty(&manifest.source_repo, "bundle.source_repo")?;
    validate_sha256(&manifest.sha256, "bundle.sha256")?;

    if manifest.units.is_empty() {
        return Err(Error::new(
            "bundle.units",
            "expected a non-empty array with at least one unit",
        ));
    }

    let mut seen = BTreeSet::new();
    for (position, index) in manifest.units.iter().enumerate() {
        let location = format!("bundle.units[{position}]");
        validate_index(index, &location)?;
        if !seen.insert(index.slug.as_str()) {
            return Err(Error::new(
                location,
                format!("duplicate slug `{}`", index.slug),
            ));
        }
    }

    Ok(major)
}

fn validate_index(index: &RawUnitIndex, location: &str) -> Result<(), Error> {
    validate_slug(&index.slug, &field(location, "slug"))?;
    validate_sha256(&index.sha256, &field(location, "sha256"))?;
    validate_grid(&index.grid, &field(location, "grid"))?;
    validate_fps(index.fps, &field(location, "fps"))?;
    validate_frames(index.frames, &field(location, "frames"))?;
    require_non_empty(&index.license, &field(location, "license"))?;
    Ok(())
}

fn validate_transparency(
    raw: &Present<RawTransparency>,
    contract_major: &str,
    location: &str,
) -> Result<Transparency, Error> {
    if contract_major == "2" {
        if raw.present {
            return Err(Error::new(
                location,
                "contract 2 does not allow `transparency`",
            ));
        }
        return Ok(Transparency::None);
    }

    if !raw.present {
        return Err(Error::new(location, "contract 3 requires `transparency`"));
    }
    let Some(transparency) = &raw.value else {
        return Err(Error::new(
            location,
            "contract 3 requires a transparency object, not null",
        ));
    };
    match transparency.mode.as_str() {
        "none" => {
            if transparency.color.is_some() {
                return Err(Error::new(
                    field(location, "color"),
                    "mode `none` must not have `color`",
                ));
            }
            Ok(Transparency::None)
        }
        "key" => {
            let Some(color) = &transparency.color else {
                return Err(Error::new(
                    field(location, "color"),
                    "mode `key` requires an uppercase #RRGGBB color",
                ));
            };
            let color = parse_transparency_color(color, &field(location, "color"))?;
            Ok(Transparency::Key { color })
        }
        other => Err(Error::new(
            field(location, "mode"),
            format!("unknown transparency mode {other:?}"),
        )),
    }
}

fn parse_transparency_color(value: &str, location: &str) -> Result<Rgb, Error> {
    let bytes = value.as_bytes();
    let valid = bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(byte));
    if !valid {
        return Err(Error::new(
            location,
            format!("expected uppercase #RRGGBB, got {value:?}"),
        ));
    }
    let red = u8::from_str_radix(&value[1..3], 16).expect("validated hex");
    let green = u8::from_str_radix(&value[3..5], 16).expect("validated hex");
    let blue = u8::from_str_radix(&value[5..7], 16).expect("validated hex");
    Ok(Rgb::new(red, green, blue))
}

fn validate_meta(
    meta: &RawUnitMeta,
    slug: &str,
    location: &str,
    bundle_version: &str,
    bundle_major: &str,
) -> Result<Transparency, Error> {
    let meta_major = validate_version(&meta.version, &field(location, "version"))?;
    if meta.version != bundle_version {
        return Err(Error::new(
            field(location, "version"),
            format!(
                "must equal bundle.version {:?}, got {:?}",
                bundle_version, meta.version
            ),
        ));
    }
    if meta_major != bundle_major {
        return Err(Error::new(
            field(location, "version"),
            format!(
                "major {:?} does not match bundle major {:?}",
                meta_major, bundle_major
            ),
        ));
    }
    if meta.slug != slug {
        return Err(Error::new(
            field(location, "slug"),
            format!("`{}` does not match directory `{slug}`", meta.slug),
        ));
    }
    if meta.kind != KIND {
        return Err(Error::new(
            field(location, "kind"),
            format!(
                "contract {bundle_major} allows only {:?}, got {:?}",
                KIND, meta.kind
            ),
        ));
    }
    validate_grid(&meta.grid, &field(location, "grid"))?;
    validate_fps(meta.fps, &field(location, "fps"))?;
    validate_frames(meta.frames, &field(location, "frames"))?;
    if meta.frame_pattern != FRAME_PATTERN {
        return Err(Error::new(
            field(location, "frame_pattern"),
            format!(
                "contract {bundle_major} allows only {:?}, got {:?}",
                FRAME_PATTERN, meta.frame_pattern
            ),
        ));
    }
    validate_pixel_format(
        &meta.pixel_format,
        &meta.grid,
        &field(location, "pixel_format"),
        bundle_major,
    )?;
    require_non_empty(&meta.license, &field(location, "license"))?;
    validate_sha256(&meta.sha256, &field(location, "sha256"))?;
    validate_transparency(
        &meta.transparency,
        bundle_major,
        &field(location, "transparency"),
    )
}

fn validate_grid(grid: &RawGrid, location: &str) -> Result<(), Error> {
    if grid.cols == 0 {
        return Err(Error::new(
            field(location, "cols"),
            "expected a positive integer",
        ));
    }
    if grid.rows == 0 {
        return Err(Error::new(
            field(location, "rows"),
            "expected a positive integer",
        ));
    }
    Ok(())
}

fn validate_fps(fps: f64, location: &str) -> Result<(), Error> {
    if !fps.is_finite() || fps <= 0.0 {
        return Err(Error::new(
            location,
            format!("expected a finite number > 0, got {fps}"),
        ));
    }
    Ok(())
}

fn validate_frames(frames: u32, location: &str) -> Result<(), Error> {
    if frames == 0 {
        return Err(Error::new(location, "expected a positive integer"));
    }
    if frames > MAX_FRAMES {
        return Err(Error::new(
            location,
            format!("frame names are four-digit; maximum is {MAX_FRAMES}"),
        ));
    }
    Ok(())
}

fn validate_pixel_format(
    pixel_format: &RawPixelFormat,
    grid: &RawGrid,
    location: &str,
    contract_major: &str,
) -> Result<(), Error> {
    if pixel_format.encoding != PIXEL_ENCODING {
        return Err(Error::new(
            field(location, "encoding"),
            format!(
                "contract {contract_major} allows only {:?}, got {:?}",
                PIXEL_ENCODING, pixel_format.encoding
            ),
        ));
    }
    if pixel_format.maxval != 255 {
        return Err(Error::new(
            field(location, "maxval"),
            format!(
                "contract {contract_major} allows only 255, got {}",
                pixel_format.maxval
            ),
        ));
    }
    if pixel_format.width != grid.cols {
        return Err(Error::new(
            field(location, "width"),
            format!(
                "must equal grid.cols ({}), got {}",
                grid.cols, pixel_format.width
            ),
        ));
    }
    let expected_height = grid.rows.checked_mul(2).ok_or_else(|| {
        Error::new(
            field(location, "height"),
            format!("grid.rows ({}) * 2 overflows u32", grid.rows),
        )
    })?;
    if pixel_format.height != expected_height {
        return Err(Error::new(
            field(location, "height"),
            format!(
                "must equal grid.rows * 2 ({expected_height}), got {}",
                pixel_format.height
            ),
        ));
    }
    Ok(())
}

fn validate_version<'a>(version: &'a str, location: &str) -> Result<&'a str, Error> {
    let Some((major, minor)) = version.split_once('.') else {
        return Err(Error::new(
            location,
            format!("expected MAJOR.MINOR, got {version:?}"),
        ));
    };
    let well_formed = !major.is_empty()
        && !minor.is_empty()
        && major.bytes().all(|byte| byte.is_ascii_digit())
        && minor.bytes().all(|byte| byte.is_ascii_digit());
    if !well_formed {
        return Err(Error::new(
            location,
            format!("expected MAJOR.MINOR, got {version:?}"),
        ));
    }
    if !SUPPORTED_MAJORS.contains(&major) {
        return Err(Error::new(
            location,
            format!(
                "contract {version} is not supported; this build supports contract 2.x and 3.x"
            ),
        ));
    }
    Ok(major)
}

fn validate_slug(slug: &str, location: &str) -> Result<(), Error> {
    let bytes = slug.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= 64
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-');
    if !valid {
        return Err(Error::new(
            location,
            format!("expected `[a-z0-9][a-z0-9-]*` with length 1..=64, got `{slug}`"),
        ));
    }
    Ok(())
}

fn validate_sha256(value: &str, location: &str) -> Result<(), Error> {
    let valid = value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !valid {
        return Err(Error::new(
            location,
            format!("expected 64 lowercase hexadecimal characters, got `{value}`"),
        ));
    }
    Ok(())
}

fn require_non_empty(value: &str, location: &str) -> Result<(), Error> {
    if value.is_empty() {
        return Err(Error::new(location, "expected a non-empty string"));
    }
    Ok(())
}

fn load_units(root: &Path, manifest: &RawBundle, bundle_major: &str) -> Result<Vec<Unit>, Error> {
    let units_dir = root.join("units");
    let entries = read_entries(&units_dir, "units")?;

    let mut actual = BTreeSet::new();
    for (name, file_type) in &entries {
        if !file_type.is_dir() {
            return Err(Error::new("units", format!("`{name}` is not a directory")));
        }
        actual.insert(name.as_str());
    }

    let expected: BTreeSet<&str> = manifest
        .units
        .iter()
        .map(|index| index.slug.as_str())
        .collect();
    for &name in &actual {
        if !expected.contains(name) {
            return Err(Error::new(
                "units",
                format!("unexpected unit directory `{name}` (not listed in bundle.json)"),
            ));
        }
    }
    for &slug in &expected {
        if !actual.contains(slug) {
            return Err(Error::new(
                format!("units/{slug}"),
                "unit directory not found",
            ));
        }
    }

    let mut units = Vec::with_capacity(manifest.units.len());
    for index in &manifest.units {
        units.push(load_unit(root, index, &manifest.version, bundle_major)?);
    }
    Ok(units)
}

fn load_unit(
    root: &Path,
    index: &RawUnitIndex,
    bundle_version: &str,
    bundle_major: &str,
) -> Result<Unit, Error> {
    let slug = index.slug.as_str();
    let unit_location = format!("units/{slug}");
    let unit_dir = root.join("units").join(slug);

    let entries = read_entries(&unit_dir, &unit_location)?;
    let mut has_meta = false;
    let mut has_frames = false;
    for (name, file_type) in &entries {
        match name.as_str() {
            "meta.json" if file_type.is_file() => has_meta = true,
            "frames" if file_type.is_dir() => has_frames = true,
            _ => {
                return Err(Error::new(
                    &unit_location,
                    format!("unexpected entry `{name}` (expected only meta.json and frames/)"),
                ));
            }
        }
    }
    if !has_meta {
        return Err(Error::new(&unit_location, "missing meta.json"));
    }
    if !has_frames {
        return Err(Error::new(&unit_location, "missing frames/ directory"));
    }

    let meta_location = format!("units/{slug}/meta.json");
    let meta_bytes = read_file(&unit_dir.join("meta.json"), &meta_location)?;
    let meta: RawUnitMeta = json::parse(&meta_bytes, &meta_location)?;
    let transparency = validate_meta(&meta, slug, &meta_location, bundle_version, bundle_major)?;
    cross_check(index, &meta, &unit_location)?;

    let frames_location = format!("units/{slug}/frames");
    let frame_entries = read_entries(&unit_dir.join("frames"), &frames_location)?;
    let expected_names: Vec<String> = (1..=meta.frames)
        .map(|number| format!("{number:04}.ppm"))
        .collect();
    let expected_set: BTreeSet<&str> = expected_names.iter().map(String::as_str).collect();

    let mut actual_names = BTreeSet::new();
    for (name, file_type) in &frame_entries {
        if !file_type.is_file() {
            return Err(Error::new(
                &frames_location,
                format!("`{name}` is not a regular file"),
            ));
        }
        if !expected_set.contains(name.as_str()) {
            return Err(Error::new(
                &frames_location,
                format!("unexpected file `{name}`"),
            ));
        }
        actual_names.insert(name.as_str());
    }
    for name in &expected_names {
        if !actual_names.contains(name.as_str()) {
            return Err(Error::new(
                &frames_location,
                format!("missing frame `{name}` (meta.frames={})", meta.frames),
            ));
        }
    }

    let frames_dir = unit_dir.join("frames");
    let mut frames = Vec::with_capacity(expected_names.len());
    for name in &expected_names {
        let frame_location = format!("{frames_location}/{name}");
        let frame_bytes = read_file(&frames_dir.join(name), &frame_location)?;
        let ppm = ppm::parse(&frame_location, &frame_bytes)?;
        if ppm.width != meta.pixel_format.width || ppm.height != meta.pixel_format.height {
            return Err(Error::new(
                &frame_location,
                format!(
                    "PPM header is {}x{}, but pixel_format declares {}x{}",
                    ppm.width, ppm.height, meta.pixel_format.width, meta.pixel_format.height
                ),
            ));
        }

        frames.push(Frame {
            name: name.clone(),
            width: ppm.width,
            height: ppm.height,
            sha256: digest::sha256_hex(&frame_bytes),
            rgb: ppm.pixels,
        });
    }

    let frame_pairs = frames
        .iter()
        .map(|frame| (frame.name.clone(), frame.sha256.clone()))
        .collect();
    let unit_sha = digest::pairs_digest(frame_pairs);
    if unit_sha != index.sha256 {
        return Err(Error::new(
            &unit_location,
            format!(
                "sha256 mismatch (computed {unit_sha}, declared {})",
                index.sha256
            ),
        ));
    }

    Ok(Unit {
        version: meta.version,
        slug: slug.to_owned(),
        grid: Grid {
            cols: meta.grid.cols,
            rows: meta.grid.rows,
        },
        fps: meta.fps,
        public: meta.public,
        license: meta.license,
        source: Source {
            repo: meta.source.repo,
            note: meta.source.note,
        },
        pixel_format: PixelFormat {
            encoding: meta.pixel_format.encoding,
            maxval: meta.pixel_format.maxval,
            width: meta.pixel_format.width,
            height: meta.pixel_format.height,
        },
        transparency,
        sha256: unit_sha,
        frames,
    })
}

fn cross_check(index: &RawUnitIndex, meta: &RawUnitMeta, location: &str) -> Result<(), Error> {
    if index.grid != meta.grid {
        return Err(Error::new(
            location,
            format!(
                "bundle index grid={} does not match meta.json grid={}",
                display_grid(&index.grid),
                display_grid(&meta.grid)
            ),
        ));
    }
    if index.fps != meta.fps {
        return Err(Error::new(
            location,
            format!(
                "bundle index fps={} does not match meta.json fps={}",
                index.fps, meta.fps
            ),
        ));
    }
    if index.frames != meta.frames {
        return Err(Error::new(
            location,
            format!(
                "bundle index frames={} does not match meta.json frames={}",
                index.frames, meta.frames
            ),
        ));
    }
    if index.public != meta.public {
        return Err(Error::new(
            location,
            format!(
                "bundle index public={} does not match meta.json public={}",
                index.public, meta.public
            ),
        ));
    }
    if index.license != meta.license {
        return Err(Error::new(
            location,
            format!(
                "bundle index license=`{}` does not match meta.json license=`{}`",
                index.license, meta.license
            ),
        ));
    }
    if index.sha256 != meta.sha256 {
        return Err(Error::new(
            location,
            format!(
                "bundle index sha256={} does not match meta.json sha256={}",
                index.sha256, meta.sha256
            ),
        ));
    }
    Ok(())
}

fn display_grid(grid: &RawGrid) -> String {
    format!("{}x{}", grid.cols, grid.rows)
}

fn field(location: &str, name: &str) -> String {
    format!("{location}.{name}")
}

fn read_file(path: &Path, location: &str) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(|error| Error::new(location, error.to_string()))
}

fn read_entries(dir: &Path, location: &str) -> Result<Vec<(String, FileType)>, Error> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).map_err(|error| Error::new(location, error.to_string()))? {
        let entry = entry.map_err(|error| Error::new(location, error.to_string()))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::new(location, "entry name is not valid UTF-8"))?;
        let file_type = entry
            .file_type()
            .map_err(|error| Error::new(location, error.to_string()))?;
        entries.push((name, file_type));
    }
    entries.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    Ok(entries)
}
