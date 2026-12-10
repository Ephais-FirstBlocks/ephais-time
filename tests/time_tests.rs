use ephais_time::legacy::{parse_filename_stamp, parse_rfc3339_or_dmy_hms};
use ephais_time::{
    CivilDate, Clock, FixedClock, ResolvedInstant, SystemClock, TimeError, TimeZone, UtcInstant,
    UtcOffset,
};

#[test]
fn rfc3339_roundtrip_and_strict_rejection() {
    let t = UtcInstant::from_unix_secs(1_796_835_637).unwrap();
    assert_eq!(t.format_rfc3339(), "2026-12-09T17:00:37Z");
    assert_eq!(t.format_rfc3339_compact(), "20261209T170037Z");
    assert_eq!(t.format_utc_readable(), "2026-12-09 17:00:37 UTC");

    assert_eq!(
        UtcInstant::parse_rfc3339("2026-12-09T17:00:37Z").unwrap(),
        t
    );
    assert_eq!(
        UtcInstant::parse_rfc3339("2026-12-09T18:00:37+01:00").unwrap(),
        t
    );
    assert_eq!(
        UtcInstant::parse_rfc3339("2026-12-09T12:00:37-05:00").unwrap(),
        t
    );
    assert_eq!(
        UtcInstant::parse_rfc3339("2026-12-09T17:00:37.123456Z").unwrap(),
        t
    );

    // Naive strings without offset or Z must fail closed.
    for naive in [
        "2026-12-09T17:00:37",
        "2026-12-09 17:00:37",
        "09/12/2026 18:00:37",
        "2026-12-09T17:00:37.",
        "2026-12-09T17:00:37+25:00",
        "2026-02-29T12:00:00Z",
        "",
    ] {
        assert!(
            matches!(
                UtcInstant::parse_rfc3339(naive),
                Err(TimeError::InvalidFormat(_))
            ),
            "expected InvalidFormat for {naive:?}"
        );
    }
}

#[test]
fn cross_timezone_legacy_dmy_hms_resolves_to_true_utc() {
    // Incident reproduction: written in Europe/Paris (CET = UTC+1) at 18:00:37,
    // read while machine is in America/Toronto (EST = UTC-5) at 16:51:37 EST (21:51:37 UTC).
    let paris = TimeZone::iana("Europe/Paris").unwrap();
    let toronto = TimeZone::iana("America/Toronto").unwrap();
    let now = UtcInstant::parse_rfc3339("2026-12-09T21:51:37Z").unwrap();

    let resolved = parse_rfc3339_or_dmy_hms("09/12/2026 18:00:37", &paris).unwrap();
    let instant = resolved.exact().unwrap();
    assert_eq!(instant.format_rfc3339(), "2026-12-09T17:00:37Z");
    assert!(instant < now, "Paris 18:00:37 is before Toronto 16:51:37");

    // Re-interpreting the same naive string in Toronto would have yielded 23:00:37Z (> now).
    let wrong = parse_rfc3339_or_dmy_hms("09/12/2026 18:00:37", &toronto)
        .unwrap()
        .exact()
        .unwrap();
    assert!(wrong > now);

    // Once stored as RFC 3339 UTC, `legacy_tz` is ignored completely.
    let modern = parse_rfc3339_or_dmy_hms("2026-12-09T17:00:37Z", &toronto)
        .unwrap()
        .exact()
        .unwrap();
    assert_eq!(modern, instant);
}

#[test]
fn dst_transitions_in_europe_paris() {
    let paris = TimeZone::iana("Europe/Paris").unwrap();

    // Spring-forward gap: 2026-03-29 02:30:00 never existed in Europe/Paris.
    let gap = paris.resolve_civil(2026, 3, 29, 2, 30, 0).unwrap();
    match gap {
        ResolvedInstant::NonExistent {
            before_gap,
            after_gap,
        } => {
            assert_eq!(before_gap.format_rfc3339(), "2026-03-29T00:30:00Z");
            assert_eq!(after_gap.format_rfc3339(), "2026-03-29T01:30:00Z");
            assert!(before_gap < after_gap);
        }
        other => panic!("expected NonExistent, got {other:?}"),
    }
    assert_eq!(gap.exact(), None);

    // Fall-back fold: 2026-10-25 02:30:00 happened twice (CEST +02:00 then CET +01:00).
    let fold = paris.resolve_civil(2026, 10, 25, 2, 30, 0).unwrap();
    match fold {
        ResolvedInstant::Ambiguous { earliest, latest } => {
            assert_eq!(earliest.format_rfc3339(), "2026-10-25T00:30:00Z");
            assert_eq!(latest.format_rfc3339(), "2026-10-25T01:30:00Z");
            assert!(earliest < latest);
        }
        other => panic!("expected Ambiguous, got {other:?}"),
    }
    assert_eq!(fold.exact(), None);
}

#[test]
fn local_date_and_display_respect_timezone() {
    // 2026-12-10 01:30:00 UTC is still 2026-12-09 20:30:00 in America/Toronto (UTC-5).
    let instant = UtcInstant::parse_rfc3339("2026-12-10T01:30:00Z").unwrap();
    let toronto = TimeZone::iana("America/Toronto").unwrap();
    let paris = TimeZone::iana("Europe/Paris").unwrap();

    assert_eq!(instant.utc_date(), CivilDate::new(2026, 12, 10).unwrap());
    assert_eq!(
        instant.local_date(&toronto).unwrap(),
        CivilDate::new(2026, 12, 9).unwrap()
    );
    assert_eq!(instant.format_local_hms(&toronto).unwrap(), "20:30:00");
    assert_eq!(instant.format_local_hm(&toronto).unwrap(), "20:30");
    assert_eq!(instant.format_local_dmy(&toronto).unwrap(), "09/12/2026");
    assert_eq!(
        instant.format_local_dmy_hms(&toronto).unwrap(),
        "09/12/2026 20:30:00"
    );
    assert_eq!(
        instant.format_local_rfc3339(&toronto).unwrap(),
        "2026-12-09T20:30:00-05:00"
    );

    assert_eq!(
        instant.local_date(&paris).unwrap(),
        CivilDate::new(2026, 12, 10).unwrap()
    );
    assert_eq!(
        instant.format_local_rfc3339(&paris).unwrap(),
        "2026-12-10T02:30:00+01:00"
    );
}

#[test]
fn civil_date_validation_leap_years_and_days_math() {
    assert!(CivilDate::new(2000, 2, 29).is_ok());
    assert!(CivilDate::new(2024, 2, 29).is_ok());
    assert!(CivilDate::new(1900, 2, 29).is_err());
    assert!(CivilDate::new(2025, 2, 29).is_err());

    let epoch = CivilDate::new(1970, 1, 1).unwrap();
    assert_eq!(epoch.to_unix_days(), 0);
    assert_eq!(CivilDate::from_unix_days(0).unwrap(), epoch);

    let d = CivilDate::parse_iso("2026-02-28").unwrap();
    assert_eq!(d.add_days(1).unwrap().format_iso(), "2026-03-01");
    assert_eq!(d.add_days(-1).unwrap().format_dmy(), "27/02/2026");

    let paris = TimeZone::iana("Europe/Paris").unwrap();
    let sod = CivilDate::new(2026, 12, 9)
        .unwrap()
        .start_of_day(&paris)
        .unwrap();
    assert_eq!(sod.format_rfc3339(), "2026-12-08T23:00:00Z");
}

#[test]
fn filename_stamp_and_sql_utc_parsing() {
    let paris = TimeZone::iana("Europe/Paris").unwrap();

    // New compact UTC format ignores legacy_tz.
    let utc_res = parse_filename_stamp("20261209T170037Z-2", &paris).unwrap();
    assert_eq!(
        utc_res.exact().unwrap().format_rfc3339(),
        "2026-12-09T17:00:37Z"
    );

    // Legacy naive format uses legacy_tz.
    let legacy_res = parse_filename_stamp("20261106-120001", &paris).unwrap();
    assert_eq!(
        legacy_res.exact().unwrap().format_rfc3339(),
        "2026-11-06T11:00:01Z"
    );

    // SQLite CURRENT_TIMESTAMP UTC.
    let sql = UtcInstant::parse_utc_sql("2026-11-02 12:46:51").unwrap();
    assert_eq!(sql.format_rfc3339(), "2026-11-02T12:46:51Z");
    assert!(UtcInstant::parse_utc_sql("2026-11-02T12:46:51Z").is_err());
}

#[test]
fn fixed_clock_and_system_tz_and_bounds() {
    let now = UtcInstant::parse_rfc3339("2026-12-09T21:51:37Z").unwrap();
    let fixed = FixedClock::new(
        now,
        TimeZone::fixed(UtcOffset::from_seconds(-18_000).unwrap()),
    );
    assert_eq!(fixed.now().unwrap(), now);
    assert_eq!(
        fixed.time_zone().unwrap().offset_at(now).as_seconds(),
        -18_000
    );

    assert!(UtcOffset::from_seconds(18 * 3_600 + 1).is_err());
    assert!(UtcOffset::from_seconds(-18 * 3_600 - 1).is_err());
    assert!(TimeZone::iana("Mars/Olympus_Mons").is_err());

    let sys_tz = SystemClock.time_zone().unwrap();
    let _ = SystemClock
        .now()
        .unwrap()
        .format_local_dmy_hms(&sys_tz)
        .unwrap();
}

#[test]
fn civil_date_days_math_never_panics_at_the_ends_of_the_calendar() {
    // Midnight of these dates lies outside the instant range (9999-12-30T22:00Z
    // at the top): the day count must still be given, never a panic.
    let top = CivilDate::new(9999, 12, 31).unwrap();
    assert_eq!(top.to_unix_days(), 2_932_896);
    let bottom = CivilDate::new(-9999, 1, 1).unwrap();
    assert_eq!(bottom.to_unix_days(), -4_371_587);
    assert!(top.add_days(1).is_err());
    // The date of the latest instant converts back too.
    let last = UtcInstant::from_unix_secs(253_402_207_200).unwrap();
    assert_eq!(last.utc_date().to_unix_days(), 2_932_895);
}
