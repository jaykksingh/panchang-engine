//! Calendars, Julian days and time scales.
//!
//! * Julian day numbers to and from proleptic Gregorian and Julian calendar
//!   dates (Meeus, "Astronomical Algorithms", chapter 7).
//! * UTC to TAI using a built-in leap-second table (IERS Bulletin C).
//! * TT = TAI + 32.184 s.
//! * TDB - TT from the two leading periodic terms (Fairhead and Bretagnon);
//!   good to about 30 microseconds, far below anything a panchang needs.
//! * Delta T = TT - UT1 for dates without leap seconds, from the
//!   Espenak-Meeus polynomials (NASA eclipse web site), 1600 to 2400.
//!
//! A Julian day here is an `f64`. Near the present day its resolution is
//! about 40 microseconds, which is enough; event times are reported to the
//! second.

/// Julian day of J2000.0 (2000-01-01 12:00 TT).
pub const J2000: f64 = 2_451_545.0;
/// TT - TAI, seconds.
pub const TT_MINUS_TAI: f64 = 32.184;
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// Which calendar a civil date is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calendar {
    /// Proleptic Gregorian, valid for any year.
    Gregorian,
    /// Proleptic Julian, valid for any year.
    Julian,
}

/// A civil date and time of day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: f64,
}

impl DateTime {
    pub fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: f64) -> Self {
        DateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }

    pub fn date(year: i32, month: u32, day: u32) -> Self {
        DateTime::new(year, month, day, 0, 0, 0.0)
    }

    fn day_fraction(&self) -> f64 {
        (self.hour as f64 * 3600.0 + self.minute as f64 * 60.0 + self.second) / SECONDS_PER_DAY
    }
}

/// Parses `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM[:SS[.fff]]`. A leading minus sign
/// gives an astronomical year (year 0 is 1 BCE).
pub fn parse_datetime(text: &str) -> Option<DateTime> {
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((d, t)) => (d, Some(t)),
        None => (text, None),
    };
    let (negative, date) = match date.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, date),
    };
    let mut parts = date.split('-');
    let mut year: i32 = parts.next()?.parse().ok()?;
    if negative {
        year = -year;
    }
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || day == 0 || day > 31 {
        return None;
    }
    let mut dt = DateTime::date(year, month, day);
    if let Some(time) = time {
        let mut t = time.split(':');
        dt.hour = t.next()?.parse().ok()?;
        dt.minute = t.next()?.parse().ok()?;
        dt.second = match t.next() {
            Some(s) => s.parse().ok()?,
            None => 0.0,
        };
        if t.next().is_some() || dt.hour > 23 || dt.minute > 59 || !(0.0..61.0).contains(&dt.second)
        {
            return None;
        }
    }
    Some(dt)
}

/// Julian day of a civil date and time in the given calendar.
pub fn julian_day(dt: &DateTime, calendar: Calendar) -> f64 {
    let (mut y, mut m) = (dt.year as i64, dt.month as i64);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let b = match calendar {
        Calendar::Gregorian => {
            let a = y.div_euclid(100);
            2 - a + a.div_euclid(4)
        }
        Calendar::Julian => 0,
    };
    let days = (365.25 * (y + 4716) as f64).floor() + (30.6001 * (m + 1) as f64).floor();
    days + dt.day as f64 + b as f64 - 1524.5 + dt.day_fraction()
}

/// Civil date and time of a Julian day in the given calendar.
pub fn from_julian_day(jd: f64, calendar: Calendar) -> DateTime {
    let shifted = jd + 0.5;
    let z = shifted.floor();
    let mut f = shifted - z;
    let a = match calendar {
        Calendar::Gregorian => {
            let alpha = ((z - 1_867_216.25) / 36_524.25).floor();
            z + 1.0 + alpha - (alpha / 4.0).floor()
        }
        Calendar::Julian => z,
    };
    let b = a + 1524.0;
    let c = ((b - 122.1) / 365.25).floor();
    let d = (365.25 * c).floor();
    let e = ((b - d) / 30.6001).floor();
    let mut day = b - d - (30.6001 * e).floor();
    let month = if e < 14.0 { e - 1.0 } else { e - 13.0 };
    let year = if month > 2.0 { c - 4716.0 } else { c - 4715.0 };

    // Round to the millisecond so that 12:00:00 does not print as 11:59:59.999.
    let mut ms = (f * SECONDS_PER_DAY * 1000.0).round();
    if ms >= SECONDS_PER_DAY * 1000.0 {
        // Rolled into the next day; recompute from the next whole day.
        let next = from_julian_day(z + 0.5, calendar);
        return DateTime::date(next.year, next.month, next.day);
    }
    f = ms / 1000.0;
    let hour = (f / 3600.0).floor();
    ms -= hour * 3_600_000.0;
    let minute = (ms / 60_000.0).floor();
    let second = (ms - minute * 60_000.0) / 1000.0;
    day = day.floor();
    DateTime::new(
        year as i32,
        month as u32,
        day as u32,
        hour as u32,
        minute as u32,
        second,
    )
}

/// Leap seconds: (UTC Julian day at 0h of the day the new offset starts,
/// TAI - UTC in seconds), from IERS Bulletin C. No leap second has been
/// announced after 2017-01-01.
pub const LEAP_SECONDS: [(f64, f64); 28] = [
    (2_441_317.5, 10.0), // 1972-01-01
    (2_441_499.5, 11.0), // 1972-07-01
    (2_441_683.5, 12.0), // 1973-01-01
    (2_442_048.5, 13.0), // 1974-01-01
    (2_442_413.5, 14.0), // 1975-01-01
    (2_442_778.5, 15.0), // 1976-01-01
    (2_443_144.5, 16.0), // 1977-01-01
    (2_443_509.5, 17.0), // 1978-01-01
    (2_443_874.5, 18.0), // 1979-01-01
    (2_444_239.5, 19.0), // 1980-01-01
    (2_444_786.5, 20.0), // 1981-07-01
    (2_445_151.5, 21.0), // 1982-07-01
    (2_445_516.5, 22.0), // 1983-07-01
    (2_446_247.5, 23.0), // 1985-07-01
    (2_447_161.5, 24.0), // 1988-01-01
    (2_447_892.5, 25.0), // 1990-01-01
    (2_448_257.5, 26.0), // 1991-01-01
    (2_448_804.5, 27.0), // 1992-07-01
    (2_449_169.5, 28.0), // 1993-07-01
    (2_449_534.5, 29.0), // 1994-07-01
    (2_450_083.5, 30.0), // 1996-01-01
    (2_450_630.5, 31.0), // 1997-07-01
    (2_451_179.5, 32.0), // 1999-01-01
    (2_453_736.5, 33.0), // 2006-01-01
    (2_454_832.5, 34.0), // 2009-01-01
    (2_456_109.5, 35.0), // 2012-07-01
    (2_457_204.5, 36.0), // 2015-07-01
    (2_457_754.5, 37.0), // 2017-01-01
];

/// TAI - UTC in seconds at a UTC Julian day, or `None` before 1972, where
/// UTC had rubber seconds and Delta T is used instead.
pub fn tai_minus_utc(jd_utc: f64) -> Option<f64> {
    LEAP_SECONDS
        .iter()
        .rev()
        .find(|(start, _)| jd_utc >= *start)
        .map(|(_, offset)| *offset)
}

/// Delta T = TT - UT1 in seconds at 1 January of each year 1972-2026,
/// rounded to 0.01 s. These are the observed values from the IERS Earth
/// orientation series as published by USNO (public data); 2025 and 2026
/// are the IERS predictions at the time of writing.
const DELTA_T_OBSERVED: [f64; 55] = [
    42.14, 43.37, 44.48, 45.48, 46.46, 47.52, 48.53, 49.59, 50.54, 51.38, 52.17, 52.96, 53.79,
    54.34, 54.87, 55.32, 55.82, 56.30, 56.86, 57.57, 58.31, 59.12, 59.98, 60.79, 61.63, 62.30,
    62.97, 63.47, 63.83, 64.09, 64.30, 64.47, 64.57, 64.69, 64.85, 65.15, 65.46, 65.78, 66.07,
    66.32, 66.60, 66.91, 67.28, 67.64, 68.10, 68.59, 68.97, 69.22, 69.36, 69.36, 69.29, 69.20,
    69.18, 69.14, 69.11,
];
const DELTA_T_FIRST_YEAR: f64 = 1972.0;

/// Delta T = TT - UT1 in seconds for a decimal year.
///
/// 1972-2026: linear interpolation in the observed table above (the
/// error is a few hundredths of a second). 2026-2050: the last value plus
/// 0.1 s a year, a guess, because Earth's rotation cannot be predicted
/// that far; expect errors of a few tenths of a second. After 2050 the
/// Espenak-Meeus polynomials (see [`delta_t_model`]) shifted to join, and
/// the long-term parabola outside 1600-2400. Before 1972 the polynomials
/// alone: tens of seconds before 1900 and a few seconds around 1950.
pub fn delta_t(year: f64) -> f64 {
    let last = DELTA_T_FIRST_YEAR + (DELTA_T_OBSERVED.len() - 1) as f64;
    let end = DELTA_T_OBSERVED[DELTA_T_OBSERVED.len() - 1];
    if (DELTA_T_FIRST_YEAR..=last).contains(&year) {
        let x = year - DELTA_T_FIRST_YEAR;
        let i = (x.floor() as usize).min(DELTA_T_OBSERVED.len() - 2);
        let f = x - i as f64;
        return DELTA_T_OBSERVED[i] * (1.0 - f) + DELTA_T_OBSERVED[i + 1] * f;
    }
    if year > last && year < 2050.0 {
        return end + 0.1 * (year - last);
    }
    if year >= 2050.0 {
        let join = end + 0.1 * (2050.0 - last) - delta_t_model(2050.0);
        return delta_t_model(year) + join;
    }
    delta_t_model(year)
}

/// Delta T from the Espenak-Meeus polynomials alone. Outside 1600-2400 it
/// falls back to the long-term parabola -20 + 32 u^2, u = (year - 1820) / 100.
pub fn delta_t_model(year: f64) -> f64 {
    let y = year;
    if !(1600.0..2400.0).contains(&y) {
        let u = (y - 1820.0) / 100.0;
        return -20.0 + 32.0 * u * u;
    }
    if y < 1700.0 {
        let t = y - 1600.0;
        120.0 - 0.9808 * t - 0.01532 * t * t + t * t * t / 7129.0
    } else if y < 1800.0 {
        let t = y - 1700.0;
        8.83 + 0.1603 * t - 0.005_928_5 * t * t + 0.000_133_36 * t.powi(3) - t.powi(4) / 1_174_000.0
    } else if y < 1860.0 {
        let t = y - 1800.0;
        13.72 - 0.332_447 * t + 0.006_861_2 * t * t + 0.004_111_6 * t.powi(3)
            - 0.000_374_36 * t.powi(4)
            + 0.000_012_127_2 * t.powi(5)
            - 0.000_000_169_9 * t.powi(6)
            + 0.000_000_000_875 * t.powi(7)
    } else if y < 1900.0 {
        let t = y - 1860.0;
        7.62 + 0.5737 * t - 0.251_754 * t * t + 0.016_806_68 * t.powi(3)
            - 0.000_447_362_4 * t.powi(4)
            + t.powi(5) / 233_174.0
    } else if y < 1920.0 {
        let t = y - 1900.0;
        -2.79 + 1.494_119 * t - 0.059_893_9 * t * t + 0.006_196_6 * t.powi(3)
            - 0.000_197 * t.powi(4)
    } else if y < 1941.0 {
        let t = y - 1920.0;
        21.20 + 0.844_93 * t - 0.076_100 * t * t + 0.002_093_6 * t.powi(3)
    } else if y < 1961.0 {
        let t = y - 1950.0;
        29.07 + 0.407 * t - t * t / 233.0 + t.powi(3) / 2547.0
    } else if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + 1.067 * t - t * t / 260.0 - t.powi(3) / 718.0
    } else if y < 2005.0 {
        let t = y - 2000.0;
        63.86 + 0.3345 * t - 0.060_374 * t * t
            + 0.001_727_5 * t.powi(3)
            + 0.000_651_814 * t.powi(4)
            + 0.000_023_735_99 * t.powi(5)
    } else if y < 2050.0 {
        let t = y - 2000.0;
        62.92 + 0.322_17 * t + 0.005_589 * t * t
    } else if y < 2150.0 {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u - 0.5628 * (2150.0 - y)
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    }
}

/// Decimal year of a Julian day (Gregorian), for Delta T lookups.
pub fn decimal_year(jd: f64) -> f64 {
    2000.0 + (jd - J2000) / 365.2425
}

/// TT Julian day from a UTC Julian day. Uses leap seconds from 1972 on and
/// Delta T (treating UTC as UT1) before then.
pub fn utc_to_tt(jd_utc: f64) -> f64 {
    let seconds = match tai_minus_utc(jd_utc) {
        Some(leap) => leap + TT_MINUS_TAI,
        None => delta_t(decimal_year(jd_utc)),
    };
    jd_utc + seconds / SECONDS_PER_DAY
}

/// UT1 - UTC in seconds at a UTC Julian day, from TAI - UTC and Delta T:
/// UT1 = TT - Delta T. Zero before 1972 (UTC is treated as UT1 there).
pub fn ut1_minus_utc(jd_utc: f64) -> f64 {
    match tai_minus_utc(jd_utc) {
        Some(leap) => leap + TT_MINUS_TAI - delta_t(decimal_year(jd_utc)),
        None => 0.0,
    }
}

/// TDB - TT in seconds at a TT Julian day: the two leading terms of the
/// Fairhead-Bretagnon series (the form in the Explanatory Supplement),
/// with `g` the Earth's mean anomaly. Error about 30 microseconds, far
/// below the one-second event target; the full series is a later step.
pub fn tdb_minus_tt(jd_tt: f64) -> f64 {
    let g = (357.53 + 0.985_600_28 * (jd_tt - J2000)).to_radians();
    0.001_657 * g.sin() + 0.000_013_85 * (2.0 * g).sin()
}

/// TDB Julian day from a TT Julian day.
pub fn tt_to_tdb(jd_tt: f64) -> f64 {
    jd_tt + tdb_minus_tt(jd_tt) / SECONDS_PER_DAY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j2000_epoch() {
        let dt = DateTime::new(2000, 1, 1, 12, 0, 0.0);
        assert_eq!(julian_day(&dt, Calendar::Gregorian), J2000);
    }

    #[test]
    fn known_julian_days() {
        // Meeus, Astronomical Algorithms, chapter 7.
        let cases: [(i32, u32, f64, Calendar, f64); 8] = [
            (1957, 10, 4.81, Calendar::Gregorian, 2_436_116.31),
            (1987, 1, 27.0, Calendar::Gregorian, 2_446_822.5),
            (1988, 6, 19.5, Calendar::Gregorian, 2_447_332.0),
            (1600, 1, 1.0, Calendar::Gregorian, 2_305_447.5),
            (837, 4, 10.3, Calendar::Julian, 2_026_871.8),
            (-1000, 7, 12.5, Calendar::Julian, 1_356_001.0),
            (-4712, 1, 1.5, Calendar::Julian, 0.0),
            (1582, 10, 4.0, Calendar::Julian, 2_299_159.5),
        ];
        for (y, m, d, cal, expected) in cases {
            let day = d.floor();
            let dt = DateTime::new(y, m, day as u32, 0, 0, (d - day) * SECONDS_PER_DAY);
            let jd = julian_day(&dt, cal);
            assert!(
                (jd - expected).abs() < 1e-6,
                "{y}-{m}-{d}: {jd} != {expected}"
            );
        }
        // The Gregorian reform: Julian 4 October 1582 was followed by
        // Gregorian 15 October 1582.
        let reform = julian_day(&DateTime::date(1582, 10, 15), Calendar::Gregorian);
        assert_eq!(reform, 2_299_160.5);
    }

    #[test]
    fn round_trips() {
        let mut jd = 1_000_000.25;
        while jd < 3_000_000.0 {
            for cal in [Calendar::Gregorian, Calendar::Julian] {
                let back = julian_day(&from_julian_day(jd, cal), cal);
                assert!((back - jd).abs() < 1e-8, "{cal:?} {jd} -> {back}");
            }
            jd += 3_217.137;
        }
        let noon = from_julian_day(J2000, Calendar::Gregorian);
        assert_eq!(noon, DateTime::new(2000, 1, 1, 12, 0, 0.0));
    }

    #[test]
    fn parses_dates() {
        assert_eq!(
            parse_datetime("2026-03-19T05:43:10"),
            Some(DateTime::new(2026, 3, 19, 5, 43, 10.0))
        );
        assert_eq!(
            parse_datetime("-0500-01-01"),
            Some(DateTime::date(-500, 1, 1))
        );
        assert_eq!(parse_datetime("2026-13-01"), None);
        assert_eq!(parse_datetime("2026-01-01T25:00"), None);
        assert_eq!(parse_datetime("hello"), None);
    }

    #[test]
    fn leap_seconds() {
        assert_eq!(tai_minus_utc(2_441_317.0), None);
        assert_eq!(tai_minus_utc(2_441_317.5), Some(10.0));
        assert_eq!(tai_minus_utc(2_457_754.4), Some(36.0));
        assert_eq!(tai_minus_utc(2_457_754.5), Some(37.0));
        assert_eq!(tai_minus_utc(2_461_000.0), Some(37.0));
        // TT - UTC is 69.184 s after 2017.
        let jd = 2_461_000.0;
        assert!(((utc_to_tt(jd) - jd) * SECONDS_PER_DAY - 69.184).abs() < 1e-4);
    }

    #[test]
    fn delta_t_matches_published_values() {
        // Values from the NASA eclipse site tables and Skyfield's
        // built-in series, within a few seconds.
        let cases: [(f64, f64, f64); 6] = [
            (1600.0, 120.0, 12.0),
            (1800.0, 13.7, 1.0),
            (1900.0, -2.8, 1.0),
            (1950.0, 29.1, 1.0),
            (2000.0, 63.9, 1.0),
            (2026.0, 69.1, 0.1),
        ];
        for (year, expected, tolerance) in cases {
            let dt = delta_t(year);
            assert!((dt - expected).abs() < tolerance, "{year}: {dt}");
        }
        // Continuous across the 2150 join and the 2400 fallback.
        assert!((delta_t(2149.999) - delta_t(2150.0)).abs() < 0.01);
        assert!(delta_t(2400.0) > 600.0);
    }

    #[test]
    fn delta_t_is_continuous_and_ut1_is_close_to_utc() {
        for year in [2000.0, 2026.0, 2049.999, 2050.0, 2149.999, 2150.0] {
            assert!(
                (delta_t(year - 1e-6) - delta_t(year + 1e-6)).abs() < 0.01,
                "{year}"
            );
        }
        // |UT1 - UTC| stays under 0.9 s in the table years.
        let jd = julian_day(&DateTime::date(2026, 12, 15), Calendar::Gregorian);
        assert!(ut1_minus_utc(jd).abs() < 0.9);
        assert_eq!(ut1_minus_utc(2_440_000.5), 0.0);
    }

    #[test]
    fn tdb_is_within_two_milliseconds_of_tt() {
        let mut jd = 2_305_447.5;
        while jd < 2_597_641.5 {
            assert!(tdb_minus_tt(jd).abs() < 0.0018);
            jd += 37.3;
        }
        // Annual term: near +1.66 ms in early April (mean anomaly 90 degrees).
        let april = julian_day(&DateTime::date(2026, 4, 4), Calendar::Gregorian);
        assert!(tdb_minus_tt(april) > 0.0015);
    }
}
