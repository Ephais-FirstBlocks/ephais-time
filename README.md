# ephais-time

Timezone-safe UTC instant, civil calendar, and local display primitives for Ephais Rust projects.

## Why

Persisting naive local timestamps (`DD/MM/YYYY HH:MM:SS` or `YYYYMMDD-HHMMSS`) without a UTC offset breaks sorting, comparison against "now", and duration calculations whenever a laptop travels across timezones or crosses a DST transition.

`ephais-time` enforces a strict separation by types:

- **`UtcInstant`**: Unix-epoch instant used for persistence, ordering, comparison, and duration math. Serializes as RFC 3339 UTC (`YYYY-MM-DDTHH:MM:SSZ`) or filename-safe compact UTC (`YYYYMMDDTHHMMSSZ`), and rejects naive strings on `parse_rfc3339`.
- **`CivilDate`**: Validated Gregorian calendar date (`YYYY-MM-DD`) with day arithmetic and DST-aware `start_of_day(&TimeZone)`.
- **`TimeZone` / `UtcOffset`**: Explicit timezone projection for human display and local day boundaries. `TimeZone::system()` dynamically resolves `TZ` / `/etc/localtime` on each call (never stale-cached in long-running daemons) and fails closed if unreadable.
- **`ResolvedInstant`**: Explicit representation of `Exact`, `Ambiguous` (DST fall-back), and `NonExistent` (DST spring-forward) civil times.
- **`legacy`**: Explicit migration parsers (`parse_rfc3339_or_dmy_hms`, `parse_filename_stamp`) that require a caller-provided historical `TimeZone` when decoding pre-UTC naive timestamps.
- **`Clock` / `SystemClock` / `FixedClock`**: Deterministic clock abstraction for dependency injection in tests.

## Quick Example

```rust
use ephais_time::{TimeZone, UtcInstant};

let now = UtcInstant::now()?;
let persisted = now.format_rfc3339();
let parsed = UtcInstant::parse_rfc3339(&persisted)?;
assert_eq!(now, parsed);

let tz = TimeZone::system()?;
let display = now.format_local_dmy_hms(&tz)?;
# Ok::<(), ephais_time::TimeError>(())
```
