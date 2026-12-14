//! Apparent places against Skyfield reference values (DE440s). Skipped
//! when the ephemeris file is absent: set PANCHANG_EPHEMERIS or put
//! de440s.bsp in third_party/.

use pe_astro::{apparent_place, Epoch};
use pe_ephem::{body, Spk};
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

#[test]
fn sun_and_moon_match_skyfield_on_2026_12_15() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    let jd = julian_day(&DateTime::new(2026, 12, 15, 0, 0, 0.0), Calendar::Gregorian);
    let epoch = Epoch::from_utc(jd);
    let sun = apparent_place(&spk, body::SUN, &epoch).unwrap();
    let moon = apparent_place(&spk, body::MOON, &epoch).unwrap();
    // Skyfield 1.55, apparent, ecliptic and equator of date (degrees).
    let cases = [
        (sun.lon_deg, 263.010_569_680),
        (sun.ra_deg, 262.389_109_499),
        (sun.dec_deg, -23.253_146_369),
        (moon.lon_deg, 327.691_146_204),
        (moon.ra_deg, 329.705_314_924),
        (moon.dec_deg, -11.815_260_923),
    ];
    for (mine, theirs) in cases {
        // 0.005 arcsecond: the difference is the IAU 2000B truncation.
        assert!((mine - theirs).abs() * 3600.0 < 0.005, "{mine} vs {theirs}");
    }
    assert!((sun.distance_km / 149_597_870.7 - 0.9847).abs() < 0.001);
    assert!((moon.distance_km - 385_000.0).abs() < 25_000.0);
}

#[test]
fn the_sun_stays_on_the_ecliptic() {
    let Some(data) = ephemeris() else { return };
    let spk = Spk::parse(&data).unwrap();
    for day in 0..12 {
        let jd = julian_day(
            &DateTime::new(2026, 1 + day, 15, 12, 0, 0.0),
            Calendar::Gregorian,
        );
        let sun = apparent_place(&spk, body::SUN, &Epoch::from_utc(jd)).unwrap();
        // Ecliptic latitude of the Sun is under 1.2 arcseconds.
        assert!(sun.lat_deg.abs() * 3600.0 < 1.2, "{}", sun.lat_deg);
    }
}
