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
| JPL DE440s (`de440s.bsp`, about 32 MB) | Smaller input for quick checks, 1850-2150 | Free public data from NASA JPL |
| NASA Five Millennium Canon of Solar and Lunar Eclipses (catalogue tables) | Checker for eclipse search | Public domain (NASA) |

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
the files above are uploaded.

## Not used

- **Swiss Ephemeris.** AGPL licence. Not used as code, data or checker.
- Any astrology software or data. Astrology is out of scope.
