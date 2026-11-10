//! Strict PPM P6 decoding for contract v2.
//!
//! Only the form the contract allows is accepted: `P6`, three decimal header
//! values, `maxval == 255`, then exactly `width * height * 3` raster bytes.
//! Comments and whitespace follow the PPM header rules, but exactly one
//! whitespace byte separates `maxval` from the raster so payload bytes are
//! never swallowed.

use super::Error;

pub(super) struct Ppm {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: Vec<u8>,
}

pub(super) fn parse(location: &str, bytes: &[u8]) -> Result<Ppm, Error> {
    if bytes.len() < 2 || &bytes[..2] != b"P6" {
        let magic = &bytes[..bytes.len().min(2)];
        return Err(Error::new(
            location,
            format!("not a P6 PPM (magic {:?})", String::from_utf8_lossy(magic)),
        ));
    }

    let mut offset = 2;
    let Some(&separator) = bytes.get(offset) else {
        return Err(Error::new(location, "truncated PPM header after magic"));
    };
    if !separator.is_ascii_whitespace() {
        return Err(Error::new(location, "expected whitespace after P6 magic"));
    }
    offset += 1;

    skip_whitespace_and_comments(bytes, &mut offset);
    let width = read_u32(bytes, &mut offset, location, "width")?;
    require_separator(bytes, &mut offset, location, "width")?;
    skip_whitespace_and_comments(bytes, &mut offset);
    let height = read_u32(bytes, &mut offset, location, "height")?;
    require_separator(bytes, &mut offset, location, "height")?;
    skip_whitespace_and_comments(bytes, &mut offset);
    let maxval = read_u32(bytes, &mut offset, location, "maxval")?;

    let Some(&separator) = bytes.get(offset) else {
        return Err(Error::new(location, "truncated PPM header after maxval"));
    };
    if !separator.is_ascii_whitespace() {
        return Err(Error::new(location, "expected whitespace after maxval"));
    }
    offset += 1;

    if width == 0 {
        return Err(Error::new(location, "width must be positive"));
    }
    if height == 0 {
        return Err(Error::new(location, "height must be positive"));
    }
    if maxval != 255 {
        return Err(Error::new(
            location,
            format!("maxval must be 255, got {maxval}"),
        ));
    }

    let raster_len = u64::from(width) * u64::from(height) * 3;
    let expected_len = offset as u64 + raster_len;
    let actual_len = bytes.len() as u64;
    if actual_len < expected_len {
        return Err(Error::new(
            location,
            format!(
                "truncated raster: expected {raster_len} pixel bytes after {offset} header bytes, file has {actual_len} bytes"
            ),
        ));
    }
    if actual_len > expected_len {
        return Err(Error::new(
            location,
            format!(
                "unexpected trailing data: file has {actual_len} bytes, expected {expected_len} ({offset} header + {raster_len} raster)"
            ),
        ));
    }

    Ok(Ppm {
        width,
        height,
        pixels: bytes[offset..].to_vec(),
    })
}

fn read_u32(bytes: &[u8], offset: &mut usize, location: &str, field: &str) -> Result<u32, Error> {
    let start = *offset;
    let mut value = 0u32;
    while let Some(&byte) = bytes.get(*offset) {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = u32::from(byte - b'0');
        value = value
            .checked_mul(10)
            .and_then(|current| current.checked_add(digit))
            .ok_or_else(|| {
                Error::new(
                    location,
                    format!("PPM {field} does not fit in an unsigned 32-bit integer"),
                )
            })?;
        *offset += 1;
    }
    if *offset == start {
        return Err(Error::new(
            location,
            format!("expected an unsigned decimal {field} in the PPM header"),
        ));
    }
    Ok(value)
}

fn require_separator(
    bytes: &[u8],
    offset: &mut usize,
    location: &str,
    field: &str,
) -> Result<(), Error> {
    match bytes.get(*offset) {
        Some(byte) if byte.is_ascii_whitespace() => {
            *offset += 1;
            Ok(())
        }
        Some(_) => Err(Error::new(
            location,
            format!("expected whitespace after PPM {field}"),
        )),
        None => Err(Error::new(
            location,
            format!("truncated PPM header after {field}"),
        )),
    }
}

fn skip_whitespace_and_comments(bytes: &[u8], offset: &mut usize) {
    loop {
        while let Some(&byte) = bytes.get(*offset) {
            if !byte.is_ascii_whitespace() {
                break;
            }
            *offset += 1;
        }

        if bytes.get(*offset) == Some(&b'#') {
            while let Some(&byte) = bytes.get(*offset) {
                *offset += 1;
                if byte == b'\n' {
                    break;
                }
            }
            continue;
        }

        break;
    }
}
