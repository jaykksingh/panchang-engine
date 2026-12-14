//! Astronomy for Panchang Engine: apparent places of the Sun and Moon,
//! Earth rotation, observers on the ellipsoid, the Lahiri ayanamsa and a
//! bracketing root finder. Pure arithmetic over the `pe-ephem` reader; no
//! external crates.

pub mod apparent;
pub mod ayanamsa;
pub mod frames;
pub mod math;
pub mod nutation;
pub mod observer;
pub mod roots;

pub use apparent::{apparent_place, Apparent};
pub use frames::Epoch;
pub use observer::Observer;
