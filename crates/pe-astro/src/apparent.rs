//! Apparent geocentric places of the Sun and Moon.
//!
//! Chain: barycentric states from the ephemeris, light time (iterated),
//! annual aberration from the Earth's barycentric velocity, then frame
//! bias, IAU 2006 precession and IAU 2000B nutation to the true equator
//! and equinox of date, and a rotation by the true obliquity to the
//! ecliptic of date.
//!
//! Not included: gravitational light deflection (under 0.01 arcsecond for
//! the Moon, and absent for the Sun itself), polar motion, and the
//! Earth's diurnal aberration at the observer.

use crate::frames::Epoch;
use crate::math::{dot, mat_vec, norm, r1, scale, sub, unit, Vec3};
use pe_ephem::{body, Error, Spk, Tdb};
use pe_time::SECONDS_PER_DAY;

/// Speed of light, km/s.
pub const C_KM_S: f64 = 299_792.458;

/// An apparent place in the true equator and equinox of date frame.
#[derive(Debug, Clone, Copy)]
pub struct Apparent {
    /// Geocentric position in the true equator and equinox of date, km.
    pub position: Vec3,
    pub distance_km: f64,
    /// Apparent right ascension and declination, degrees.
    pub ra_deg: f64,
    pub dec_deg: f64,
    /// Apparent ecliptic longitude (0 to 360) and latitude of date,
    /// degrees, measured from the true equinox.
    pub lon_deg: f64,
    pub lat_deg: f64,
}

/// Relativistic annual aberration of the unit direction `p` for an
/// observer with velocity `v` (in units of c). Explanatory Supplement to
/// the Astronomical Almanac (3rd ed., 2013), eq. 7.40; see also Klioner
/// (2003), AJ 125, 1580.
pub fn aberration(p: Vec3, v: Vec3) -> Vec3 {
    let pv = dot(p, v);
    let inv_beta = (1.0 - dot(v, v)).sqrt();
    let w = 1.0 + pv / (1.0 + inv_beta);
    let out = [
        inv_beta * p[0] + w * v[0],
        inv_beta * p[1] + w * v[1],
        inv_beta * p[2] + w * v[2],
    ];
    unit(scale(out, 1.0 / (1.0 + pv)))
}

/// Apparent geocentric place of `target` (a NAIF code such as
/// `body::SUN` or `body::MOON`) at `epoch`.
pub fn apparent_place(spk: &Spk, target: i32, epoch: &Epoch) -> Result<Apparent, Error> {
    let tdb = Tdb::from_jd(epoch.jd_tt, epoch.tdb_minus_tt / SECONDS_PER_DAY);
    let earth = spk.state_from_ssb_at(body::EARTH, tdb)?;

    // Light time: where the body was when the light left it.
    let mut tau = 0.0;
    let mut geometric = [0.0; 3];
    for _ in 0..4 {
        let t_emit = Tdb::from_jd(tdb.jd1, tdb.jd2 - tau / SECONDS_PER_DAY);
        let target_state = spk.state_from_ssb_at(target, t_emit)?;
        geometric = sub(target_state.position, earth.position);
        tau = norm(geometric) / C_KM_S;
    }
    let distance = norm(geometric);
    let direction = aberration(unit(geometric), scale(earth.velocity, 1.0 / C_KM_S));

    let position = scale(mat_vec(&epoch.npb, direction), distance);
    let [x, y, z] = position;
    let ra_deg = y.atan2(x).to_degrees().rem_euclid(360.0);
    let dec_deg = (z / distance).asin().to_degrees();
    let ecl = mat_vec(&r1(epoch.true_obliquity()), position);
    Ok(Apparent {
        position,
        distance_km: distance,
        ra_deg,
        dec_deg,
        lon_deg: ecl[1].atan2(ecl[0]).to_degrees().rem_euclid(360.0),
        lat_deg: (ecl[2] / distance).asin().to_degrees(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aberration_has_the_known_size() {
        // Earth's speed is about 29.78 km/s: the maximum shift is
        // v/c = 20.49 arcseconds, at 90 degrees to the motion.
        let v = [0.0, 29.78 / C_KM_S, 0.0];
        let p = [1.0, 0.0, 0.0];
        let q = aberration(p, v);
        let shift = (q[1]).asin().to_degrees() * 3600.0;
        assert!((shift - 20.49).abs() < 0.05, "{shift}");
        assert!((norm(q) - 1.0).abs() < 1e-15);
        // Along the motion the direction does not change.
        let along = aberration([0.0, 1.0, 0.0], v);
        assert!((along[1] - 1.0).abs() < 1e-12);
        // No velocity, no change.
        assert_eq!(aberration(p, [0.0; 3]), p);
    }
}
