//! Timezone-safe UTC instant, civil calendar, and local display primitives.
//!
//! Persisted, compared, or ordered timestamps always use [`UtcInstant`] and
//! serialize as RFC 3339 UTC (`YYYY-MM-DDTHH:MM:SSZ`). Local wall-clock times
//! are computed solely on demand via an explicit [`TimeZone`].

mod error;
mod instant;
pub mod legacy;

pub use error::TimeError;
pub use instant::{
    CivilDate, Clock, FixedClock, ResolvedInstant, SystemClock, TimeZone, UtcInstant, UtcOffset,
};
