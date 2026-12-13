# Design

## Pipeline

```
DE440 (SPK)  ->  geometric states (km, km/s, ICRF, TDB)
UTC          ->  TAI -> TT -> TDB          (leap seconds; Delta T before 1972)
             ->  apparent places           (light time, aberration,
                                            precession-nutation, Earth rotation)
             ->  topocentric, refraction   (rise and set)
             ->  sidereal longitudes       (ayanamsa)
             ->  event finder              (bracket and refine roots)
             ->  panchang elements         (tithi, nakshatra, yoga, karana,
                                            sankranti, new and full moon)
             ->  calendar                  (amanta and purnimanta months,
                                            adhika and kshaya, solar calendars,
                                            Saka)
             ->  eclipses
             ->  tables, WASM, browser calendar
```

Each arrow is a layer with its own numeric check. A layer is not started
until the one below it passes.

## Crates

| Crate | Responsibility |
| --- | --- |
| `pe-ephem` | DAF/SPK container, type 2 Chebyshev segments, chains of centres, two-part TDB instants. Errors, never panics, on damaged files. |
| `pe-time` | Calendars and Julian days, leap seconds, TT, TDB - TT, Delta T. |
| `pe-cli` | The `panchang` binary: one command per layer, used by the checkers. |

Planned: `pe-astro` (apparent places, rise and set), `pe-events` (root
finding), `pe-calendar` (panchang and months), `pe-eclipse`, and `pe-wasm`
with a TypeScript front end.

## Precision choices

- **Time is two-part.** A TDB instant is `jd1 + jd2`, as in SOFA and
  jplephem. One f64 of seconds past J2000 resolves only about half a
  microsecond in 2150, which moves the Sun by about 15 mm. The record index
  and Chebyshev argument are found with the same floored division jplephem
  uses, so equal inputs give equal answers.
- **Chebyshev evaluation** gives the value and its derivative in one pass;
  velocity is the derivative scaled by 2 / interval.
- **Delta T** uses the Espenak-Meeus polynomials for 1600-2400. Event times
  are reported in UTC to the second, and the Delta T model is documented with
  each result, because before 1972 and after today it is a model, not a
  measurement.

## Checking

| Layer | Reference | Licence | Target |
| --- | --- | --- | --- |
| SPK reader | jplephem | MIT | 1 mm at 100,000 random times on DE440 |
| Time scales | pyerfa (SOFA) | BSD | exact for leap seconds; 1 microsecond for TDB - TT |
| Apparent places | Skyfield | MIT | 0.01 arcsecond |
| Rise and set | Skyfield almanac | MIT | 1 s at 50 cities |
| Panchang elements, sankranti | Own brute-force Skyfield checker (dense sampling, then bisection) | MIT | 1 s |
| Adhika and kshaya months | Brute-force month list from the checker | - | Same list, 1600-2400 |
| Eclipses | NASA Five Millennium Canon | Public domain | Every eclipse found; greatest eclipse within 10 s |
| Speed | - | - | 1,000 places x 800 years in under 10 min; one lookup in under 1 ms |

Astrology is out of scope. The Swiss Ephemeris is not used as code or as a
checker, because of its AGPL licence.
