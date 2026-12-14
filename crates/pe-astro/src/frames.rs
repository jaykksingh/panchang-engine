//! Reference frames: IAU 2006 precession, frame bias, nutation, and Earth
//! rotation, tied together in an [`Epoch`] that is computed once per
//! instant and shared by every body.
//!
//! Sources:
//! - Capitaine, Wallace and Chapront (2003), "Expressions for IAU 2000
//!   precession quantities", A&A 412, 567.
//! - Wallace and Capitaine (2006), "Precession-nutation procedures
//!   consistent with IAU 2006 resolutions", A&A 459, 981: the
//!   Fukushima-Williams angles used below (their eq. 4 and 5) and the
//!   composition R1(-eps) R3(-psi) R1(phi) R3(gamma).
//! - Capitaine, Wallace and Chapront (2003), A&A 406, 1135: Earth rotation
//!   angle and GMST expressions.

use crate::math::{mat_mul, r1, r3, Mat3};
use crate::nutation::{nutation, omega};
use pe_time::{tdb_minus_tt, ut1_minus_utc, utc_to_tt, J2000, SECONDS_PER_DAY};
use std::f64::consts::{PI, TAU};

pub const ARCSEC_TO_RAD: f64 = PI / (180.0 * 3600.0);

fn poly(t: f64, c: &[f64]) -> f64 {
    c.iter().rev().fold(0.0, |acc, &k| acc * t + k)
}

/// Fukushima-Williams angles (gamma_bar, phi_bar, psi_bar) and the mean
/// obliquity epsilon_A, in radians, at `t` Julian centuries of TT.
pub fn precession_angles(t: f64) -> (f64, f64, f64, f64) {
    let gamb = poly(
        t,
        &[
            -0.052_928,
            10.556_378,
            0.493_204_4,
            -0.000_312_38,
            -0.000_002_788,
            0.000_000_026_0,
        ],
    );
    let phib = poly(
        t,
        &[
            84_381.412_819,
            -46.811_016,
            0.051_126_8,
            0.000_532_89,
            -0.000_000_440,
            -0.000_000_017_6,
        ],
    );
    let psib = poly(
        t,
        &[
            -0.041_775,
            5_038.481_484,
            1.558_417_5,
            -0.000_185_22,
            -0.000_026_452,
            -0.000_000_014_8,
        ],
    );
    let epsa = poly(
        t,
        &[
            84_381.406,
            -46.836_769,
            -0.000_183_1,
            0.002_003_40,
            -0.000_000_576,
            -0.000_000_043_4,
        ],
    );
    (
        gamb * ARCSEC_TO_RAD,
        phib * ARCSEC_TO_RAD,
        psib * ARCSEC_TO_RAD,
        epsa * ARCSEC_TO_RAD,
    )
}

/// Earth rotation angle (radians, 0 to 2 pi) at a UT1 Julian day
/// (IERS Conventions 2003, eq. 5.15).
pub fn earth_rotation_angle(jd_ut1: f64) -> f64 {
    let d = jd_ut1 - J2000;
    // Split the day count so the fraction keeps full precision.
    let whole = d.floor();
    let frac = d - whole;
    let turns = 0.779_057_273_264_0
        + 0.002_737_811_911_354_48 * whole
        + frac
        + 0.002_737_811_911_354_48 * frac;
    (turns % 1.0 * TAU).rem_euclid(TAU)
}

/// Greenwich mean sidereal time, radians, from UT1 and TT (Capitaine et
/// al. 2003, A&A 406, 1135, as adopted by IAU 2006).
pub fn gmst(jd_ut1: f64, jd_tt: f64) -> f64 {
    let t = (jd_tt - J2000) / 36525.0;
    let p = poly(
        t,
        &[
            0.014_506,
            4_612.156_534,
            1.391_581_7,
            -0.000_000_44,
            -0.000_029_956,
            -0.000_000_036_8,
        ],
    );
    (earth_rotation_angle(jd_ut1) + p * ARCSEC_TO_RAD).rem_euclid(TAU)
}

/// Everything about one instant that does not depend on the body.
#[derive(Debug, Clone, Copy)]
pub struct Epoch {
    pub jd_utc: f64,
    pub jd_tt: f64,
    pub jd_ut1: f64,
    /// TDB - TT in seconds.
    pub tdb_minus_tt: f64,
    /// Julian centuries of TT since J2000.
    pub t: f64,
    /// Nutation in longitude and obliquity, radians.
    pub dpsi: f64,
    pub deps: f64,
    /// Mean obliquity of date, radians.
    pub mean_obliquity: f64,
    /// Greenwich apparent sidereal time, radians.
    pub gast: f64,
    /// Frame bias, precession and nutation: GCRS to true equator and
    /// equinox of date.
    pub npb: Mat3,
}

impl Epoch {
    pub fn from_utc(jd_utc: f64) -> Self {
        let jd_tt = utc_to_tt(jd_utc);
        let jd_ut1 = jd_utc + ut1_minus_utc(jd_utc) / SECONDS_PER_DAY;
        let t = (jd_tt - J2000) / 36525.0;
        let (dpsi, deps) = nutation(t);
        let (gamb, phib, psib, epsa) = precession_angles(t);
        let psi = psib + dpsi;
        let eps = epsa + deps;
        let npb = mat_mul(
            &r1(-eps),
            &mat_mul(&r3(-psi), &mat_mul(&r1(phib), &r3(gamb))),
        );
        // Equation of the equinoxes: the main term and the two largest
        // complementary terms (IERS Conventions 2003, eq. 5.? / 2000 model).
        let om = omega(t);
        let ee = dpsi * epsa.cos()
            + (0.002_64 * om.sin() + 0.000_063 * (2.0 * om).sin()) * ARCSEC_TO_RAD;
        Epoch {
            jd_utc,
            jd_tt,
            jd_ut1,
            tdb_minus_tt: tdb_minus_tt(jd_tt),
            t,
            dpsi,
            deps,
            mean_obliquity: epsa,
            gast: (gmst(jd_ut1, jd_tt) + ee).rem_euclid(TAU),
            npb,
        }
    }

    /// True obliquity of date (mean plus nutation), radians.
    pub fn true_obliquity(&self) -> f64 {
        self.mean_obliquity + self.deps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precession_matrix_is_a_rotation() {
        for jd in [2_415_020.5, 2_451_545.0, 2_461_388.5, 2_488_069.5] {
            let e = Epoch::from_utc(jd);
            let m = e.npb;
            let mt = crate::math::transpose(&m);
            let id = mat_mul(&m, &mt);
            for (i, row) in id.iter().enumerate() {
                for (j, &x) in row.iter().enumerate() {
                    let want = if i == j { 1.0 } else { 0.0 };
                    assert!((x - want).abs() < 1e-14);
                }
            }
        }
    }

    #[test]
    fn j2000_obliquity_and_bias() {
        let (_, _, _, eps) = precession_angles(0.0);
        assert!((eps / ARCSEC_TO_RAD - 84_381.406).abs() < 1e-9);
        // At J2000 the frame bias plus nutation is below 20 arcseconds.
        let e = Epoch::from_utc(2_451_545.0 - 64.184 / 86_400.0);
        let x = e.npb[0][1]
            .abs()
            .max(e.npb[0][2].abs())
            .max(e.npb[1][2].abs());
        assert!(x < 1e-4);
    }

    #[test]
    fn sidereal_time_at_j2000() {
        // Meeus: GMST at 2000 Jan 1 12h UT1 is 18h 41m 50.548s = 280.46061837 deg.
        let g = gmst(2_451_545.0, 2_451_545.0).to_degrees();
        assert!((g - 280.460_618_37).abs() < 2e-5, "{g}");
        // One sidereal day later the angle repeats.
        let g2 = gmst(2_451_545.0 + 1.0 / 1.002_737_909_35, 2_451_545.0).to_degrees();
        assert!((g2 - g).abs() < 1e-4, "{g2}");
    }
}
