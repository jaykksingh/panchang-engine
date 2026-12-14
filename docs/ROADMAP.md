# Roadmap

## What exists now

- SPK/DAF reader (type 2 segments, chains of centres, two-part TDB).
- Calendars, leap seconds, TT, TDB - TT, Delta T (IERS table 1972-2026).
- Apparent places of the Sun and Moon: light time, aberration, IAU 2006
  precession, IAU 2000B nutation, Earth rotation, observers on WGS84.
- Lahiri ayanamsa; Brent root finder.
- Sunrise and sunset; tithi, nakshatra, yoga and karana with end times; the
  amanta month name with a first-cut adhika flag.
- `panchang day`, `month`, `apparent`, `jd`, `spk-info`, `spk-state`.
- Checkers: `tools/check/jplephem_reference.py` and
  `tools/check/skyfield_reference.py`. Measured results are in the README.

## Next phase: accuracy gates for the day panchang

Scope: take what exists to the stated accuracy, and prove it.

- Full IAU 2000A nutation, so apparent places agree with Skyfield to
  0.01 arcsecond without relying on the 2000B truncation.
- Isolate and fix the pre-1972 time-scale difference from Skyfield.
- Run the reader check at 100,000 random times on the full DE440 file.
- A sunrise and sunset checker over 50 cities.
- A brute-force checker for element ends that does not share code or
  formulas with the engine, including the ayanamsa.
- Sankrantis.
- Then, as far as time allows: eclipses against NASA's Five Millennium
  Canon (lunar first, then solar), compared in TD.

Done when:

1. The DE440 reader matches jplephem within 1 mm at 100,000 random times on
   the full DE440 file.
2. Apparent places of the Sun and Moon match Skyfield within 0.01 arcsecond.
3. Sunrise and sunset match Skyfield within 1 s at 50 cities.
4. Tithi, nakshatra, yoga and karana ends, and sankrantis, fall within 1 s
   of the brute-force checker.
5. (Started) Every eclipse 1600-2400 in the canon is found, with greatest
   eclipse within 10 s.

The gates are passed in order: nothing moves on until the gate before it
passes.
