//! Lahiri (Chitrapaksha) ayanamsa.
//!
//! Definition used: 23 deg 15' 00.658" at the Indian Calendar Reform
//! Committee epoch, 1956 March 21, 0h (Report of the Calendar Reform
//! Committee, 1955), measured from the mean equinox of date. It advances
//! with the IAU 2006 general precession in longitude p_A (Capitaine,
//! Wallace and Chapront 2003, A&A 412, 567, eq. 39):
//! p_A = 5028.796195 t + 1.1054348 t^2 + 0.00007964 t^3
//!       - 0.000023857 t^4 - 0.0000000383 t^5 arcseconds, t in centuries.
//!
//! Sidereal longitudes in this crate are `tropical - nutation - ayanamsa`:
//! the star-fixed zodiac does not nutate. Other published Lahiri
//! implementations differ from this one by a few arcseconds (they pick a
//! different reference epoch or treat nutation differently); one
//! arcsecond is about 2 seconds of Moon time.

use pe_time::{julian_day, Calendar, DateTime, J2000};

fn general_precession_arcsec(t: f64) -> f64 {
    t * (5_028.796_195
        + t * (1.105_434_8 + t * (0.000_079_64 + t * (-0.000_023_857 + t * -0.000_000_038_3))))
}

/// Mean Lahiri ayanamsa in degrees at a TT Julian day.
pub fn lahiri(jd_tt: f64) -> f64 {
    let t0 = (julian_day(&DateTime::date(1956, 3, 21), Calendar::Gregorian) - J2000) / 36525.0;
    let t = (jd_tt - J2000) / 36525.0;
    let base = 23.0 + 15.0 / 60.0 + 0.658 / 3600.0;
    base + (general_precession_arcsec(t) - general_precession_arcsec(t0)) / 3600.0
}

/// Radians version of [`lahiri`].
pub fn lahiri_rad(jd_tt: f64) -> f64 {
    lahiri(jd_tt).to_radians()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_value_at_the_reform_epoch_and_j2000() {
        let epoch = julian_day(&DateTime::date(1956, 3, 21), Calendar::Gregorian);
        assert!((lahiri(epoch) - 23.250_182_8).abs() < 1e-6);
        // Lahiri ayanamsa at J2000 is quoted as about 23.853 degrees.
        let a = lahiri(J2000);
        assert!((a - 23.853).abs() < 0.01, "{a}");
        // About 50.3 arcseconds a year.
        let rate = (lahiri(J2000 + 36525.0) - lahiri(J2000)) * 3600.0;
        assert!((rate - 5029.9).abs() < 1.0, "{rate}");
    }
}
