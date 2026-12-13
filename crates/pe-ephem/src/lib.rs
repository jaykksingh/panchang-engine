//! Reader for JPL planetary ephemerides in NASA's SPK format (for example
//! DE440), written from the NAIF "DAF Required Reading" and "SPK Required
//! Reading" documents.
//!
//! An SPK file is a DAF container: a file record, a chain of summary records
//! (each followed by a name record), and segments of double-precision words.
//! Each segment gives one body's position relative to a centre over a time
//! span. DE440 uses segment type 2: fixed-length records of Chebyshev
//! coefficients for x, y and z.
//!
//! Times are TDB seconds past J2000 (JD 2451545.0 TDB). Positions are in
//! kilometres and velocities in kilometres per second, in the ICRF.
//! Every read is bounds-checked; a damaged file gives an error, never a panic.

use std::fmt;

/// Seconds per day.
pub const SECONDS_PER_DAY: f64 = 86_400.0;
/// Julian day of the J2000 epoch.
pub const J2000: f64 = 2_451_545.0;

/// Converts a TDB Julian day to TDB seconds past J2000.
pub fn jd_to_et(jd: f64) -> f64 {
    (jd - J2000) * SECONDS_PER_DAY
}

/// Converts TDB seconds past J2000 to a TDB Julian day.
pub fn et_to_jd(et: f64) -> f64 {
    J2000 + et / SECONDS_PER_DAY
}

/// NAIF body codes used by the DE ephemerides.
pub mod body {
    pub const SOLAR_SYSTEM_BARYCENTRE: i32 = 0;
    pub const MERCURY_BARYCENTRE: i32 = 1;
    pub const VENUS_BARYCENTRE: i32 = 2;
    pub const EARTH_MOON_BARYCENTRE: i32 = 3;
    pub const MARS_BARYCENTRE: i32 = 4;
    pub const JUPITER_BARYCENTRE: i32 = 5;
    pub const SATURN_BARYCENTRE: i32 = 6;
    pub const SUN: i32 = 10;
    pub const MOON: i32 = 301;
    pub const EARTH: i32 = 399;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    UnexpectedEnd,
    NotDaf,
    NotSpk { nd: i32, ni: i32 },
    UnsupportedByteOrder(String),
    UnsupportedSegmentType(i32),
    BadSegment(String),
    NoCoverage { target: i32, et: f64 },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEnd => write!(f, "file ends too early"),
            Error::NotDaf => write!(f, "not a DAF file"),
            Error::NotSpk { nd, ni } => {
                write!(f, "not an SPK file (ND={nd}, NI={ni}; expected 2 and 6)")
            }
            Error::UnsupportedByteOrder(s) => write!(f, "unsupported number format `{s}`"),
            Error::UnsupportedSegmentType(t) => write!(f, "SPK segment type {t} is not supported"),
            Error::BadSegment(s) => write!(f, "damaged segment: {s}"),
            Error::NoCoverage { target, et } => write!(
                f,
                "no segment covers body {target} at JD {:.5} TDB",
                et_to_jd(*et)
            ),
        }
    }
}

impl std::error::Error for Error {}

/// One segment of an SPK file.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub name: String,
    pub target: i32,
    pub centre: i32,
    /// Reference frame code; 1 is J2000 (the ICRF for DE ephemerides).
    pub frame: i32,
    pub data_type: i32,
    /// First and last covered instants, TDB seconds past J2000.
    pub start_et: f64,
    pub end_et: f64,
    /// First and last data words, 1-based, as stored in the file.
    pub start_word: usize,
    pub end_word: usize,
}

/// Position (km) and velocity (km/s).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct State {
    pub position: [f64; 3],
    pub velocity: [f64; 3],
}

impl State {
    fn add(self, o: State) -> State {
        let mut s = self;
        for i in 0..3 {
            s.position[i] += o.position[i];
            s.velocity[i] += o.velocity[i];
        }
        s
    }

    fn sub(self, o: State) -> State {
        let mut s = self;
        for i in 0..3 {
            s.position[i] -= o.position[i];
            s.velocity[i] -= o.velocity[i];
        }
        s
    }
}

/// A parsed SPK file, borrowing its bytes.
#[derive(Debug, Clone)]
pub struct Spk<'a> {
    data: &'a [u8],
    little_endian: bool,
    pub internal_name: String,
    segments: Vec<Segment>,
}

const RECORD: usize = 1024;

impl<'a> Spk<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, Error> {
        let id = data.get(0..8).ok_or(Error::UnexpectedEnd)?;
        if !id.starts_with(b"DAF/") && !id.starts_with(b"NAIF/DAF") {
            return Err(Error::NotDaf);
        }
        let format = String::from_utf8_lossy(data.get(88..96).ok_or(Error::UnexpectedEnd)?)
            .trim()
            .to_string();
        let little_endian = match format.as_str() {
            "LTL-IEEE" => true,
            "BIG-IEEE" => false,
            other => return Err(Error::UnsupportedByteOrder(other.to_string())),
        };
        let mut spk = Spk {
            data,
            little_endian,
            internal_name: String::new(),
            segments: Vec::new(),
        };
        let nd = spk.i32_at(8)?;
        let ni = spk.i32_at(12)?;
        if nd != 2 || ni != 6 {
            return Err(Error::NotSpk { nd, ni });
        }
        spk.internal_name = String::from_utf8_lossy(data.get(16..76).ok_or(Error::UnexpectedEnd)?)
            .trim()
            .to_string();

        // Walk the chain of summary records. Each summary is 5 doubles:
        // two times, then six 32-bit integers packed into three doubles.
        let mut record = spk.i32_at(76)? as usize;
        let mut seen = 0;
        while record != 0 {
            seen += 1;
            if seen > 100_000 {
                return Err(Error::BadSegment("summary records form a loop".into()));
            }
            let base = (record - 1) * RECORD;
            let next = spk.f64_at(base)? as usize;
            let count = spk.f64_at(base + 16)? as usize;
            let names = base + RECORD;
            for i in 0..count {
                let s = base + 24 + i * 40;
                let name_bytes = data.get(names + i * 40..names + i * 40 + 40);
                let name = name_bytes
                    .map(|b| String::from_utf8_lossy(b).trim().to_string())
                    .unwrap_or_default();
                spk.segments.push(Segment {
                    name,
                    start_et: spk.f64_at(s)?,
                    end_et: spk.f64_at(s + 8)?,
                    target: spk.i32_at(s + 16)?,
                    centre: spk.i32_at(s + 20)?,
                    frame: spk.i32_at(s + 24)?,
                    data_type: spk.i32_at(s + 28)?,
                    start_word: spk.i32_at(s + 32)? as usize,
                    end_word: spk.i32_at(s + 36)? as usize,
                });
            }
            record = next;
        }
        Ok(spk)
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N], Error> {
        let end = at.checked_add(N).ok_or(Error::UnexpectedEnd)?;
        let b = self.data.get(at..end).ok_or(Error::UnexpectedEnd)?;
        let mut out = [0u8; N];
        out.copy_from_slice(b);
        Ok(out)
    }

    fn i32_at(&self, at: usize) -> Result<i32, Error> {
        let b = self.bytes::<4>(at)?;
        Ok(if self.little_endian {
            i32::from_le_bytes(b)
        } else {
            i32::from_be_bytes(b)
        })
    }

    fn f64_at(&self, at: usize) -> Result<f64, Error> {
        let b = self.bytes::<8>(at)?;
        Ok(if self.little_endian {
            f64::from_le_bytes(b)
        } else {
            f64::from_be_bytes(b)
        })
    }

    /// Double at 1-based word address `word`.
    fn word(&self, word: usize) -> Result<f64, Error> {
        if word == 0 {
            return Err(Error::BadSegment("word address 0".into()));
        }
        self.f64_at((word - 1) * 8)
    }

    /// The segment for `target` that covers `et`. Later segments take
    /// precedence over earlier ones, as SPICE specifies.
    pub fn segment_for(&self, target: i32, et: f64) -> Option<&Segment> {
        self.segments
            .iter()
            .rev()
            .find(|s| s.target == target && s.start_et <= et && et <= s.end_et)
    }

    /// State of a segment's target relative to its centre at `et`.
    pub fn segment_state(&self, seg: &Segment, et: f64) -> Result<State, Error> {
        self.segment_state_at(seg, Tdb::from_et(et))
    }

    /// State of a segment's target relative to its centre at a two-part
    /// TDB instant. The record and the Chebyshev argument are found the way
    /// jplephem finds them, so equal inputs give equal answers.
    pub fn segment_state_at(&self, seg: &Segment, t: Tdb) -> Result<State, Error> {
        if seg.data_type != 2 {
            return Err(Error::UnsupportedSegmentType(seg.data_type));
        }
        if seg.end_word < seg.start_word + 3 {
            return Err(Error::BadSegment(format!("{} is too short", seg.name)));
        }
        let init = self.word(seg.end_word - 3)?;
        let interval = self.word(seg.end_word - 2)?;
        let record_size = self.word(seg.end_word - 1)? as usize;
        let records = self.word(seg.end_word)? as usize;
        if records == 0 || record_size < 5 || (record_size - 2) % 3 != 0 || interval <= 0.0 {
            return Err(Error::BadSegment(format!(
                "{} has a bad directory",
                seg.name
            )));
        }

        // Seconds from the segment start, kept in two parts so that a time
        // centuries from J2000 keeps sub-microsecond resolution.
        let (i1, o1) = divmod((t.jd1 - J2000) * SECONDS_PER_DAY - init, interval);
        let (i2, o2) = divmod(t.jd2 * SECONDS_PER_DAY, interval);
        let (i3, mut offset) = divmod(o1 + o2, interval);
        let mut index = i1 + i2 + i3;
        if index == records as f64 {
            // The final instant belongs to the last record.
            index -= 1.0;
            offset += interval;
        }
        if index < 0.0 || index >= records as f64 {
            return Err(Error::NoCoverage {
                target: seg.target,
                et: t.et(),
            });
        }
        let rec = seg.start_word + index as usize * record_size;
        let n = (record_size - 2) / 3;
        let s = 2.0 * offset / interval - 1.0;
        let rate = 2.0 / interval;

        let mut state = State::default();
        for axis in 0..3 {
            let first = rec + 2 + axis * n;
            let mut coeffs = Vec::with_capacity(n);
            for k in 0..n {
                coeffs.push(self.word(first + k)?);
            }
            let (p, dp) = chebyshev(&coeffs, s);
            state.position[axis] = p;
            state.velocity[axis] = dp * rate;
        }
        Ok(state)
    }

    /// State of `body` relative to the solar-system barycentre, following
    /// the chain of centres (for example Moon, Earth-Moon barycentre, SSB).
    pub fn state_from_ssb(&self, body: i32, et: f64) -> Result<State, Error> {
        self.state_from_ssb_at(body, Tdb::from_et(et))
    }

    /// As [`Spk::state_from_ssb`], at a two-part TDB instant.
    pub fn state_from_ssb_at(&self, body: i32, t: Tdb) -> Result<State, Error> {
        let et = t.et();
        let mut total = State::default();
        let mut current = body;
        for _ in 0..32 {
            if current == body::SOLAR_SYSTEM_BARYCENTRE {
                return Ok(total);
            }
            let seg = self.segment_for(current, et).ok_or(Error::NoCoverage {
                target: current,
                et,
            })?;
            total = total.add(self.segment_state_at(seg, t)?);
            current = seg.centre;
        }
        Err(Error::BadSegment("chain of centres is too long".into()))
    }

    /// State of `target` relative to `observer`, both reached through the
    /// solar-system barycentre. Geometric: no light time or aberration.
    pub fn state(&self, target: i32, observer: i32, et: f64) -> Result<State, Error> {
        self.state_at(target, observer, Tdb::from_et(et))
    }

    /// As [`Spk::state`], at a two-part TDB instant.
    pub fn state_at(&self, target: i32, observer: i32, t: Tdb) -> Result<State, Error> {
        Ok(self
            .state_from_ssb_at(target, t)?
            .sub(self.state_from_ssb_at(observer, t)?))
    }
}

/// A TDB instant as a two-part Julian day, `jd1 + jd2`, as in SOFA and
/// jplephem. One f64 Julian day resolves only about 40 microseconds, and
/// one f64 of seconds past J2000 about half a microsecond in 2150: enough
/// to move the Sun's computed position by tens of millimetres. Splitting
/// the day keeps the time exact to well under a nanosecond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tdb {
    pub jd1: f64,
    pub jd2: f64,
}

impl Tdb {
    pub fn from_jd(jd1: f64, jd2: f64) -> Self {
        Tdb { jd1, jd2 }
    }

    /// From TDB seconds past J2000, split at whole days.
    pub fn from_et(et: f64) -> Self {
        let days = (et / SECONDS_PER_DAY).floor();
        Tdb {
            jd1: J2000 + days,
            jd2: (et - days * SECONDS_PER_DAY) / SECONDS_PER_DAY,
        }
    }

    /// TDB seconds past J2000, rounded to one f64.
    pub fn et(&self) -> f64 {
        (self.jd1 - J2000) * SECONDS_PER_DAY + self.jd2 * SECONDS_PER_DAY
    }
}

/// Floored division and remainder with the rounding Python's `divmod`
/// uses for floats, so that record lookup matches jplephem exactly.
fn divmod(a: f64, b: f64) -> (f64, f64) {
    let mut m = a % b;
    let mut d = (a - m) / b;
    if m != 0.0 && ((b < 0.0) != (m < 0.0)) {
        m += b;
        d -= 1.0;
    }
    let mut q = d.floor();
    if d - q > 0.5 {
        q += 1.0;
    }
    if m == 0.0 {
        m = 0.0f64.copysign(b);
    }
    (q, m)
}

/// Value and derivative (with respect to `s`) of a Chebyshev series at
/// `s` in [-1, 1].
pub fn chebyshev(coeffs: &[f64], s: f64) -> (f64, f64) {
    let (mut t_prev, mut t) = (1.0, s);
    let (mut d_prev, mut d) = (0.0, 1.0);
    let mut value = coeffs.first().copied().unwrap_or(0.0);
    let mut deriv = 0.0;
    for (k, &c) in coeffs.iter().enumerate().skip(1) {
        if k > 1 {
            let t_next = 2.0 * s * t - t_prev;
            let d_next = 2.0 * t + 2.0 * s * d - d_prev;
            t_prev = t;
            t = t_next;
            d_prev = d;
            d = d_next;
        }
        value += c * t;
        deriv += c * d;
    }
    (value, deriv)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chebyshev coefficients for x, y and z in one record.
    type Record = [Vec<f64>; 3];
    /// (target, centre, init, interval, records) of one test segment.
    type TestSegment = (i32, i32, f64, f64, Vec<Record>);

    /// Builds a little-endian SPK file in memory. All coefficient lists in a
    /// segment have the same length.
    fn build_spk(segments: &[TestSegment]) -> Vec<u8> {
        let mut file = vec![0u8; 3 * RECORD];
        file[0..8].copy_from_slice(b"DAF/SPK ");
        file[8..12].copy_from_slice(&2i32.to_le_bytes());
        file[12..16].copy_from_slice(&6i32.to_le_bytes());
        file[16..76].copy_from_slice(&[b' '; 60]);
        file[16..25].copy_from_slice(b"TEST FILE");
        file[76..80].copy_from_slice(&2i32.to_le_bytes()); // first summary record
        file[80..84].copy_from_slice(&2i32.to_le_bytes()); // last summary record
        file[88..96].copy_from_slice(b"LTL-IEEE");

        let put_f64 = |file: &mut Vec<u8>, at: usize, v: f64| {
            file[at..at + 8].copy_from_slice(&v.to_le_bytes());
        };
        let summary = RECORD;
        put_f64(&mut file, summary, 0.0); // next
        put_f64(&mut file, summary + 8, 0.0); // previous
        put_f64(&mut file, summary + 16, segments.len() as f64);

        for (i, (target, centre, init, interval, records)) in segments.iter().enumerate() {
            let n = records[0][0].len();
            let record_size = 2 + 3 * n;
            let start_word = file.len() / 8 + 1;
            for (r, coeffs) in records.iter().enumerate() {
                let mid = init + interval * (r as f64 + 0.5);
                file.extend_from_slice(&mid.to_le_bytes());
                file.extend_from_slice(&(interval / 2.0).to_le_bytes());
                for axis in coeffs {
                    for c in axis {
                        file.extend_from_slice(&c.to_le_bytes());
                    }
                }
            }
            for v in [*init, *interval, record_size as f64, records.len() as f64] {
                file.extend_from_slice(&v.to_le_bytes());
            }
            let end_word = file.len() / 8;
            let end_et = init + interval * records.len() as f64;

            let s = summary + 24 + i * 40;
            put_f64(&mut file, s, *init);
            put_f64(&mut file, s + 8, end_et);
            let ints = [*target, *centre, 1, 2, start_word as i32, end_word as i32];
            for (k, v) in ints.iter().enumerate() {
                file[s + 16 + 4 * k..s + 20 + 4 * k].copy_from_slice(&v.to_le_bytes());
            }
            let name = 2 * RECORD + i * 40;
            file[name..name + 40].copy_from_slice(&[b' '; 40]);
            let label = format!("SEG {target}");
            file[name..name + label.len()].copy_from_slice(label.as_bytes());
        }
        file
    }

    fn rec(x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> Record {
        [x.to_vec(), y.to_vec(), z.to_vec()]
    }

    fn sample() -> Vec<u8> {
        build_spk(&[
            // Moon relative to the Earth-Moon barycentre: two 100 s records.
            (
                301,
                3,
                0.0,
                100.0,
                vec![
                    rec([10.0, 4.0, 2.0], [1.0, 0.0, 0.0], [0.0, 0.0, 8.0]),
                    rec([20.0, 0.0, 0.0], [2.0, 6.0, 0.0], [0.0, 0.0, 0.0]),
                ],
            ),
            // Earth relative to the Earth-Moon barycentre: constant.
            (
                399,
                3,
                0.0,
                200.0,
                vec![rec([-1.0, 0.0, 0.0], [-0.5, 0.0, 0.0], [0.0, 0.0, 0.0])],
            ),
            // Earth-Moon barycentre relative to the solar-system barycentre.
            (
                3,
                0,
                0.0,
                200.0,
                vec![rec([1000.0, 0.0, 0.0], [0.0, 50.0, 0.0], [0.0, 0.0, 0.0])],
            ),
        ])
    }

    #[test]
    fn chebyshev_values_and_derivatives() {
        // T0 = 1, T1 = s, T2 = 2s^2 - 1, T3 = 4s^3 - 3s
        let (v, d) = chebyshev(&[1.0, 2.0, 3.0, 4.0], 0.5);
        assert_eq!(v, 1.0 + 2.0 * 0.5 + 3.0 * -0.5 - 4.0);
        // T1' = 1, T2' = 4s, T3' = 12s^2 - 3
        assert_eq!(d, 2.0 + 3.0 * 2.0 + 4.0 * 0.0);
        assert_eq!(chebyshev(&[], 0.3), (0.0, 0.0));
        assert_eq!(chebyshev(&[7.0], 0.3), (7.0, 0.0));
    }

    #[test]
    fn reads_the_segment_directory() {
        let data = sample();
        let spk = Spk::parse(&data).unwrap();
        assert_eq!(spk.internal_name, "TEST FILE");
        let segs = spk.segments();
        assert_eq!(segs.len(), 3);
        assert_eq!((segs[0].target, segs[0].centre, segs[0].frame), (301, 3, 1));
        assert_eq!((segs[0].start_et, segs[0].end_et), (0.0, 200.0));
        assert_eq!(segs[0].name, "SEG 301");
    }

    #[test]
    fn evaluates_type_2_records_exactly() {
        let data = sample();
        let spk = Spk::parse(&data).unwrap();
        let moon = spk.segment_for(301, 75.0).unwrap().clone();
        // Record 0: mid 50, radius 50, so s = 0.5 at et = 75.
        let st = spk.segment_state(&moon, 75.0).unwrap();
        assert_eq!(
            st.position,
            [10.0 + 4.0 * 0.5 + 2.0 * -0.5, 1.0, 8.0 * -0.5]
        );
        assert_eq!(
            st.velocity,
            [(4.0 + 2.0 * 2.0) / 50.0, 0.0, 8.0 * 2.0 / 50.0]
        );
        // Record 1 at its last instant: s = 1.
        let end = spk.segment_state(&moon, 200.0).unwrap();
        assert_eq!(end.position, [20.0, 8.0, 0.0]);
    }

    #[test]
    fn chains_bodies_through_their_centres() {
        let data = sample();
        let spk = Spk::parse(&data).unwrap();
        let moon_from_earth = spk.state(301, 399, 75.0).unwrap();
        assert_eq!(moon_from_earth.position, [11.0 + 1.0, 1.0 + 0.5, -4.0]);
        let moon_from_ssb = spk.state_from_ssb(301, 75.0).unwrap();
        // Barycentre segment: mid 100, radius 100, so s = -0.25 and y = 50 s.
        assert_eq!(moon_from_ssb.position, [1011.0, 1.0 - 12.5, -4.0]);
    }

    #[test]
    fn errors_instead_of_panics() {
        let data = sample();
        assert_eq!(Spk::parse(&data[..50]).unwrap_err(), Error::UnexpectedEnd);
        assert_eq!(
            Spk::parse(b"NOT A DAF FILE AT ALL").unwrap_err(),
            Error::NotDaf
        );
        let spk = Spk::parse(&data).unwrap();
        assert!(matches!(
            spk.state(301, 399, 500.0),
            Err(Error::NoCoverage { target: 301, .. })
        ));
        let mut truncated = Spk::parse(&data[..3 * RECORD + 40]).unwrap();
        let seg = truncated.segments[0].clone();
        assert_eq!(
            truncated.segment_state(&seg, 10.0),
            Err(Error::UnexpectedEnd)
        );
        truncated.segments.clear();
        assert!(truncated.segment_for(301, 10.0).is_none());
    }

    #[test]
    fn two_part_times_agree_with_seconds() {
        let data = sample();
        let spk = Spk::parse(&data).unwrap();
        let a = spk.state(301, 399, 75.0).unwrap();
        let b = spk
            .state_at(301, 399, Tdb::from_jd(J2000, 75.0 / SECONDS_PER_DAY))
            .unwrap();
        for i in 0..3 {
            assert!((a.position[i] - b.position[i]).abs() < 1e-9);
        }
        let t = Tdb::from_et(-1.5 * SECONDS_PER_DAY);
        assert_eq!((t.jd1, t.jd2), (J2000 - 2.0, 0.5));
        assert_eq!(divmod(7.0, 2.0), (3.0, 1.0));
        assert_eq!(divmod(-7.0, 2.0), (-4.0, 1.0));
    }

    #[test]
    fn time_conversions() {
        assert_eq!(jd_to_et(J2000), 0.0);
        assert_eq!(et_to_jd(86_400.0), J2000 + 1.0);
    }

    /// Run with `cargo test -- --ignored` after placing DE440 in third_party/.
    #[test]
    #[ignore]
    fn de440_moon_distance_is_plausible() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/de440.bsp");
        let data = std::fs::read(path).expect("third_party/de440.bsp");
        let spk = Spk::parse(&data).unwrap();
        for jd in [2_305_448.0, J2000, 2_597_640.0] {
            let p = spk.state(301, 399, jd_to_et(jd)).unwrap().position;
            let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!((356_000.0..407_000.0).contains(&r), "JD {jd}: {r} km");
        }
    }
}
