use std::fmt;

/// Error returned by [`ephais_time`](crate) operations.
///
/// Failures are never silently coerced to zero or UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeError {
    /// The system wall clock failed or is out of the supported range.
    SystemClockUnavailable(String),
    /// The system timezone could not be determined.
    SystemTimeZoneUnavailable(String),
    /// An unknown or invalid IANA timezone identifier was requested.
    UnknownTimeZone(String),
    /// A UTC offset is outside the valid `[-18:00, +18:00]` range.
    InvalidOffset(i32),
    /// A calendar date or timestamp string failed validation or parsing.
    InvalidFormat(String),
    /// A timestamp value is out of range for calendar arithmetic.
    OutOfRange(String),
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SystemClockUnavailable(msg) => {
                write!(f, "system clock unavailable: {msg}")
            }
            Self::SystemTimeZoneUnavailable(msg) => {
                write!(f, "system time zone unavailable: {msg}")
            }
            Self::UnknownTimeZone(name) => write!(f, "unknown time zone: {name}"),
            Self::InvalidOffset(secs) => write!(f, "invalid UTC offset in seconds: {secs}"),
            Self::InvalidFormat(msg) => write!(f, "invalid time format: {msg}"),
            Self::OutOfRange(msg) => write!(f, "time out of range: {msg}"),
        }
    }
}

impl std::error::Error for TimeError {}
