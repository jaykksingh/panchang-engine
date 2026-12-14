# Third-party material

Panchang Engine is written from scratch. Third-party projects are used
**only as checkers or as input data**. Their code is never copied,
translated or linked into Panchang Engine, and no third-party files are
committed to this repository.

## Where it lives

All of it goes in `third_party/`, which `.gitignore` excludes. It reaches
the workspace as a separate upload.

| Material | Used for | Licence |
| --- | --- | --- |
| JPL DE440 (`de440.bsp`, about 115 MB) | Input: positions of the Sun, Moon and planets, 1550-2650 | Free public data from NASA JPL |
| JPL DE440s (`de440s.bsp`, about 32 MB) | Input for the day panchang and the checkers, 1849-2150. Download: `https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/de440s.bsp` | Free public data from NASA JPL |
| IERS Delta T values, 1972-2026 | Embedded in `pe-time` as a 55-number table, from the observed series published by USNO and IERS | Public data |

From pip, as checkers only:

| Package | Licence |
| --- | --- |
| jplephem | MIT |
| Skyfield | MIT |
| pyerfa (SOFA routines) | BSD |
| NumPy | BSD |

## Offline use

Skyfield's built-in time data (`load.timescale(builtin=True)`) covers
1600-2400 without a network connection, so the checkers run offline once
`de440s.bsp` is in `third_party/`.

## Not used

- **Swiss Ephemeris.** AGPL licence. Not used as code, data or checker.
- Any astrology software or data. Astrology is out of scope.
