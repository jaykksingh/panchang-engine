//! End-to-end checks of the day panchang against DE440s. They skip (and
//! say so) when the ephemeris file is not present: set PANCHANG_EPHEMERIS
//! or put de440s.bsp in third_party/. Reference values come from
//! tools/check/skyfield_reference.py (Skyfield) to well under a second.

use pe_astro::Observer;
use pe_ephem::Spk;
use pe_panchang::*;
use pe_time::{julian_day, Calendar, DateTime};

fn ephemeris() -> Option<Vec<u8>> {
    let from_env = std::env::var("PANCHANG_EPHEMERIS").ok();
    let default = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/de440s.bsp").to_string();
    for path in from_env.into_iter().chain(std::iter::once(default)) {
        if let Ok(data) = std::fs::read(path) {
            return Some(data);
        }
    }
    eprintln!("skipped: de440s.bsp not found (see README)");
    None
}

fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: f64) -> f64 {
    julian_day(&DateTime::new(y, mo, d, h, mi, s), Calendar::Gregorian)
}

const DELHI: (f64, f64) = (28.6139, 77.2090);
const IST: f64 = 5.5;

#[test]
fn delhi_day_matches_the_reference() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let obs = Observer::new(DELHI.0, DELHI.1, 0.0);
    let p = day_panchang(&spk, &obs, 2026, 12, 15, IST).unwrap();
    let midnight = julian_day(&DateTime::date(2026, 12, 15), Calendar::Gregorian);
    let local = |t: f64| (t + IST / 24.0 - midnight) * 86_400.0; // seconds after local midnight
    let hms = |h: f64, m: f64, s: f64| h * 3600.0 + m * 60.0 + s;

    assert!((local(p.sunrise_utc.unwrap()) - hms(7.0, 6.0, 5.2)).abs() < 1.0);
    assert!((local(p.sunset_utc.unwrap()) - hms(17.0, 26.0, 13.2)).abs() < 1.0);

    assert_eq!(p.tithi[0].name, "Shukla Shashthi");
    assert!((local(p.tithi[0].end_utc.unwrap()) - hms(21.0, 19.0, 54.0)).abs() < 1.0);
    assert_eq!(p.tithi[1].name, "Shukla Saptami");
    assert_eq!(p.nakshatra[0].name, "Dhanishta");
    assert!((local(p.nakshatra[0].end_utc.unwrap()) - hms(11.0, 53.0, 44.3)).abs() < 1.0);
    assert_eq!(p.yoga[0].name, "Harshana");
    assert!((local(p.yoga[0].end_utc.unwrap()) - hms(13.0, 39.0, 0.1)).abs() < 1.0);
    assert_eq!(p.karana[0].name, "Kaulava");
    assert!((local(p.karana[0].end_utc.unwrap()) - hms(8.0, 22.0, 8.1)).abs() < 1.0);

    let month = p.month_info.unwrap();
    assert_eq!(month.name, "Margashirsha");
    assert!(!month.adhika);
    assert!(p.shukla);
    assert_eq!(p.weekday, 2);
}

#[test]
fn segments_are_contiguous_and_end_in_order() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let obs = Observer::new(DELHI.0, DELHI.1, 0.0);
    let p = day_panchang(&spk, &obs, 2026, 12, 15, IST).unwrap();
    for segs in [&p.tithi, &p.nakshatra, &p.yoga, &p.karana] {
        assert!(!segs.is_empty());
        for pair in segs.windows(2) {
            assert!(pair[0].end_utc.unwrap() < pair[1].end_utc.unwrap_or(f64::MAX));
        }
        // Every end but the last falls before the next sunrise.
        for seg in &segs[..segs.len() - 1] {
            assert!(seg.end_utc.unwrap() < p.next_sunrise_utc.unwrap());
        }
    }
}

#[test]
fn elements_change_at_the_reported_instant() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let start = utc(2026, 12, 15, 1, 36, 0.0);
    for element in Element::ALL {
        let end = element.next_change(&spk, start).unwrap().unwrap();
        let before = SunMoon::at(&spk, end - 1.0 / 86_400.0).unwrap();
        let after = SunMoon::at(&spk, end + 1.0 / 86_400.0).unwrap();
        assert_ne!(element.index_at(&before), element.index_at(&after));
        assert_eq!(
            (element.index_at(&before) + 1) % element.count(),
            element.index_at(&after)
        );
    }
}

#[test]
fn month_names_and_the_adhika_month_of_2026() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let month = |y, m, d| lunar_month(&spk, utc(y, m, d, 6, 0, 0.0)).unwrap().unwrap();
    // Ugadi 2026 (19 March) begins Chaitra.
    assert_eq!(month(2026, 3, 25).name, "Chaitra");
    // 2026 has an adhika Jyeshtha from mid May to mid June.
    let adhika = month(2026, 6, 1);
    assert_eq!(adhika.name, "Jyeshtha");
    assert!(adhika.adhika);
    let nija = month(2026, 7, 1);
    assert_eq!(nija.name, "Jyeshtha");
    assert!(!nija.adhika);
}

#[test]
fn polar_night_has_no_sunrise_and_midnight_sun_no_set() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let tromso = Observer::new(69.65, 18.96, 0.0);
    let winter = day_panchang(&spk, &tromso, 2026, 12, 15, 1.0).unwrap();
    assert!(winter.sunrise_utc.is_none() && winter.sunset_utc.is_none());
    assert!(!winter.tithi.is_empty());
    let summer = day_panchang(&spk, &tromso, 2026, 6, 21, 2.0).unwrap();
    assert!(summer.sunrise_utc.is_none());
}

#[test]
fn southern_and_western_hemispheres() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let sydney = Observer::new(-33.8688, 151.2093, 0.0);
    let p = day_panchang(&spk, &sydney, 2026, 12, 15, 11.0).unwrap();
    let day = p.sunset_utc.unwrap() - p.sunrise_utc.unwrap();
    assert!((day * 24.0 - 14.4).abs() < 0.3, "{}", day * 24.0);
    let nyc = Observer::new(40.7128, -74.0060, 0.0);
    let p = day_panchang(&spk, &nyc, 2026, 12, 15, -5.0).unwrap();
    let day = p.sunset_utc.unwrap() - p.sunrise_utc.unwrap();
    assert!((day * 24.0 - 9.3).abs() < 0.2, "{}", day * 24.0);
}
