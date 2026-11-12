#!/usr/bin/env python3
"""Content bundle conformance checker (CONTRACT.md v2 + v3). Standard library only.

Usage:  python tools/check_bundle.py <bundle-dir>
Exit 0 = conformant. Anything else = first failure, reported, nothing repaired.
"""

import hashlib
import json
import os
import re
import sys

SUPPORTED_MAJOR = {"2", "3"}

BUNDLE_KEYS = {"version", "generated_at", "generated_by", "source_repo",
               "source_commit", "units", "sha256"}
INDEX_KEYS = {"slug", "sha256", "grid", "fps", "frames", "public", "license"}
META_KEYS_COMMON = {"version", "slug", "kind", "grid", "fps", "frames",
                    "frame_pattern", "pixel_format", "public", "license",
                    "source", "sha256"}
META_KEYS = {
    "2": META_KEYS_COMMON,
    # v3 adds the mandatory transparency declaration (CONTRACT §3.1).
    "3": META_KEYS_COMMON | {"transparency"},
}
PIXEL_KEYS = {"encoding", "maxval", "width", "height"}
SOURCE_KEYS = {"repo", "note"}
TRANSPARENCY_KEYS = {"none": {"mode"}, "key": {"mode", "color"}}

SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
FRAME_RE = re.compile(r"^([0-9]{4})\.ppm$")
COLOR_RE = re.compile(r"^#[0-9A-F]{6}$")


class Fail(Exception):
    pass


def die(msg):
    raise Fail(msg)


def is_int(v):
    return isinstance(v, int) and not isinstance(v, bool)


def exact_keys(obj, allowed, where):
    if not isinstance(obj, dict):
        die("%s: expected object, got %s" % (where, type(obj).__name__))
    unknown = sorted(set(obj) - allowed)
    missing = sorted(allowed - set(obj))
    if unknown:
        die("%s: unknown field(s) %s" % (where, unknown))
    if missing:
        die("%s: missing field(s) %s" % (where, missing))


def check_version(v, where):
    if not isinstance(v, str) or not re.match(r"^[0-9]+\.[0-9]+$", v):
        die("%s: version must be 'MAJOR.MINOR', got %r" % (where, v))
    major = v.split(".")[0]
    if major not in SUPPORTED_MAJOR:
        die("%s: contract %s not supported (this build supports %s)"
            % (where, v, ", ".join(sorted(SUPPORTED_MAJOR))))
    return major


def check_hex(v, where):
    if not isinstance(v, str) or not HEX64_RE.match(v):
        die("%s: expected 64 lowercase hex chars, got %r" % (where, v))


def check_grid(v, where):
    exact_keys(v, {"cols", "rows"}, where)
    if not is_int(v["cols"]) or v["cols"] <= 0:
        die("%s.cols: expected positive integer" % where)
    if not is_int(v["rows"]) or v["rows"] <= 0:
        die("%s.rows: expected positive integer" % where)


def check_fps(v, where):
    if isinstance(v, bool) or not isinstance(v, (int, float)) or v <= 0:
        die("%s: expected positive number, got %r" % (where, v))


def load_json(path, where):
    try:
        with open(path, encoding="utf-8") as fh:
            return json.load(fh)
    except FileNotFoundError:
        die("%s: file not found: %s" % (where, path))
    except json.JSONDecodeError as exc:
        die("%s: invalid JSON: %s" % (where, exc))


def sha_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def digest_pairs(pairs):
    h = hashlib.sha256()
    for name, value in pairs:
        h.update(("%s %s\n" % (name, value)).encode("utf-8"))
    return h.hexdigest()


def ppm_header(path):
    with open(path, "rb") as fh:
        head = fh.read(256)
    if head[:2] != b"P6":
        die("%s: not a P6 PPM (magic %r)" % (path, head[:2]))
    i = 2
    toks = []
    while len(toks) < 3:
        while i < len(head) and head[i:i + 1].isspace():
            i += 1
        if i < len(head) and head[i:i + 1] == b"#":
            while i < len(head) and head[i:i + 1] != b"\n":
                i += 1
            continue
        j = i
        while j < len(head) and not head[j:j + 1].isspace():
            j += 1
        if j == i:
            die("%s: truncated PPM header" % path)
        toks.append(head[i:j])
        i = j
    if i >= len(head) or not head[i:i + 1].isspace():
        die("%s: malformed PPM header" % path)
    return int(toks[0]), int(toks[1]), int(toks[2]), i + 1


def check_unit_index(idx, where):
    exact_keys(idx, INDEX_KEYS, where)
    slug = idx["slug"]
    if not isinstance(slug, str) or not SLUG_RE.match(slug):
        die("%s.slug: invalid %r" % (where, slug))
    check_hex(idx["sha256"], where + ".sha256")
    check_grid(idx["grid"], where + ".grid")
    check_fps(idx["fps"], where + ".fps")
    if not is_int(idx["frames"]) or idx["frames"] <= 0:
        die("%s.frames: expected positive integer" % where)
    if not (isinstance(idx["public"], bool) or idx["public"] is None):
        die("%s.public: expected true, false or null" % where)
    if not isinstance(idx["license"], str) or not idx["license"]:
        die("%s.license: expected non-empty string" % where)
    return slug


def check_transparency(value, where):
    if not isinstance(value, dict):
        die("%s: expected object, got %s" % (where, type(value).__name__))
    mode = value.get("mode")
    if mode not in TRANSPARENCY_KEYS:
        die("%s.mode: expected 'none' or 'key', got %r" % (where, mode))
    exact_keys(value, TRANSPARENCY_KEYS[mode], where)
    if mode == "key" and not COLOR_RE.match(value["color"]):
        die("%s.color: expected uppercase '#RRGGBB', got %r" % (where, value["color"]))


def check_unit_meta(meta, slug, where, major, bundle_version):
    exact_keys(meta, META_KEYS[major], where)
    check_version(meta["version"], where + ".version")
    if meta["version"] != bundle_version:
        die("%s.version: %r does not match bundle.version %r"
            % (where, meta["version"], bundle_version))
    if meta["slug"] != slug:
        die("%s.slug: %r does not match directory %r" % (where, meta["slug"], slug))
    if meta["kind"] != "pixel-frames+ppm-p6":
        die("%s.kind: unsupported %r" % (where, meta["kind"]))
    check_grid(meta["grid"], where + ".grid")
    check_fps(meta["fps"], where + ".fps")
    if not is_int(meta["frames"]) or meta["frames"] <= 0:
        die("%s.frames: expected positive integer" % where)
    if meta["frame_pattern"] != "frames/%04d.ppm":
        die("%s.frame_pattern: contract %s allows only 'frames/%%04d.ppm'"
            % (where, major))
    pf = meta["pixel_format"]
    exact_keys(pf, PIXEL_KEYS, where + ".pixel_format")
    if pf["encoding"] != "ppm-p6":
        die("%s.pixel_format.encoding: contract %s allows only 'ppm-p6'"
            % (where, major))
    if pf["maxval"] != 255:
        die("%s.pixel_format.maxval: contract %s allows only 255" % (where, major))
    if pf["width"] != meta["grid"]["cols"]:
        die("%s.pixel_format.width: must equal grid.cols" % where)
    if pf["height"] != meta["grid"]["rows"] * 2:
        die("%s.pixel_format.height: must equal grid.rows * 2" % where)
    if not (isinstance(meta["public"], bool) or meta["public"] is None):
        die("%s.public: expected true, false or null" % where)
    if not isinstance(meta["license"], str) or not meta["license"]:
        die("%s.license: expected non-empty string" % where)
    exact_keys(meta["source"], SOURCE_KEYS, where + ".source")
    if major == "3":
        check_transparency(meta["transparency"], where + ".transparency")
    check_hex(meta["sha256"], where + ".sha256")


def main(argv):
    if len(argv) != 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    root = argv[1]
    if not os.path.isdir(root):
        die("bundle dir not found: %s" % root)

    bundle = load_json(os.path.join(root, "bundle.json"), "bundle.json")
    exact_keys(bundle, BUNDLE_KEYS, "bundle")
    major = check_version(bundle["version"], "bundle.version")
    if not isinstance(bundle["source_repo"], str) or not bundle["source_repo"]:
        die("bundle.source_repo: expected non-empty string")
    if bundle["source_commit"] is not None and not isinstance(bundle["source_commit"], str):
        die("bundle.source_commit: expected string or null")
    if not isinstance(bundle["units"], list) or not bundle["units"]:
        die("bundle.units: expected non-empty array")
    check_hex(bundle["sha256"], "bundle.sha256")

    seen = set()
    pairs = []
    total_frames = 0
    for n, idx in enumerate(bundle["units"]):
        where = "bundle.units[%d]" % n
        slug = check_unit_index(idx, where)
        if slug in seen:
            die("%s: duplicate slug %r" % (where, slug))
        seen.add(slug)

        udir = os.path.join(root, "units", slug)
        if not os.path.isdir(udir):
            die("%s: unit dir not found: %s" % (where, udir))
        meta = load_json(os.path.join(udir, "meta.json"), "units/%s/meta.json" % slug)
        check_unit_meta(meta, slug, "units/%s/meta.json" % slug, major,
                        bundle["version"])

        for field in ("grid", "fps", "frames", "public", "license", "sha256"):
            if meta[field] != idx[field]:
                die("units/%s: meta.%s does not match bundle index (meta=%r index=%r)"
                    % (slug, field, meta[field], idx[field]))

        fdir = os.path.join(udir, "frames")
        if not os.path.isdir(fdir):
            die("units/%s: frames dir not found" % slug)
        names = sorted(f for f in os.listdir(fdir) if FRAME_RE.match(f))
        extra = sorted(set(os.listdir(fdir)) - set(names))
        if extra:
            die("units/%s: unexpected file(s) in frames/: %s" % (slug, extra))
        if len(names) != meta["frames"]:
            die("units/%s: meta.frames=%d but found %d frame(s)"
                % (slug, meta["frames"], len(names)))
        expected = ["%04d.ppm" % (i + 1) for i in range(meta["frames"])]
        if names != expected:
            die("units/%s: frame names are not contiguous 0001..%04d"
                % (slug, meta["frames"]))

        width = meta["pixel_format"]["width"]
        height = meta["pixel_format"]["height"]
        fpairs = []
        for name in names:
            path = os.path.join(fdir, name)
            w, h, maxval, offset = ppm_header(path)
            if (w, h, maxval) != (width, height, 255):
                die("units/%s/%s: header %dx%d maxval=%d, expected %dx%d maxval=255"
                    % (slug, name, w, h, maxval, width, height))
            want = offset + w * h * 3
            got = os.path.getsize(path)
            if got != want:
                die("units/%s/%s: %d bytes, expected %d" % (slug, name, got, want))
            fpairs.append((name, sha_file(path)))
        unit_sha = digest_pairs(fpairs)
        if unit_sha != idx["sha256"]:
            die("units/%s: sha256 mismatch (computed %s, index %s)"
                % (slug, unit_sha, idx["sha256"]))
        pairs.append((slug, unit_sha))
        total_frames += len(names)
        print("unit %s: %d frame(s), %dx%d px, sha256 %s OK"
              % (slug, len(names), width, height, unit_sha))

    bundle_sha = digest_pairs(sorted(pairs))
    if bundle_sha != bundle["sha256"]:
        die("bundle: sha256 mismatch (computed %s, declared %s)"
            % (bundle_sha, bundle["sha256"]))

    print("OK: %d unit(s), %d frame(s), contract %s, bundle sha256 %s"
          % (len(bundle["units"]), total_frames, bundle["version"], bundle_sha))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv))
    except Fail as exc:
        print("FAIL: %s" % exc, file=sys.stderr)
        sys.exit(1)
