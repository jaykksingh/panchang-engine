# Design

## Pipeline

```
DE440 (SPK)  ->  geometric states (km, km/s, ICRF, TDB)
UTC          ->  TAI -> TT -> TDB, and UT1 from Delta T
             ->  apparent places           (light time, aberration,
                                            precession, nutation)
             ->  Earth rotation, observer  (sidereal time, WGS84 position,
                                            topocentric altitude)
             ->  sidereal longitudes       (Lahiri ayanamsa)
             ->  event finder              (scan for a sign change, then
                                            Brent's method)
             ->  day panchang              (sunrise, sunset, tithi, nakshatra,
                                            yoga, karana, amanta month)
```

Each arrow has a numeric check against an independent reference; see the
README for the measured results.

## Crates

| Crate | Responsibility |
| --- | --- |
| `pe-ephem` | DAF/SPK container, type 2 Chebyshev segments, chains of centres, two-part TDB instants. Errors, never panics, on damaged files. |
| `pe-time` | Calendars and Julian days, leap seconds, TT, TDB - TT, UT1, Delta T. |
| `pe-astro` | Frames (IAU 2006 precession, IAU 2000B nutation, Earth rotation), apparent places, WGS84 observers, Lahiri ayanamsa, root finding. |
| `pe-panchang` | Rise and set, the four elements and their end times, the amanta month, name tables. |
| `pe-cli` | The `panchang` binary. |

## Precision choices

- **Time is two-part.** A TDB instant is `jd1 + jd2`, as in SOFA and
  jplephem. One f64 of seconds past J2000 resolves only about half a
  microsecond in 2150, which moves the Sun by about 15 mm. The record index
  and Chebyshev argument are found with the same floored division jplephem
  uses, so equal inputs give equal answers.
- **Chebyshev evaluation** gives the value and its derivative in one pass;
  velocity is the derivative scaled by 2 / interval.
- **Delta T** is an IERS table (1 January of each year, 1972-2026, linearly
  interpolated). After 2026 it is the last value plus 0.1 s a year until
  2050, then Espenak-Meeus polynomials shifted to join; before 1972 the
  polynomials alone. After today it is a model, not a measurement, and the
  error is a few tenths of a second.
- **Apparent place** is built in the order light time, aberration, then one
  matrix for frame bias, IAU 2006 precession and nutation, then a rotation
  by the true obliquity for ecliptic coordinates. Sidereal longitude is the
  tropical longitude minus nutation minus the mean Lahiri ayanamsa.
- **Events** are found by scanning for a sign change of a wrapped angle (or
  of the Sun's altitude minus the standard altitude) at a step too small to
  skip a root, then refining with Brent's method to 0.1 ms.

## Checking

| Layer | Reference | Licence |
| --- | --- | --- |
| SPK reader | jplephem | MIT |
| Apparent places | Skyfield | MIT |
| Rise and set | Skyfield almanac | MIT |
| Element ends | Bisection on Skyfield's apparent places | MIT |

No reference code is used in the engine; the engine implements the published
formulas and cites the papers in the source. Astrology is out of scope. The
Swiss Ephemeris is not used as code or as a checker, because of its AGPL
licence.
