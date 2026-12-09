# ephais-time — Repository Guidelines

| Question | Answer |
|---|---|
| Red/green test command | `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test` |
| Off-host build command | Not applicable to date (pure library crate, no platform framework linkage) |
| Deploy command | Not applicable to date (library crate published via git tags on `Ephais-FirstBlocks/ephais-time`) |
| Canonical production host | Not applicable to date |
| How running artifact is identified | Git commit SHA / tag (`vX.Y.Z`) pinned in consumer `Cargo.toml` / `Cargo.lock` |
| Where debt lives | `TODO.md` / GitHub Issues on `main` |
| Irreversible/external gestures | Publishing public commits/tags on `Ephais-FirstBlocks/ephais-time` |
| Guardrail paths | `Cargo.toml`, `src/` |

## Design Rules

- All persisted, sorted, or compared timestamps must use `UtcInstant` (never naive local strings).
- `UtcInstant::parse_rfc3339` fails closed on naive timestamps without `Z` or an explicit `±HH:MM` offset.
- `TimeZone::system()` detects live `/etc/localtime` changes dynamically on Unix and fails closed (`Err(TimeError::SystemTimeZoneUnavailable)`) rather than falling back to UTC.
- Legacy naive parsers live strictly under `ephais_time::legacy` and always require an explicit `legacy_tz: &TimeZone`.
