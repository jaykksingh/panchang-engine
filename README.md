# Panchang Engine

A precision ephemeris and Indian calendar engine, written from scratch in
Rust, with no external crates.

Panchang Engine reads NASA JPL's DE440 ephemeris, builds the apparent places
of the Sun and Moon, and from them prints a day panchang for any place:
sunrise and sunset, and the tithi, nakshatra, yoga and karana at sunrise,
each with its exact end time, plus the amanta lunar month. Astrology is out
of scope: this is astronomy and calendar arithmetic only.

## Try it in five minutes

Rust 1.75 or newer. Nothing to install but the ephemeris file.

```sh
git clone https://github.com/jaykksingh/panchang-engine
cd panchang-engine

# 1. Get the ephemeris: JPL DE440s, about 32 MB, public domain (never committed)
mkdir -p third_party
curl -L -o third_party/de440s.bsp \
  https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/de440s.bsp

# 2. Build and run
cargo build --release
./target/release/panchang day --date 2026-12-15 --lat 28.6139 --lon 77.2090 \
  --tz +05:30 --place Delhi
```

Output (about 15 ms):

```
Panchang for 2026-12-15, Tuesday
Place       Delhi, 28.6139 N, 77.2090 E, UTC+05:30
Ephemeris   de440s.bsp (JPL SPK)

Sunrise     07:06:05
Sunset      17:26:13
Day length  10:20:08

Month       Margashirsha (amanta), Shukla paksha
Elements at sunrise, and the changes before the next sunrise:
Tithi      Shukla Shashthi until 21:19:54
           then Shukla Saptami until 22:46:21 +1d
Nakshatra  Dhanishta until 11:53:44
           then Shatabhisha until 14:03:20 +1d
Yoga       Harshana until 13:39:00
           then Vajra until 13:47:16 +1d
Karana     Kaulava until 08:22:08
           then Taitila until 21:19:54
           then Gara until 10:08:24 +1d
```

Any city works: latitude is positive north, longitude positive east, `--tz`
is the civil offset (`+05:30`, `-08:00`). `--precise` prints milliseconds.
A month at a time:

```sh
./target/release/panchang month --year 2026 --month 12 \
  --lat 28.6139 --lon 77.2090 --tz +05:30
```

```
Date       Day Sunrise  Sunset    Tithi                                  Nakshatra                            Yoga                             Karana
2026-12-01 Tue 06:56:11 17:23:49  Krishna Ashtami until 23:14:21         Magha until 09:01:27                 Vaidhriti until 12:16:09         Balava until 11:38:40
2026-12-02 Wed 06:56:57 17:23:49  Krishna Navami until 22:52:32          Purva Phalguni until 08:55:54        Vishkambha until 10:32:45        Taitila until 10:59:05
...
```

The ephemeris is found through `--ephemeris FILE`, then `PANCHANG_EPHEMERIS`,
then `third_party/de440s.bsp`.

## Status

What works now:

| Crate | What it does |
| --- | --- |
| `pe-ephem` | Bounds-checked reader for JPL SPK/DAF files such as DE440. Type 2 Chebyshev segments (position and velocity), chains of centres, two-part TDB times. |
| `pe-time` | Julian days and proleptic Gregorian and Julian dates; leap seconds; TT, TDB; Delta T from an IERS table for 1972-2026 and polynomials elsewhere. |
| `pe-astro` | Apparent geocentric places of the Sun and Moon: light time, relativistic annual aberration, IAU 2006 precession, frame bias, IAU 2000B nutation (77 terms), Earth rotation. WGS84 observers and topocentric altitude. Lahiri ayanamsa. A bracketing Brent root finder. |
| `pe-panchang` | Sunrise and sunset (Sun's centre at -0.8333 degrees), tithi, nakshatra, yoga, karana with end times, amanta month name with a first-cut adhika flag. |
| `pe-cli` | The `panchang` binary: `day`, `month`, `apparent`, `jd`, `spk-info`, `spk-state`. |

Measured against Skyfield (MIT) and jplephem (MIT), with
`tools/check/skyfield_reference.py` and `tools/check/jplephem_reference.py`:

| Check | Result |
| --- | --- |
| Reader vs jplephem, DE440s, 1,000 random times 1850-2150 | within 0.4 mm (Moon, Sun, Mercury, Jupiter); Moon at 100,000 times within 0.03 mm |
| Sun and Moon apparent longitude, latitude, RA, Dec, 100 random times 1975-2026, vs Skyfield | within 0.0017 arcsecond (0.00004 arcsecond against Skyfield's IAU 2000B; the rest is the 2000B truncation) |
| Sunrise and sunset, 11 cities x 5 dates (110 events) vs Skyfield almanac | maximum 0.59 s; at most 0.15 s for dates up to 2026-12-15 (the 0.59 s is a 2031 date, where Delta T is a guess) |
| Tithi, nakshatra, yoga, karana end times, 10 days at Delhi, vs a bisection search on Skyfield's places | within 0.003 s (nakshatra and yoga use the same ayanamsa formula on both sides, so this does not test the ayanamsa choice) |

Known limits, stated plainly:

- Before 1972 the Moon and Sun differ from Skyfield by seconds of time up to
  tens of seconds (Moon up to 27 arcseconds in 1900-1920). It looks like a
  difference in how the two programs treat UTC before 1972; it has not been
  isolated yet.
- The Delta T table was read from the same USNO/IERS series that Skyfield
  bundles, so Delta T error is not part of the comparisons above.
- Delta T after 2026 is a guess (last IERS value plus 0.1 s a year); sunrise
  times drift by a fraction of a second per year beyond 2026.
- No gravitational light deflection, no polar motion, no diurnal aberration.
- Sunrise and sunset use the conventional fixed altitude of -0.8333 degrees,
  not a refraction model, and sea-level horizons unless `--height` is given
  (height changes the position, not the horizon dip).
- The Lahiri ayanamsa is defined from the 1956 Calendar Reform Committee
  value and IAU 2006 precession. Other Lahiri implementations differ by a few
  arcseconds (about 2 seconds of Moon time per arcsecond). It has not been
  compared against an independent panchang.
- The adhika flag (a month with no sankranti) is a first-cut rule. It gives
  the right answer for 2026 (adhika Jyeshtha, May 17 to June 15) but has not
  been checked against an independent list. Kshaya months, purnimanta
  months, sankrantis, regional solar calendars, the Saka calendar and
  eclipses are not built.

## Build and test

```sh
cargo build --release
cargo test --workspace      # 39 tests, about 2 s
```

Tests that need DE440s read `PANCHANG_EPHEMERIS` or `third_party/de440s.bsp`
and skip with a message if the file is absent. The rest are pure unit tests.

## Other commands

```sh
# Julian day and time scales for a UTC instant
panchang jd 2026-12-13T10:30:00

# Segments of an ephemeris file
panchang spk-info third_party/de440s.bsp

# Apparent Sun and Moon (degrees of date) at UTC times on standard input
echo 2026-12-15T00:00:00 | panchang apparent

# Geometric Moon position from the Earth: TDB Julian days on stdin
echo "2461388.5 0.25" | panchang spk-state third_party/de440s.bsp 301 399
```

## Checking

Python is used only to check results. Install the checkers with
`pip install -r tools/check/requirements.txt`, build the release binary, then:

```sh
python tools/check/skyfield_reference.py all          # apparent places, rise and set, element ends
python tools/check/jplephem_reference.py third_party/de440s.bsp --count 100000
```

## Data

Input data goes in `third_party/`, which is never committed; see
[docs/THIRD_PARTY.md](docs/THIRD_PARTY.md). The design notes are in
[docs/DESIGN.md](docs/DESIGN.md) and the next phase in
[docs/ROADMAP.md](docs/ROADMAP.md).

## Licence

MIT. See [LICENSE](LICENSE).
