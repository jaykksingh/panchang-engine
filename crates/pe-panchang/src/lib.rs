//! The day panchang: sunrise and sunset, the tithi, nakshatra, yoga and
//! karana at sunrise with their end times, and the amanta lunar month.
//!
//! Definitions (all astronomical, no tables of times):
//! - tithi: the Moon-Sun elongation in 12 degree steps (30 per month);
//! - nakshatra: the Moon's sidereal longitude in steps of 13 deg 20 min;
//! - yoga: Sun plus Moon sidereal longitudes in steps of 13 deg 20 min;
//! - karana: half a tithi (6 degree steps, 60 per month);
//! - sidereal means the Lahiri ayanamsa of `pe_astro::ayanamsa`.
//!
//! Longitudes are apparent geocentric longitudes of date.

pub mod names;

use names::*;
use pe_astro::apparent::{apparent_place, Apparent};
use pe_astro::ayanamsa::lahiri;
use pe_astro::math::{wrap180, wrap360};
use pe_astro::roots::{all_crossings, first_rising};
use pe_astro::{Epoch, Observer};
use pe_ephem::{body, Error, Spk};
use pe_time::{from_julian_day, julian_day, Calendar, DateTime};

/// Altitude of the Sun's centre at sunrise and sunset, degrees: 34
/// arcminutes of refraction plus 16 arcminutes of semi-diameter, the
/// conventional standard altitude.
pub const STANDARD_SUN_ALTITUDE_DEG: f64 = -50.0 / 60.0;

/// Time tolerance for event roots, days (0.1 millisecond).
const TOLERANCE_DAYS: f64 = 1.0e-4 / 86_400.0;

/// Sun and Moon at one instant.
#[derive(Debug, Clone, Copy)]
pub struct SunMoon {
    pub epoch: Epoch,
    pub sun: Apparent,
    pub moon: Apparent,
}

impl SunMoon {
    pub fn at(spk: &Spk, jd_utc: f64) -> Result<Self, Error> {
        let epoch = Epoch::from_utc(jd_utc);
        Ok(SunMoon {
            epoch,
            sun: apparent_place(spk, body::SUN, &epoch)?,
            moon: apparent_place(spk, body::MOON, &epoch)?,
        })
    }

    /// Moon minus Sun apparent longitude, degrees in [0, 360).
    pub fn elongation(&self) -> f64 {
        wrap360(self.moon.lon_deg - self.sun.lon_deg)
    }

    fn ayanamsa_with_nutation(&self) -> f64 {
        lahiri(self.epoch.jd_tt) + self.epoch.dpsi.to_degrees()
    }

    pub fn sun_sidereal(&self) -> f64 {
        wrap360(self.sun.lon_deg - self.ayanamsa_with_nutation())
    }

    pub fn moon_sidereal(&self) -> f64 {
        wrap360(self.moon.lon_deg - self.ayanamsa_with_nutation())
    }
}

/// The four time-varying elements of a panchang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Tithi,
    Nakshatra,
    Yoga,
    Karana,
}

impl Element {
    pub const ALL: [Element; 4] = [
        Element::Tithi,
        Element::Nakshatra,
        Element::Yoga,
        Element::Karana,
    ];

    /// Width of one element in degrees.
    fn width(self) -> f64 {
        match self {
            Element::Tithi => 12.0,
            Element::Karana => 6.0,
            Element::Nakshatra | Element::Yoga => 360.0 / 27.0,
        }
    }

    /// How many elements fit in a full circle.
    pub fn count(self) -> usize {
        match self {
            Element::Tithi => 30,
            Element::Karana => 60,
            Element::Nakshatra | Element::Yoga => 27,
        }
    }

    /// The controlling angle in degrees [0, 360).
    pub fn angle(self, s: &SunMoon) -> f64 {
        match self {
            Element::Tithi | Element::Karana => s.elongation(),
            Element::Nakshatra => s.moon_sidereal(),
            Element::Yoga => wrap360(s.sun_sidereal() + s.moon_sidereal()),
        }
    }

    /// Zero-based index of the element holding the angle.
    pub fn index_at(self, s: &SunMoon) -> usize {
        (self.angle(s) / self.width()).floor() as usize % self.count()
    }

    pub fn name(self, index: usize) -> String {
        let index = index % self.count();
        match self {
            Element::Tithi => tithi_name(index),
            Element::Nakshatra => NAKSHATRAS[index].to_string(),
            Element::Yoga => YOGAS[index].to_string(),
            Element::Karana => karana_name(index).to_string(),
        }
    }

    /// Next instant after `jd_utc` at which the element changes, as a UTC
    /// Julian day. Brackets the boundary in steps of 0.1 day (every angle
    /// advances by at least 10 degrees a day, so the boundary cannot be
    /// stepped over), then refines with Brent's method.
    pub fn next_change(self, spk: &Spk, jd_utc: f64) -> Result<Option<f64>, Error> {
        let start = SunMoon::at(spk, jd_utc)?;
        let boundary = ((self.angle(&start) / self.width()).floor() + 1.0) * self.width();
        let mut failure = None;
        let mut f = |t: f64| match SunMoon::at(spk, t) {
            Ok(s) => wrap180(self.angle(&s) - boundary),
            Err(e) => {
                failure = Some(e);
                0.0
            }
        };
        let root = first_rising(&mut f, jd_utc, jd_utc + 3.0, 0.1, 90.0, TOLERANCE_DAYS);
        match failure {
            Some(e) => Err(e),
            None => Ok(root),
        }
    }
}

/// The Sun's altitude of centre in degrees, geometric, at a UTC Julian day.
fn sun_altitude(spk: &Spk, obs: &Observer, jd_utc: f64) -> Result<f64, Error> {
    let epoch = Epoch::from_utc(jd_utc);
    let sun = apparent_place(spk, body::SUN, &epoch)?;
    Ok(obs.altitude(&epoch, sun.position).to_degrees())
}

/// Sunrise and sunset times (UTC Julian days) between two UTC Julian
/// days, in order. Scans every 10 minutes for a change of sign of
/// altitude minus `altitude_deg`, then refines.
pub fn rise_and_set(
    spk: &Spk,
    obs: &Observer,
    from_utc: f64,
    to_utc: f64,
    altitude_deg: f64,
) -> Result<Vec<(f64, bool)>, Error> {
    let mut failure = None;
    let mut f = |t: f64| match sun_altitude(spk, obs, t) {
        Ok(a) => a - altitude_deg,
        Err(e) => {
            failure = Some(e);
            0.0
        }
    };
    let mut events = all_crossings(&mut f, from_utc, to_utc, 10.0 / 1440.0, TOLERANCE_DAYS);
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    match failure {
        Some(e) => Err(e),
        None => Ok(events),
    }
}

/// New moon (elongation 0) nearest to a UTC Julian day, searched within
/// two days of `guess`.
fn new_moon_near(spk: &Spk, guess: f64) -> Result<Option<f64>, Error> {
    let mut failure = None;
    let mut f = |t: f64| match SunMoon::at(spk, t) {
        Ok(s) => wrap180(s.elongation()),
        Err(e) => {
            failure = Some(e);
            0.0
        }
    };
    let root = first_rising(&mut f, guess - 2.0, guess + 2.0, 0.25, 90.0, TOLERANCE_DAYS);
    match failure {
        Some(e) => Err(e),
        None => Ok(root),
    }
}

/// The new moons that bound the lunar month holding `jd_utc`.
pub fn surrounding_new_moons(spk: &Spk, jd_utc: f64) -> Result<Option<(f64, f64)>, Error> {
    const MEAN_RATE: f64 = 12.19; // mean elongation rate, degrees a day
    let e = SunMoon::at(spk, jd_utc)?.elongation();
    let prev = new_moon_near(spk, jd_utc - e / MEAN_RATE)?;
    let next = new_moon_near(spk, jd_utc + (360.0 - e) / MEAN_RATE)?;
    Ok(prev.zip(next))
}

/// The amanta lunar month holding an instant.
#[derive(Debug, Clone, PartialEq)]
pub struct LunarMonth {
    pub name: &'static str,
    /// True when no sankranti falls inside the month (first-cut rule,
    /// not yet checked against an independent list).
    pub adhika: bool,
    pub start_utc: f64,
    pub end_utc: f64,
}

/// Amanta month at `jd_utc`: named by the sidereal sign the Sun occupies
/// at the new moon that begins it (Sun in Meena at the new moon gives
/// Chaitra, in Mesha gives Vaisakha, and so on). A month that begins and
/// ends with the Sun in the same sign has no sankranti and is flagged
/// adhika.
pub fn lunar_month(spk: &Spk, jd_utc: f64) -> Result<Option<LunarMonth>, Error> {
    let Some((start, end)) = surrounding_new_moons(spk, jd_utc)? else {
        return Ok(None);
    };
    let sign_start = (SunMoon::at(spk, start)?.sun_sidereal() / 30.0).floor() as usize % 12;
    let sign_end = (SunMoon::at(spk, end)?.sun_sidereal() / 30.0).floor() as usize % 12;
    Ok(Some(LunarMonth {
        name: LUNAR_MONTHS[(sign_start + 1) % 12],
        adhika: sign_start == sign_end,
        start_utc: start,
        end_utc: end,
    }))
}

/// One stretch of an element: its name and when it ends (`None` if the
/// end was not found within three days).
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub index: usize,
    pub name: String,
    pub end_utc: Option<f64>,
}

/// A day's panchang for one place.
#[derive(Debug, Clone)]
pub struct DayPanchang {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// Weekday, 0 = Sunday.
    pub weekday: usize,
    pub sunrise_utc: Option<f64>,
    pub sunset_utc: Option<f64>,
    pub next_sunrise_utc: Option<f64>,
    /// The instant the elements are read at (sunrise, or 06:00 local time
    /// when the Sun does not rise).
    pub reference_utc: f64,
    /// For each element, the segments from the reference instant until the
    /// next sunrise (the first is the element at sunrise).
    pub tithi: Vec<Segment>,
    pub nakshatra: Vec<Segment>,
    pub yoga: Vec<Segment>,
    pub karana: Vec<Segment>,
    pub month_info: Option<LunarMonth>,
    /// Shukla or Krishna paksha at the reference instant.
    pub shukla: bool,
}

fn segments(
    spk: &Spk,
    element: Element,
    from_utc: f64,
    until_utc: f64,
) -> Result<Vec<Segment>, Error> {
    let mut out = Vec::new();
    let mut t = from_utc;
    let mut index = element.index_at(&SunMoon::at(spk, t)?);
    loop {
        let end = element.next_change(spk, t)?;
        out.push(Segment {
            index,
            name: element.name(index),
            end_utc: end,
        });
        match end {
            Some(e) if e < until_utc && out.len() < 6 => {
                // Step just past the boundary so the next element is read.
                t = e + 1.0e-5;
                index = (index + 1) % element.count();
            }
            _ => return Ok(out),
        }
    }
}

/// Weekday (0 = Sunday) of a civil date.
pub fn weekday(year: i32, month: u32, day: u32) -> usize {
    let jd = julian_day(&DateTime::date(year, month, day), Calendar::Gregorian);
    ((jd + 1.5).floor() as i64).rem_euclid(7) as usize
}

/// Compute the panchang of a civil date at a place. `tz_hours` is the
/// offset from UTC of the civil clock, hours east.
pub fn day_panchang(
    spk: &Spk,
    obs: &Observer,
    year: i32,
    month: u32,
    day: u32,
    tz_hours: f64,
) -> Result<DayPanchang, Error> {
    // Local midnight as a UTC Julian day.
    let midnight_utc =
        julian_day(&DateTime::date(year, month, day), Calendar::Gregorian) - tz_hours / 24.0;
    let events = rise_and_set(
        spk,
        obs,
        midnight_utc,
        midnight_utc + 2.0,
        STANDARD_SUN_ALTITUDE_DEG,
    )?;
    let rises: Vec<f64> = events.iter().filter(|e| e.1).map(|e| e.0).collect();
    let sets: Vec<f64> = events.iter().filter(|e| !e.1).map(|e| e.0).collect();
    let sunrise = rises.first().copied().filter(|&t| t < midnight_utc + 1.0);
    // The sunset that follows this sunrise, even when it falls after local
    // midnight (high latitudes in summer).
    let sunset = sets
        .iter()
        .copied()
        .find(|&t| t >= sunrise.unwrap_or(midnight_utc));
    let next_sunrise = rises
        .iter()
        .copied()
        .find(|&t| t >= midnight_utc + 1.0 && t < midnight_utc + 2.0);

    let reference = sunrise.unwrap_or(midnight_utc + 0.25);
    let until = next_sunrise.unwrap_or(reference + 1.0);
    let at_ref = SunMoon::at(spk, reference)?;
    Ok(DayPanchang {
        year,
        month,
        day,
        weekday: weekday(year, month, day),
        sunrise_utc: sunrise,
        sunset_utc: sunset,
        next_sunrise_utc: next_sunrise,
        reference_utc: reference,
        tithi: segments(spk, Element::Tithi, reference, until)?,
        nakshatra: segments(spk, Element::Nakshatra, reference, until)?,
        yoga: segments(spk, Element::Yoga, reference, until)?,
        karana: segments(spk, Element::Karana, reference, until)?,
        month_info: lunar_month(spk, reference)?,
        shukla: at_ref.elongation() < 180.0,
    })
}

/// Format a UTC Julian day as local `HH:MM:SS` (or with milliseconds when
/// `precise`), with `+1d` or `-1d` when the local date differs from `date`.
pub fn format_local(jd_utc: f64, tz_hours: f64, date: (i32, u32, u32), precise: bool) -> String {
    let local = jd_utc + tz_hours / 24.0;
    // Round to the printed resolution first so 59.9996 s cannot print as 60.
    let step = if precise { 0.001 } else { 1.0 } / 86_400.0;
    let rounded = (local / step).round() * step;
    let dt = from_julian_day(rounded, Calendar::Gregorian);
    let midnight = julian_day(&DateTime::date(date.0, date.1, date.2), Calendar::Gregorian);
    let offset = (rounded - midnight).floor() as i64;
    let clock = if precise {
        format!("{:02}:{:02}:{:06.3}", dt.hour, dt.minute, dt.second)
    } else {
        format!("{:02}:{:02}:{:02.0}", dt.hour, dt.minute, dt.second)
    };
    match offset {
        0 => clock,
        n => format!("{clock} {n:+}d"),
    }
}

/// Parse `+05:30`, `-08:00`, `+5.5`, `+0530` or `Z` into hours east.
pub fn parse_tz(text: &str) -> Option<f64> {
    if text == "Z" || text == "z" {
        return Some(0.0);
    }
    let sign = match text.chars().next()? {
        '+' => 1.0,
        '-' => -1.0,
        _ => return None,
    };
    let body = &text[1..];
    let hours = if let Some((h, m)) = body.split_once(':') {
        h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0
    } else if body.len() == 4 && body.bytes().all(|b| b.is_ascii_digit()) {
        body[..2].parse::<f64>().ok()? + body[2..].parse::<f64>().ok()? / 60.0
    } else {
        body.parse::<f64>().ok()?
    };
    let tz = sign * hours;
    (-14.0..=14.0).contains(&tz).then_some(tz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_zone_parsing() {
        assert_eq!(parse_tz("+05:30"), Some(5.5));
        assert_eq!(parse_tz("-08:00"), Some(-8.0));
        assert_eq!(parse_tz("+0545"), Some(5.75));
        assert_eq!(parse_tz("+5.5"), Some(5.5));
        assert_eq!(parse_tz("Z"), Some(0.0));
        assert_eq!(parse_tz("+25:00"), None);
        assert_eq!(parse_tz("05:30"), None);
    }

    #[test]
    fn weekdays() {
        assert_eq!(weekday(2000, 1, 1), 6); // Saturday
        assert_eq!(weekday(2026, 12, 15), 2); // Tuesday
        assert_eq!(weekday(1947, 8, 15), 5); // Friday
    }

    #[test]
    fn element_geometry() {
        assert_eq!(
            Element::Tithi.count() as f64 * Element::Tithi.width(),
            360.0
        );
        assert_eq!(
            Element::Karana.count() as f64 * Element::Karana.width(),
            360.0
        );
        assert!(
            (Element::Nakshatra.count() as f64 * Element::Nakshatra.width() - 360.0).abs() < 1e-12
        );
        assert_eq!(Element::Tithi.name(0), "Shukla Pratipada");
        assert_eq!(Element::Tithi.name(14), "Purnima");
        assert_eq!(Element::Tithi.name(29), "Amavasya");
        assert_eq!(Element::Karana.name(0), "Kimstughna");
        assert_eq!(Element::Karana.name(1), "Bava");
        assert_eq!(Element::Karana.name(8), "Bava");
        assert_eq!(Element::Karana.name(57), "Shakuni");
        assert_eq!(Element::Karana.name(59), "Naga");
    }

    #[test]
    fn local_time_formatting() {
        let jd = julian_day(
            &DateTime::new(2026, 12, 15, 1, 36, 41.4),
            Calendar::Gregorian,
        );
        assert_eq!(format_local(jd, 5.5, (2026, 12, 15), false), "07:06:41");
        assert_eq!(format_local(jd, 5.5, (2026, 12, 14), false), "07:06:41 +1d");
        assert_eq!(format_local(jd, 5.5, (2026, 12, 15), true), "07:06:41.400");
    }
}
