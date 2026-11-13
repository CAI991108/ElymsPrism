//! Wire types for contract v2 and v3.
//!
//! `deny_unknown_fields` makes every struct exact: an extra key is an error,
//! and serde's derive also rejects duplicate keys. `public` and
//! `source_commit` need hand-written visitors so that JSON `null` stays
//! distinct from a missing field. Contract v3 adds a required (but nullable on
//! the wire) `transparency` object; `Present<T>` records whether the field
//! was present so v2 can reject it and v3 can require it.

use std::fmt;

use serde::Deserialize;
use serde::de::{self, DeserializeOwned, Deserializer, Visitor};

use super::Error;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawBundle {
    pub(super) version: String,
    pub(super) generated_at: String,
    pub(super) generated_by: String,
    pub(super) source_repo: String,
    pub(super) source_commit: NullableString,
    pub(super) units: Vec<RawUnitIndex>,
    pub(super) sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawUnitIndex {
    pub(super) slug: String,
    pub(super) sha256: String,
    pub(super) grid: RawGrid,
    pub(super) fps: f64,
    pub(super) frames: u32,
    pub(super) public: Public,
    pub(super) license: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawUnitMeta {
    pub(super) version: String,
    pub(super) slug: String,
    pub(super) kind: String,
    pub(super) grid: RawGrid,
    pub(super) fps: f64,
    pub(super) frames: u32,
    pub(super) frame_pattern: String,
    pub(super) pixel_format: RawPixelFormat,
    pub(super) public: Public,
    pub(super) license: String,
    pub(super) source: RawSource,
    #[serde(default)]
    pub(super) transparency: Present<RawTransparency>,
    pub(super) sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawGrid {
    pub(super) cols: u32,
    pub(super) rows: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawPixelFormat {
    pub(super) encoding: String,
    pub(super) maxval: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSource {
    pub(super) repo: String,
    pub(super) note: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawTransparency {
    pub(super) mode: String,
    pub(super) color: Option<String>,
}

/// A field whose presence matters independently of its value. A missing field
/// is absent; an explicit JSON null is present with no value.
#[derive(Debug)]
pub(super) struct Present<T> {
    pub(super) present: bool,
    pub(super) value: Option<T>,
}

impl<T> Default for Present<T> {
    fn default() -> Self {
        Self {
            present: false,
            value: None,
        }
    }
}

impl<'de, T> Deserialize<'de> for Present<T>
where
    T: DeserializeOwned,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        if value.is_null() {
            return Ok(Self {
                present: true,
                value: None,
            });
        }
        let parsed = serde_json::from_value(value).map_err(de::Error::custom)?;
        Ok(Self {
            present: true,
            value: Some(parsed),
        })
    }
}

/// The contract's three-state `public` field. `Undecided` is JSON `null` and
/// is deliberately *not* equivalent to `False`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Public {
    True,
    False,
    Undecided,
}

impl Public {
    /// Publishing accepts only `true`. `null` means "not decided", which is
    /// not permission.
    pub fn is_publishable(self) -> bool {
        self == Self::True
    }
}

impl fmt::Display for Public {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::True => "true",
            Self::False => "false",
            Self::Undecided => "null",
        })
    }
}

impl<'de> Deserialize<'de> for Public {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PublicVisitor;

        impl<'de> Visitor<'de> for PublicVisitor {
            type Value = Public;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("true, false, or null")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(if value { Public::True } else { Public::False })
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(Public::Undecided)
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(Public::Undecided)
            }

            fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                Public::deserialize(deserializer)
            }
        }

        deserializer.deserialize_any(PublicVisitor)
    }
}

/// A required field that accepts either a string or `null`. Unlike
/// `Option<String>`, a missing field is an error, not `None`.
#[derive(Debug)]
pub(super) struct NullableString(pub(super) Option<String>);

impl<'de> Deserialize<'de> for NullableString {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct NullableStringVisitor;

        impl<'de> Visitor<'de> for NullableStringVisitor {
            type Value = NullableString;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a string or null")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(NullableString(Some(value.to_owned())))
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(NullableString(Some(value)))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(NullableString(None))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(NullableString(None))
            }

            fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                String::deserialize(deserializer).map(|value| NullableString(Some(value)))
            }
        }

        // Deliberately `deserialize_any`, not `deserialize_option`:
        // serde's missing-field deserializer answers `deserialize_option` with
        // `None`, which would make a required field silently optional.
        deserializer.deserialize_any(NullableStringVisitor)
    }
}

/// Parse one JSON document. Any parse error (including unknown/duplicate
/// fields and wrong types) is reported against `file` with serde_json's
/// line/column information.
pub(super) fn parse<T>(bytes: &[u8], file: &str) -> Result<T, Error>
where
    T: DeserializeOwned,
{
    serde_json::from_slice(bytes).map_err(|error| Error::new(file, error.to_string()))
}
