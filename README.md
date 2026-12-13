# Panchang Engine

A precision ephemeris and Indian calendar engine, written from scratch in
Rust.

Panchang Engine computes where the Sun and Moon are, to the accuracy of the
JPL ephemerides. From that it finds the instants that make up a panchang:

- sunrise and sunset
- the ends of each tithi, nakshatra, yoga and karana
- sankrantis
- new and full moons
- eclipses

It then builds the lunisolar calendar: amanta and purnimanta months, adhika
(leap) and kshaya (lost) months, regional solar calendars and the national
Saka calendar. A TypeScript and WebAssembly calendar runs in the browser.

Every layer is checked against an independent reference before the next one
is built. Astrology is out of scope: this is astronomy and calendar
arithmetic only.

## Status

The first layer is in place:

| Crate | What it does now |
| --- | --- |
| `pe-ephem` | Bounds-checked reader for JPL SPK/DAF files such as DE440. Evaluates type 2 Chebyshev segments (position and velocity), chains bodies through their centres, and takes two-part TDB times. |
| `pe-time` | Julian days to and from proleptic Gregorian and Julian dates; leap-second table; TT, TDB and a Delta T model for 1600-2400. |
| `pe-cli` | The `panchang` binary. |

Checked so far: against jplephem on DE440s, at 1,000 random times from 1850
to 2150, the reader agrees within 0.4 mm for the Moon, Sun, Mercury and
Jupiter, and at 100,000 random times within 0.03 mm for the Moon. The same
100,000-time check on the full DE440 file is the gate for the next layer;
see [docs/ROADMAP.md](docs/ROADMAP.md).

## Build

Rust 1.75 or newer. No external crates, so it builds offline.

```sh
cargo build --release
cargo test --workspace
```

## Use

```sh
# Julian day and time scales for a UTC instant
panchang jd 2026-12-13T10:30:00
panchang jd 1582-10-04 --julian

# Segments of an ephemeris file
panchang spk-info third_party/de440.bsp

# Geometric Moon position from the Earth: TDB Julian days on stdin
echo "2461388.5 0.25" | panchang spk-state third_party/de440.bsp 301 399
```

## Checking

Python is used only to check results. Install the checkers with
`pip install -r tools/check/requirements.txt`, then run:

```sh
python tools/check/jplephem_reference.py third_party/de440.bsp --count 100000
```

## Data

The JPL DE440 ephemeris and NASA's Five Millennium Canon of eclipses go in
`third_party/`. That folder is never committed; see
[docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## Licence

MIT. See [LICENSE](LICENSE).
