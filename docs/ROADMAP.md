# Roadmap

## Rule

No layer is built until the layer below it passes its check. In particular,
nothing above the reader is started until the DE440 reader matches jplephem
within 1 mm at 100,000 random times.

## Targets

1. DE440 reader matches jplephem within 1 mm at 100,000 random times.
2. Apparent places of the Sun and Moon match Skyfield within 0.01 arcsecond.
3. Sunrise and sunset match Skyfield within 1 s at 50 cities.
4. Tithi, nakshatra, yoga and karana ends and sankrantis fall within 1 s of
   my own brute-force checker.
5. Every eclipse 1600-2400 in NASA's Five Millennium Canon is found, with
   greatest eclipse within 10 s.
6. Adhika and kshaya months for 1600-2400 match the checker's list exactly.
7. Tables for 1,000 places x 800 years build in under 10 minutes; a single
   day lookup takes under 1 ms.

## Sessions

1. **Reader and time.** DE440 reader, two-part TDB, time scales, Delta T.
   Gate: target 1 at 100,000 times.
2. **Apparent places.** Light time, aberration, IAU 2006/2000A
   precession-nutation, Earth rotation, topocentric positions. Target 2.
3. **Rise, set and events.** Refraction, rise and set; a general event
   finder (bracket, then refine). Target 3.
4. **Panchang.** Sidereal longitudes, tithi, nakshatra, yoga, karana,
   sankranti, new and full moons; the brute-force checker. Target 4.
5. **Calendar and eclipses.** Amanta and purnimanta months, adhika and
   kshaya, regional solar calendars, Saka; eclipse search against the
   canon. Targets 5 and 6.
6. **Scale and browser.** Bulk tables, WASM build, TypeScript calendar view,
   benchmarks. Target 7.

## Done

- SPK/DAF reader, type 2 segments, chains of centres, two-part TDB.
- Calendars, leap seconds, TT, TDB - TT, Delta T.
- `panchang jd`, `spk-info`, `spk-state`.
- `tools/check/jplephem_reference.py`. On DE440s (1850-2150), 1,000 random
  times: within 0.4 mm for the Moon, Sun, Mercury and Jupiter. Moon from
  Earth at 100,000 random times: within 0.03 mm.
- Still to do for the gate: the same 100,000-time run on the full DE440
  file (1550-2650).
