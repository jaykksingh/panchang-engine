//! A place on the WGS84 ellipsoid and the geometry of the local horizon.

use crate::frames::Epoch;
use crate::math::{dot, norm, sub, unit, Vec3};

/// WGS84 equatorial radius (km) and flattening.
const A_KM: f64 = 6378.137;
const FLATTENING: f64 = 1.0 / 298.257_223_563;

/// A geodetic position: latitude and east longitude in degrees, height
/// above the ellipsoid in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Observer {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub height_m: f64,
}

impl Observer {
    pub fn new(lat_deg: f64, lon_deg: f64, height_m: f64) -> Self {
        Observer {
            lat_deg,
            lon_deg,
            height_m,
        }
    }

    /// Position in the Earth-fixed frame, kilometres (Explanatory
    /// Supplement, geodetic to geocentric; polar motion ignored).
    pub fn itrs(&self) -> Vec3 {
        let (sl, cl) = self.lat_deg.to_radians().sin_cos();
        let (so, co) = self.lon_deg.to_radians().sin_cos();
        let e2 = FLATTENING * (2.0 - FLATTENING);
        let n = A_KM / (1.0 - e2 * sl * sl).sqrt();
        let h = self.height_m / 1000.0;
        [
            (n + h) * cl * co,
            (n + h) * cl * so,
            (n * (1.0 - e2) + h) * sl,
        ]
    }

    /// Position in the true equator and equinox of date frame (km).
    pub fn position_of_date(&self, epoch: &Epoch) -> Vec3 {
        rotate_z(self.itrs(), epoch.gast)
    }

    /// Unit vector of the local vertical (geodetic zenith) in the true
    /// equator and equinox of date frame.
    pub fn zenith_of_date(&self, epoch: &Epoch) -> Vec3 {
        let (sl, cl) = self.lat_deg.to_radians().sin_cos();
        let (so, co) = self.lon_deg.to_radians().sin_cos();
        rotate_z([cl * co, cl * so, sl], epoch.gast)
    }

    /// Geometric altitude (radians) of a body whose geocentric position in
    /// the true equator and equinox of date frame is `geocentric` (km):
    /// the topocentric direction is the difference with the observer.
    pub fn altitude(&self, epoch: &Epoch, geocentric: Vec3) -> f64 {
        let topo = sub(geocentric, self.position_of_date(epoch));
        let zenith = self.zenith_of_date(epoch);
        (dot(unit(topo), zenith)).clamp(-1.0, 1.0).asin()
    }

    /// Distance from the Earth's centre, km.
    pub fn radius(&self) -> f64 {
        norm(self.itrs())
    }
}

/// Rotate a vector by +`angle` about the z axis.
fn rotate_z(v: Vec3, angle: f64) -> Vec3 {
    let (s, c) = angle.sin_cos();
    [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equator_pole_and_mid_latitude() {
        let p = Observer::new(0.0, 0.0, 0.0).itrs();
        assert!((p[0] - 6378.137).abs() < 1e-9 && p[1].abs() < 1e-9 && p[2].abs() < 1e-9);
        let pole = Observer::new(90.0, 0.0, 0.0).itrs();
        // Polar radius b = a (1 - f) = 6356.752314 km.
        assert!((pole[2] - 6_356.752_314).abs() < 1e-5);
        // At 45 degrees the geocentric radius is about 6367.4 km.
        let r = Observer::new(45.0, 10.0, 0.0).radius();
        assert!((r - 6367.4).abs() < 0.1, "{r}");
        // Height adds along the normal.
        let up = Observer::new(0.0, 0.0, 1000.0).itrs();
        assert!((up[0] - 6379.137).abs() < 1e-9);
    }

    #[test]
    fn a_body_on_the_zenith_has_altitude_ninety() {
        let ep = Epoch::from_utc(2_461_388.5);
        let obs = Observer::new(28.6139, 77.2090, 0.0);
        let far = crate::math::scale(obs.zenith_of_date(&ep), 1.0e9);
        let alt = obs.altitude(&ep, far).to_degrees();
        assert!((alt - 90.0).abs() < 1e-3, "{alt}");
        let below = crate::math::scale(obs.zenith_of_date(&ep), -1.0e9);
        assert!(obs.altitude(&ep, below) < -1.5);
    }
}
