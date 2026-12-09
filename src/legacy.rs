//! Explicit migration parsers for pre-UTC naive timestamps.
//!
//! New persistence code must never produce naive formats; always persist
//! [`UtcInstant::format_rfc3339`](crate::UtcInstant::format_rfc3339) or
//! [`UtcInstant::format_rfc3339_compact`](crate::UtcInstant::format_rfc3339_compact).

use crate::instant::parse_ascii_digits;
use crate::{CivilDate, ResolvedInstant, TimeError, TimeZone, UtcInstant};

/// Parses either a strict RFC 3339 timestamp (returned as [`ResolvedInstant::Exact`],
/// ignoring `legacy_tz`) or a legacy naive `"DD/MM/YYYY HH:MM:SS"` string
/// interpreted in `legacy_tz`.
pub fn parse_rfc3339_or_dmy_hms(
    input: &str,
    legacy_tz: &TimeZone,
) -> Result<ResolvedInstant, TimeError> {
    if let Ok(instant) = UtcInstant::parse_rfc3339(input) {
        return Ok(ResolvedInstant::Exact(instant));
    }
    let b = input.as_bytes();
    if b.len() != 19
        || b[2] != b'/'
        || b[5] != b'/'
        || b[10] != b' '
        || b[13] != b':'
        || b[16] != b':'
    {
        return Err(TimeError::InvalidFormat(format!(
            "expected RFC 3339 or 'DD/MM/YYYY HH:MM:SS', got {input:?}"
        )));
    }
    let day = u8::try_from(parse_ascii_digits(&b[0..2])?)
        .map_err(|_| TimeError::InvalidFormat("day out of range".into()))?;
    let month = u8::try_from(parse_ascii_digits(&b[3..5])?)
        .map_err(|_| TimeError::InvalidFormat("month out of range".into()))?;
    let year = i16::try_from(parse_ascii_digits(&b[6..10])?)
        .map_err(|_| TimeError::InvalidFormat("year out of range".into()))?;
    let hour = u8::try_from(parse_ascii_digits(&b[11..13])?)
        .map_err(|_| TimeError::InvalidFormat("hour out of range".into()))?;
    let minute = u8::try_from(parse_ascii_digits(&b[14..16])?)
        .map_err(|_| TimeError::InvalidFormat("minute out of range".into()))?;
    let second = u8::try_from(parse_ascii_digits(&b[17..19])?)
        .map_err(|_| TimeError::InvalidFormat("second out of range".into()))?;
    let _ = CivilDate::new(year, month, day)?;
    legacy_tz.resolve_civil(year, month, day, hour, minute, second)
}

/// Parses a recording/artifact filename prefix:
/// - New compact UTC format: `YYYYMMDDTHHMMSSZ` (16 chars, [`ResolvedInstant::Exact`],
///   ignoring `legacy_tz`).
/// - Legacy naive local format: `YYYYMMDD-HHMMSS` (15 chars), resolved in `legacy_tz`.
///
/// Extra suffixes (such as `-2` or `.wav`) after the timestamp prefix are allowed.
pub fn parse_filename_stamp(
    stem: &str,
    legacy_tz: &TimeZone,
) -> Result<ResolvedInstant, TimeError> {
    if let Some(prefix) = stem.get(..16)
        && prefix.as_bytes()[8] == b'T'
        && prefix.as_bytes()[15] == b'Z'
    {
        let b = prefix.as_bytes();
        let (year, month, day, hour, minute, second) = parse_compact_parts(&b[0..8], &b[9..15])?;
        let _ = CivilDate::new(year, month, day)?;
        let resolved = TimeZone::utc().resolve_civil(year, month, day, hour, minute, second)?;
        return Ok(ResolvedInstant::Exact(resolved.earliest()));
    }
    if let Some(prefix) = stem.get(..15)
        && prefix.as_bytes()[8] == b'-'
    {
        let b = prefix.as_bytes();
        let (year, month, day, hour, minute, second) = parse_compact_parts(&b[0..8], &b[9..15])?;
        let _ = CivilDate::new(year, month, day)?;
        return legacy_tz.resolve_civil(year, month, day, hour, minute, second);
    }
    Err(TimeError::InvalidFormat(format!(
        "expected 'YYYYMMDDTHHMMSSZ' or 'YYYYMMDD-HHMMSS' prefix, got {stem:?}"
    )))
}

fn parse_compact_parts(date: &[u8], time: &[u8]) -> Result<(i16, u8, u8, u8, u8, u8), TimeError> {
    let year = i16::try_from(parse_ascii_digits(&date[0..4])?)
        .map_err(|_| TimeError::InvalidFormat("year out of range".into()))?;
    let month = u8::try_from(parse_ascii_digits(&date[4..6])?)
        .map_err(|_| TimeError::InvalidFormat("month out of range".into()))?;
    let day = u8::try_from(parse_ascii_digits(&date[6..8])?)
        .map_err(|_| TimeError::InvalidFormat("day out of range".into()))?;
    let hour = u8::try_from(parse_ascii_digits(&time[0..2])?)
        .map_err(|_| TimeError::InvalidFormat("hour out of range".into()))?;
    let minute = u8::try_from(parse_ascii_digits(&time[2..4])?)
        .map_err(|_| TimeError::InvalidFormat("minute out of range".into()))?;
    let second = u8::try_from(parse_ascii_digits(&time[4..6])?)
        .map_err(|_| TimeError::InvalidFormat("second out of range".into()))?;
    Ok((year, month, day, hour, minute, second))
}
