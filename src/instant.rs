use crate::TimeError;
use jiff::Timestamp;
use jiff::civil::{Date as JiffDate, DateTime as JiffDateTime, Time as JiffTime};
use jiff::tz::{AmbiguousOffset, Offset as JiffOffset, TimeZone as JiffTimeZone};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_OFFSET_SECS: i32 = 18 * 3_600;
const SECS_PER_DAY: i64 = 86_400;

/// An unambiguous point on the UTC timeline, stored as Unix seconds.
///
/// This is the only type in `ephais-time` meant for persistence, sorting,
/// comparison against "now", and duration calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcInstant(i64);

impl UtcInstant {
    /// Returns the current instant from the system wall clock.
    pub fn now() -> Result<Self, TimeError> {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| TimeError::SystemClockUnavailable(e.to_string()))?;
        let secs = i64::try_from(dur.as_secs())
            .map_err(|e| TimeError::SystemClockUnavailable(e.to_string()))?;
        Self::from_unix_secs(secs)
    }

    /// Constructs a [`UtcInstant`] from seconds since `1970-01-01T00:00:00Z`.
    pub fn from_unix_secs(secs: i64) -> Result<Self, TimeError> {
        Timestamp::from_second(secs)
            .map(|_| Self(secs))
            .map_err(|e| TimeError::OutOfRange(e.to_string()))
    }

    /// Constructs a [`UtcInstant`] from milliseconds since `1970-01-01T00:00:00Z`
    /// (truncated toward minus infinity using Euclidean division).
    pub fn from_unix_millis(millis: i64) -> Result<Self, TimeError> {
        Self::from_unix_secs(millis.div_euclid(1_000))
    }

    /// Returns the number of seconds since `1970-01-01T00:00:00Z`.
    pub const fn as_unix_secs(self) -> i64 {
        self.0
    }

    /// Formats the instant as strict RFC 3339 UTC: `YYYY-MM-DDTHH:MM:SSZ`.
    pub fn format_rfc3339(self) -> String {
        let dt = JiffTimeZone::UTC.to_datetime(self.to_jiff());
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
        )
    }

    /// Formats the instant as compact filename-safe UTC: `YYYYMMDDTHHMMSSZ`.
    pub fn format_rfc3339_compact(self) -> String {
        let dt = JiffTimeZone::UTC.to_datetime(self.to_jiff());
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
        )
    }

    /// Formats the instant as `YYYY-MM-DD HH:MM:SS UTC`.
    pub fn format_utc_readable(self) -> String {
        let dt = JiffTimeZone::UTC.to_datetime(self.to_jiff());
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second(),
        )
    }

    /// Parses a strict RFC 3339 timestamp with `Z` or an explicit `±HH:MM` offset.
    ///
    /// Naive strings without a UTC indicator or offset are rejected (fail-closed).
    pub fn parse_rfc3339(input: &str) -> Result<Self, TimeError> {
        let (date, time, tz_part) = split_rfc3339(input)?;
        let offset = parse_rfc3339_offset(tz_part)?;
        let dt = JiffDateTime::from_parts(date, time);
        let ts = offset
            .to_timestamp(dt)
            .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
        Ok(Self(ts.as_second()))
    }

    /// Parses an explicit UTC SQL timestamp `YYYY-MM-DD HH:MM:SS` (e.g. SQLite
    /// `CURRENT_TIMESTAMP`, which is always UTC).
    pub fn parse_utc_sql(input: &str) -> Result<Self, TimeError> {
        let b = input.as_bytes();
        if b.len() != 19 || b[10] != b' ' {
            return Err(TimeError::InvalidFormat(format!(
                "expected 'YYYY-MM-DD HH:MM:SS' UTC, got {input:?}"
            )));
        }
        let date = parse_iso_date_bytes(&b[0..10])?;
        let time = parse_hms_bytes(&b[11..19])?;
        let dt = JiffDateTime::from_parts(date, time);
        let ts = JiffTimeZone::UTC
            .to_timestamp(dt)
            .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
        Ok(Self(ts.as_second()))
    }

    /// Returns the UTC calendar date of this instant.
    pub fn utc_date(self) -> CivilDate {
        let d = JiffTimeZone::UTC.to_datetime(self.to_jiff()).date();
        CivilDate::from_jiff(d)
    }

    /// Returns `self - earlier` if `self >= earlier`, or `None` otherwise.
    pub fn checked_sub(self, earlier: Self) -> Option<Duration> {
        self.0
            .checked_sub(earlier.0)
            .and_then(|s| u64::try_from(s).ok())
            .map(Duration::from_secs)
    }

    /// Returns `self - earlier`, or an error if `self < earlier`.
    pub fn elapsed_since(self, earlier: Self) -> Result<Duration, TimeError> {
        self.checked_sub(earlier).ok_or_else(|| {
            TimeError::OutOfRange(format!(
                "instant {} precedes {}",
                self.format_rfc3339(),
                earlier.format_rfc3339()
            ))
        })
    }

    /// Returns the local calendar date in `tz`.
    pub fn local_date(self, tz: &TimeZone) -> Result<CivilDate, TimeError> {
        let dt = tz.inner.to_datetime(self.to_jiff());
        Ok(CivilDate::from_jiff(dt.date()))
    }

    /// Returns local civil seconds since `1970-01-01 00:00:00` in `tz`.
    pub fn local_civil_seconds(self, tz: &TimeZone) -> Result<i64, TimeError> {
        let offset = tz.offset_at(self);
        self.0
            .checked_add(i64::from(offset.as_seconds()))
            .ok_or_else(|| TimeError::OutOfRange("local civil seconds overflow".into()))
    }

    /// Formats the local wall clock as `HH:MM:SS` in `tz`.
    pub fn format_local_hms(self, tz: &TimeZone) -> Result<String, TimeError> {
        let dt = tz.inner.to_datetime(self.to_jiff());
        Ok(format!(
            "{:02}:{:02}:{:02}",
            dt.hour(),
            dt.minute(),
            dt.second()
        ))
    }

    /// Formats the local wall clock as `HH:MM` in `tz`.
    pub fn format_local_hm(self, tz: &TimeZone) -> Result<String, TimeError> {
        let dt = tz.inner.to_datetime(self.to_jiff());
        Ok(format!("{:02}:{:02}", dt.hour(), dt.minute()))
    }

    /// Formats the local date as `DD/MM/YYYY` in `tz`.
    pub fn format_local_dmy(self, tz: &TimeZone) -> Result<String, TimeError> {
        let dt = tz.inner.to_datetime(self.to_jiff());
        Ok(format!(
            "{:02}/{:02}/{:04}",
            dt.day(),
            dt.month(),
            dt.year()
        ))
    }

    /// Formats the local date and time as `DD/MM/YYYY HH:MM:SS` in `tz`.
    pub fn format_local_dmy_hms(self, tz: &TimeZone) -> Result<String, TimeError> {
        let dt = tz.inner.to_datetime(self.to_jiff());
        Ok(format!(
            "{:02}/{:02}/{:04} {:02}:{:02}:{:02}",
            dt.day(),
            dt.month(),
            dt.year(),
            dt.hour(),
            dt.minute(),
            dt.second(),
        ))
    }

    /// Formats the instant with the local offset in `tz`: `YYYY-MM-DDTHH:MM:SS±HH:MM`.
    pub fn format_local_rfc3339(self, tz: &TimeZone) -> Result<String, TimeError> {
        let ts = self.to_jiff();
        let dt = tz.inner.to_datetime(ts);
        let off_secs = tz.inner.to_offset(ts).seconds();
        let sign = if off_secs < 0 { '-' } else { '+' };
        let abs = off_secs.abs();
        let oh = abs / 3_600;
        let om = (abs % 3_600) / 60;
        let os = abs % 60;
        if os == 0 {
            Ok(format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{oh:02}:{om:02}",
                dt.year(),
                dt.month(),
                dt.day(),
                dt.hour(),
                dt.minute(),
                dt.second(),
            ))
        } else {
            Ok(format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{oh:02}:{om:02}:{os:02}",
                dt.year(),
                dt.month(),
                dt.day(),
                dt.hour(),
                dt.minute(),
                dt.second(),
            ))
        }
    }

    fn to_jiff(self) -> Timestamp {
        Timestamp::from_second(self.0).expect("UtcInstant invariant ensures valid Timestamp")
    }
}

/// A validated Gregorian calendar date (`YYYY-MM-DD`), without a time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    year: i16,
    month: u8,
    day: u8,
}

impl CivilDate {
    /// Constructs a validated Gregorian calendar date.
    pub fn new(year: i16, month: u8, day: u8) -> Result<Self, TimeError> {
        let m = i8::try_from(month)
            .map_err(|_| TimeError::InvalidFormat(format!("invalid month {month}")))?;
        let d = i8::try_from(day)
            .map_err(|_| TimeError::InvalidFormat(format!("invalid day {day}")))?;
        let date = JiffDate::new(year, m, d).map_err(|e| {
            TimeError::InvalidFormat(format!("invalid date {year:04}-{month:02}-{day:02}: {e}"))
        })?;
        Ok(Self::from_jiff(date))
    }

    /// Parses a strict `YYYY-MM-DD` date.
    pub fn parse_iso(input: &str) -> Result<Self, TimeError> {
        let d = parse_iso_date_bytes(input.as_bytes())?;
        Ok(Self::from_jiff(d))
    }

    /// Returns the year.
    pub const fn year(self) -> i16 {
        self.year
    }

    /// Returns the month (`1..=12`).
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Returns the day of the month (`1..=31`).
    pub const fn day(self) -> u8 {
        self.day
    }

    /// Formats as `YYYY-MM-DD`.
    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Formats as `DD/MM/YYYY`.
    pub fn format_dmy(self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }

    /// Converts whole days since `1970-01-01` into a [`CivilDate`].
    pub fn from_unix_days(days: i64) -> Result<Self, TimeError> {
        let secs = days
            .checked_mul(SECS_PER_DAY)
            .ok_or_else(|| TimeError::OutOfRange(format!("unix days overflow: {days}")))?;
        let ts = Timestamp::from_second(secs).map_err(|e| TimeError::OutOfRange(e.to_string()))?;
        Ok(Self::from_jiff(JiffTimeZone::UTC.to_datetime(ts).date()))
    }

    /// Converts this date into whole days since `1970-01-01`.
    pub fn to_unix_days(self) -> i64 {
        let dt = JiffDateTime::from_parts(self.to_jiff(), JiffTime::MIN);
        let ts = JiffTimeZone::UTC
            .to_timestamp(dt)
            .expect("CivilDate invariant fits in Timestamp");
        ts.as_second().div_euclid(SECS_PER_DAY)
    }

    /// Adds `days` (positive or negative) to this date.
    pub fn add_days(self, days: i64) -> Result<Self, TimeError> {
        let target = self
            .to_unix_days()
            .checked_add(days)
            .ok_or_else(|| TimeError::OutOfRange("date day addition overflow".into()))?;
        Self::from_unix_days(target)
    }

    /// Returns the earliest instant of local midnight for this date in `tz`.
    pub fn start_of_day(self, tz: &TimeZone) -> Result<UtcInstant, TimeError> {
        let resolved = tz.resolve_civil(self.year, self.month, self.day, 0, 0, 0)?;
        Ok(resolved.earliest())
    }

    fn from_jiff(d: JiffDate) -> Self {
        Self {
            year: d.year(),
            month: d.month() as u8,
            day: d.day() as u8,
        }
    }

    fn to_jiff(self) -> JiffDate {
        JiffDate::new(self.year, self.month as i8, self.day as i8)
            .expect("CivilDate invariant ensures valid Date")
    }
}

/// A bounded UTC offset in seconds (`-64_800..=+64_800`, i.e. `[-18h, +18h]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcOffset(i32);

impl UtcOffset {
    /// Zero offset (`UTC`).
    pub const UTC: Self = Self(0);

    /// Constructs a [`UtcOffset`] from seconds east of UTC.
    pub fn from_seconds(secs: i32) -> Result<Self, TimeError> {
        if !(-MAX_OFFSET_SECS..=MAX_OFFSET_SECS).contains(&secs) {
            return Err(TimeError::InvalidOffset(secs));
        }
        Ok(Self(secs))
    }

    /// Returns the offset in seconds east of UTC.
    pub const fn as_seconds(self) -> i32 {
        self.0
    }
}

/// Result of resolving a naive civil date and time in a [`TimeZone`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedInstant {
    /// Unambiguous civil time.
    Exact(UtcInstant),
    /// Repeated civil hour (DST fall-back or backward offset jump).
    Ambiguous {
        earliest: UtcInstant,
        latest: UtcInstant,
    },
    /// Skipped civil hour (DST spring-forward or forward offset jump).
    NonExistent {
        before_gap: UtcInstant,
        after_gap: UtcInstant,
    },
}

impl ResolvedInstant {
    /// Returns the earliest boundary instant.
    pub const fn earliest(self) -> UtcInstant {
        match self {
            Self::Exact(t) => t,
            Self::Ambiguous { earliest, .. } => earliest,
            Self::NonExistent { before_gap, .. } => before_gap,
        }
    }

    /// Returns the latest boundary instant.
    pub const fn latest(self) -> UtcInstant {
        match self {
            Self::Exact(t) => t,
            Self::Ambiguous { latest, .. } => latest,
            Self::NonExistent { after_gap, .. } => after_gap,
        }
    }

    /// Returns `Some(instant)` only when the civil time resolved unambiguously.
    pub const fn exact(self) -> Option<UtcInstant> {
        match self {
            Self::Exact(t) => Some(t),
            Self::Ambiguous { .. } | Self::NonExistent { .. } => None,
        }
    }
}

/// A time zone used strictly for human-facing display, local day boundaries,
/// and decoding explicitly tagged legacy naive timestamps.
#[derive(Debug, Clone)]
pub struct TimeZone {
    inner: JiffTimeZone,
}

impl TimeZone {
    /// Returns UTC.
    pub fn utc() -> Self {
        Self {
            inner: JiffTimeZone::UTC,
        }
    }

    /// Returns a fixed-offset time zone.
    pub fn fixed(offset: UtcOffset) -> Self {
        let joff = JiffOffset::from_seconds(offset.as_seconds())
            .expect("UtcOffset invariant ensures valid jiff Offset");
        Self {
            inner: JiffTimeZone::fixed(joff),
        }
    }

    /// Looks up an IANA time zone by name (e.g. `"Europe/Paris"`, `"America/Toronto"`).
    pub fn iana(name: &str) -> Result<Self, TimeError> {
        let tz =
            JiffTimeZone::get(name).map_err(|_| TimeError::UnknownTimeZone(name.to_string()))?;
        if tz.is_unknown() {
            return Err(TimeError::UnknownTimeZone(name.to_string()));
        }
        Ok(Self { inner: tz })
    }

    /// Resolves the machine's current time zone dynamically.
    ///
    /// On Unix, this reads `TZ` (if set) or inspects `/etc/localtime` on each
    /// call so long-running daemons pick up OS timezone changes immediately
    /// without restarting. Fails closed if the timezone cannot be read.
    pub fn system() -> Result<Self, TimeError> {
        #[cfg(unix)]
        {
            unix_system_tz()
        }
        #[cfg(not(unix))]
        {
            let tz = JiffTimeZone::try_system()
                .map_err(|e| TimeError::SystemTimeZoneUnavailable(e.to_string()))?;
            if tz.is_unknown() {
                return Err(TimeError::SystemTimeZoneUnavailable(
                    "system time zone resolved to unknown".into(),
                ));
            }
            Ok(Self { inner: tz })
        }
    }

    /// Returns the UTC offset of this time zone at `instant`.
    pub fn offset_at(&self, instant: UtcInstant) -> UtcOffset {
        let off = self.inner.to_offset(instant.to_jiff());
        UtcOffset(off.seconds())
    }

    /// Resolves a naive local civil date and time in this time zone.
    pub fn resolve_civil(
        &self,
        year: i16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Result<ResolvedInstant, TimeError> {
        let date = CivilDate::new(year, month, day)?.to_jiff();
        let h = i8::try_from(hour)
            .map_err(|_| TimeError::InvalidFormat(format!("invalid hour {hour}")))?;
        let m = i8::try_from(minute)
            .map_err(|_| TimeError::InvalidFormat(format!("invalid minute {minute}")))?;
        let s = i8::try_from(second)
            .map_err(|_| TimeError::InvalidFormat(format!("invalid second {second}")))?;
        let time = JiffTime::new(h, m, s, 0)
            .map_err(|e| TimeError::InvalidFormat(format!("invalid time: {e}")))?;
        let dt = JiffDateTime::from_parts(date, time);
        let amb = self.inner.to_ambiguous_timestamp(dt).offset();
        match amb {
            AmbiguousOffset::Unambiguous { offset } => {
                let ts = offset
                    .to_timestamp(dt)
                    .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
                Ok(ResolvedInstant::Exact(UtcInstant(ts.as_second())))
            }
            AmbiguousOffset::Fold { before, after } => {
                let earliest = before
                    .to_timestamp(dt)
                    .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
                let latest = after
                    .to_timestamp(dt)
                    .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
                Ok(ResolvedInstant::Ambiguous {
                    earliest: UtcInstant(earliest.as_second()),
                    latest: UtcInstant(latest.as_second()),
                })
            }
            AmbiguousOffset::Gap { before, after } => {
                // `after.to_timestamp(dt)` yields the instant before the gap;
                // `before.to_timestamp(dt)` yields the instant after the gap.
                let before_gap = after
                    .to_timestamp(dt)
                    .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
                let after_gap = before
                    .to_timestamp(dt)
                    .map_err(|e| TimeError::OutOfRange(e.to_string()))?;
                Ok(ResolvedInstant::NonExistent {
                    before_gap: UtcInstant(before_gap.as_second()),
                    after_gap: UtcInstant(after_gap.as_second()),
                })
            }
        }
    }
}

/// Source of the current UTC time and local time zone for dependency injection.
pub trait Clock {
    fn now(&self) -> Result<UtcInstant, TimeError>;
    fn time_zone(&self) -> Result<TimeZone, TimeError>;
}

/// Real OS clock and dynamic system time zone.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Result<UtcInstant, TimeError> {
        UtcInstant::now()
    }

    fn time_zone(&self) -> Result<TimeZone, TimeError> {
        TimeZone::system()
    }
}

/// Deterministic clock for tests.
#[derive(Debug, Clone)]
pub struct FixedClock {
    now: UtcInstant,
    tz: TimeZone,
}

impl FixedClock {
    pub const fn new(now: UtcInstant, tz: TimeZone) -> Self {
        Self { now, tz }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Result<UtcInstant, TimeError> {
        Ok(self.now)
    }

    fn time_zone(&self) -> Result<TimeZone, TimeError> {
        Ok(self.tz.clone())
    }
}

#[cfg(unix)]
fn unix_system_tz() -> Result<TimeZone, TimeError> {
    if let Ok(tz_env) = std::env::var("TZ") {
        let trimmed = tz_env.trim();
        if !trimmed.is_empty() {
            return parse_tz_env(trimmed);
        }
    }
    read_localtime_path(std::path::Path::new("/etc/localtime"))
}

#[cfg(unix)]
fn parse_tz_env(spec: &str) -> Result<TimeZone, TimeError> {
    let stripped = spec.strip_prefix(':').unwrap_or(spec);
    if stripped.starts_with('/') {
        return read_localtime_path(std::path::Path::new(stripped));
    }
    if let Ok(tz) = TimeZone::iana(stripped) {
        return Ok(tz);
    }
    if let Ok(tz) = JiffTimeZone::posix(stripped) {
        return Ok(TimeZone { inner: tz });
    }
    Err(TimeError::SystemTimeZoneUnavailable(format!(
        "unrecognized TZ value {spec:?}"
    )))
}

#[cfg(unix)]
fn read_localtime_path(path: &std::path::Path) -> Result<TimeZone, TimeError> {
    if let Ok(target) = std::fs::read_link(path) {
        let target_str = target.to_string_lossy();
        if let Some((_, name)) = target_str.rsplit_once("zoneinfo/")
            && let Ok(tz) = TimeZone::iana(name)
        {
            return Ok(tz);
        }
    }
    let bytes = std::fs::read(path).map_err(|e| {
        TimeError::SystemTimeZoneUnavailable(format!("cannot read {}: {e}", path.display()))
    })?;
    let inner = JiffTimeZone::tzif("localtime", &bytes).map_err(|e| {
        TimeError::SystemTimeZoneUnavailable(format!("invalid TZif {}: {e}", path.display()))
    })?;
    Ok(TimeZone { inner })
}

pub(crate) fn parse_ascii_digits(bytes: &[u8]) -> Result<i64, TimeError> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(TimeError::InvalidFormat("expected ASCII digits".into()));
    }
    let s = std::str::from_utf8(bytes).map_err(|e| TimeError::InvalidFormat(e.to_string()))?;
    s.parse::<i64>()
        .map_err(|e| TimeError::InvalidFormat(e.to_string()))
}

pub(crate) fn parse_iso_date_bytes(b: &[u8]) -> Result<JiffDate, TimeError> {
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(TimeError::InvalidFormat(
            "expected 'YYYY-MM-DD' date".into(),
        ));
    }
    let year = i16::try_from(parse_ascii_digits(&b[0..4])?)
        .map_err(|_| TimeError::InvalidFormat("year out of range".into()))?;
    let month = i8::try_from(parse_ascii_digits(&b[5..7])?)
        .map_err(|_| TimeError::InvalidFormat("month out of range".into()))?;
    let day = i8::try_from(parse_ascii_digits(&b[8..10])?)
        .map_err(|_| TimeError::InvalidFormat("day out of range".into()))?;
    JiffDate::new(year, month, day)
        .map_err(|e| TimeError::InvalidFormat(format!("invalid calendar date: {e}")))
}

pub(crate) fn parse_hms_bytes(b: &[u8]) -> Result<JiffTime, TimeError> {
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return Err(TimeError::InvalidFormat("expected 'HH:MM:SS' time".into()));
    }
    let hour = i8::try_from(parse_ascii_digits(&b[0..2])?)
        .map_err(|_| TimeError::InvalidFormat("hour out of range".into()))?;
    let minute = i8::try_from(parse_ascii_digits(&b[3..5])?)
        .map_err(|_| TimeError::InvalidFormat("minute out of range".into()))?;
    let second = i8::try_from(parse_ascii_digits(&b[6..8])?)
        .map_err(|_| TimeError::InvalidFormat("second out of range".into()))?;
    JiffTime::new(hour, minute, second, 0)
        .map_err(|e| TimeError::InvalidFormat(format!("invalid time: {e}")))
}

fn split_rfc3339(input: &str) -> Result<(JiffDate, JiffTime, &str), TimeError> {
    let b = input.as_bytes();
    if b.len() < 20 || !matches!(b[10], b'T' | b't' | b' ') {
        return Err(TimeError::InvalidFormat(format!(
            "expected RFC 3339 timestamp with offset, got {input:?}"
        )));
    }
    let date = parse_iso_date_bytes(&b[0..10])?;
    let base_time = parse_hms_bytes(&b[11..19])?;
    let rest = &input[19..];
    let (subsec_ns, tz_part) = if let Some(after_dot) = rest.strip_prefix('.') {
        let digits_len = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        if digits_len == 0 {
            return Err(TimeError::InvalidFormat(format!(
                "trailing '.' without fractional digits in {input:?}"
            )));
        }
        let frac = &after_dot[..digits_len];
        let mut padded = [b'0'; 9];
        for (dst, src) in padded.iter_mut().zip(frac.bytes().take(9)) {
            *dst = src;
        }
        let ns = std::str::from_utf8(&padded)
            .unwrap()
            .parse::<i32>()
            .map_err(|e| TimeError::InvalidFormat(e.to_string()))?;
        (ns, &after_dot[digits_len..])
    } else {
        (0, rest)
    };
    let time = JiffTime::new(
        base_time.hour(),
        base_time.minute(),
        base_time.second(),
        subsec_ns,
    )
    .map_err(|e| TimeError::InvalidFormat(e.to_string()))?;
    Ok((date, time, tz_part))
}

fn parse_rfc3339_offset(tz: &str) -> Result<JiffOffset, TimeError> {
    if tz == "Z" || tz == "z" {
        return Ok(JiffOffset::UTC);
    }
    let b = tz.as_bytes();
    if b.len() != 6 || !matches!(b[0], b'+' | b'-') || b[3] != b':' {
        return Err(TimeError::InvalidFormat(format!(
            "missing or invalid RFC 3339 UTC offset {tz:?}"
        )));
    }
    let sign: i32 = if b[0] == b'-' { -1 } else { 1 };
    let hours = i32::try_from(parse_ascii_digits(&b[1..3])?)
        .map_err(|_| TimeError::InvalidFormat("offset hour out of range".into()))?;
    let mins = i32::try_from(parse_ascii_digits(&b[4..6])?)
        .map_err(|_| TimeError::InvalidFormat("offset minute out of range".into()))?;
    if hours > 23 || mins > 59 {
        return Err(TimeError::InvalidFormat(format!(
            "invalid RFC 3339 offset {tz:?}"
        )));
    }
    let total = sign * (hours * 3_600 + mins * 60);
    let bounded = UtcOffset::from_seconds(total)?;
    JiffOffset::from_seconds(bounded.as_seconds()).map_err(|_| TimeError::InvalidOffset(total))
}
