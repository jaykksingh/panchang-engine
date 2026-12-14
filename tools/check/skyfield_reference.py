#!/usr/bin/env python3
"""Check Panchang Engine against Skyfield (MIT), used only as a reference.

  python tools/check/skyfield_reference.py apparent  [--count 100] [--from-year 1975 --to-year 2026]
  python tools/check/skyfield_reference.py risesets
  python tools/check/skyfield_reference.py elements  [--days 10]
  python tools/check/skyfield_reference.py all

Needs a built `panchang` binary (cargo build --release) and DE440s in
third_party/de440s.bsp. Reports the maximum error of each comparison.
Skyfield uses its built-in time data, so no network is needed.
"""
import argparse
import datetime as dt
import math
import os
import random
import re
import subprocess
import sys

import numpy as np
from skyfield import almanac
from skyfield.api import load, wgs84
from skyfield.nutationlib import iau2000b_radians

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BINARY = os.path.join(ROOT, "target", "release", "panchang")
EPH_PATH = os.environ.get("PANCHANG_EPHEMERIS", os.path.join(ROOT, "third_party", "de440s.bsp"))

ts = load.timescale(builtin=True)
eph = load(EPH_PATH)
earth, sun, moon = eph["earth"], eph["sun"], eph["moon"]

# (name, latitude, longitude east, UTC offset hours, east-positive)
CITIES = [
    ("Delhi", 28.6139, 77.2090, 5.5),
    ("Mumbai", 19.0760, 72.8777, 5.5),
    ("Chennai", 13.0827, 80.2707, 5.5),
    ("Kolkata", 22.5726, 88.3639, 5.5),
    ("Varanasi", 25.3176, 82.9739, 5.5),
    ("Kathmandu", 27.7172, 85.3240, 5.75),
    ("London", 51.5072, -0.1276, 0.0),
    ("New York", 40.7128, -74.0060, -5.0),
    ("Sydney", -33.8688, 151.2093, 11.0),
    ("Singapore", 1.3521, 103.8198, 8.0),
    ("Reykjavik", 64.1466, -21.9426, 0.0),
]


def run(args, stdin=None):
    out = subprocess.run([BINARY] + args, input=stdin, capture_output=True, text=True)
    if out.returncode != 0:
        sys.exit(out.stderr)
    return out.stdout


def wrap(deg):
    return (deg + 180.0) % 360.0 - 180.0


def check_apparent(count, start_year=1975, end_year=2026):
    rng = random.Random(1)
    times = []
    span = (end_year - start_year) * 365.25 * 86400
    for _ in range(count):
        d = dt.datetime(start_year, 1, 1) + dt.timedelta(seconds=rng.uniform(0, span))
        times.append(d)
    stdin = "\n".join(d.strftime("%Y-%m-%dT%H:%M:%S.") + f"{d.microsecond:06d}" for d in times)
    rows = [l.split() for l in run(["apparent"], stdin + "\n").splitlines() if not l.startswith("#")]
    worst = {}
    for d, row in zip(times, rows):
        mine = list(map(float, row[1:]))
        t = ts.utc(d.year, d.month, d.day, d.hour, d.minute, d.second + d.microsecond / 1e6)
        t2 = ts.utc(d.year, d.month, d.day, d.hour, d.minute, d.second + d.microsecond / 1e6)
        t2._nutation_angles_radians = iau2000b_radians(t2)
        for label, tt in (("vs Skyfield default (full IAU 2000A)", t), ("vs IAU 2000B nutation (same truncation)", t2)):
            i = 0
            for name, body in (("Sun", sun), ("Moon", moon)):
                ap = earth.at(tt).observe(body).apparent()
                ra, dec, _ = ap.radec(epoch="date")
                la, lo, _ = ap.ecliptic_latlon(epoch="date")
                theirs = [lo.degrees, la.degrees, ra._degrees, dec.degrees]
                for k, (key, a, b) in enumerate(zip(("lon", "lat", "ra", "dec"), mine[i:i + 4], theirs)):
                    err = abs(wrap(a - b)) * 3600.0
                    if key in ("lon", "ra"):
                        err *= 1.0  # arcseconds of longitude (not scaled by cos(dec))
                    w = worst.setdefault((label, name, key), 0.0)
                    worst[(label, name, key)] = max(w, err)
                i += 4
    print(f"Apparent places at {count} random UTC times, {start_year}-{end_year} (maximum error, arcseconds)")
    for label in ("vs Skyfield default (full IAU 2000A)", "vs IAU 2000B nutation (same truncation)"):
        print(f"  {label}")
        for name in ("Sun", "Moon"):
            vals = "  ".join(f"{k} {worst[(label, name, k)]:.5f}" for k in ("lon", "lat", "ra", "dec"))
            print(f"    {name:<5} {vals}")
    return worst


def parse_clock(text, date):
    """'07:06:05.123' or '... +1d' to a UTC datetime, given the local date."""
    m = re.match(r"(\d\d):(\d\d):(\d\d(?:\.\d+)?)(?: ([+-]\d+)d)?", text)
    h, mi, s, off = int(m[1]), int(m[2]), float(m[3]), int(m[4] or 0)
    return date + dt.timedelta(days=off, hours=h, minutes=mi, seconds=s)


def mine_day(lat, lon, tz, date):
    tzs = f"{'+' if tz >= 0 else '-'}{int(abs(tz)):02d}:{int(round((abs(tz) % 1) * 60)):02d}"
    text = run(["day", "--date", date.strftime("%Y-%m-%d"), "--lat", str(lat), "--lon", str(lon),
                "--tz", tzs, "--precise"])
    return text


def to_dt(t):
    return t.utc_datetime().replace(tzinfo=None)


def refine(is_up, t, up):
    """Bisect Skyfield's up/down flag to 0.1 ms around a coarse event time."""
    lo, hi = t.tt - 2.0 / 86400, t.tt + 2.0 / 86400
    for _ in range(40):
        mid = 0.5 * (lo + hi)
        if bool(is_up(ts.tt_jd(mid))) == up:
            hi = mid
        else:
            lo = mid
    return ts.tt_jd(0.5 * (lo + hi))


def check_risesets():
    dates = [dt.datetime(2026, 12, 15), dt.datetime(2026, 6, 21), dt.datetime(2025, 3, 20),
             dt.datetime(2000, 1, 1), dt.datetime(2031, 9, 5)]
    worst, rows = 0.0, []
    for name, lat, lon, tz in CITIES:
        topos = wgs84.latlon(lat, lon)
        for date in dates:
            local_midnight = date - dt.timedelta(hours=tz)
            t0 = ts.utc(local_midnight.year, local_midnight.month, local_midnight.day,
                        local_midnight.hour, local_midnight.minute)
            t1 = ts.tt_jd(t0.tt + 2.0)
            is_up = almanac.sunrise_sunset(eph, topos)
            times, ups = almanac.find_discrete(t0, t1, is_up)
            theirs = {}
            for t, u in zip(times, ups):
                key = "rise" if u else "set"
                # first sunrise of the local day, and the sunset that follows it
                if key == "rise" and "rise" not in theirs and to_dt(t) < local_midnight + dt.timedelta(days=1):
                    theirs["rise"] = to_dt(refine(is_up, t, True))
                elif key == "set" and "rise" in theirs and "set" not in theirs:
                    theirs["set"] = to_dt(refine(is_up, t, False))
            text = mine_day(lat, lon, tz, date)
            for label, key in (("Sunrise", "rise"), ("Sunset", "set")):
                m = re.search(rf"^{label}\s+(\S+(?: [+-]\d+d)?)\s*$", text, re.M)
                if not m or key not in theirs:
                    rows.append((name, date, label, None))
                    continue
                err = abs((parse_clock(m[1], date) - tz_shift(tz) - theirs[key]).total_seconds())
                rows.append((name, date, label, err))
                worst = max(worst, err)
    errs = [r[3] for r in rows if r[3] is not None]
    missing = [r for r in rows if r[3] is None]
    print(f"Sunrise and sunset: {len(CITIES)} cities x {len(dates)} dates = {len(errs)} events compared")
    print(f"  maximum error {worst:.3f} s, mean {np.mean(errs):.3f} s, median {np.median(errs):.3f} s")
    for d in dates:
        e = [r[3] for r in rows if r[1] == d and r[3] is not None]
        print(f"  {d:%Y-%m-%d}: {len(e)} events, maximum error {max(e):.3f} s")
    for name, date, label, err in sorted((r for r in rows if r[3] is not None), key=lambda r: -r[3])[:3]:
        print(f"  worst: {name} {date:%Y-%m-%d} {label} {err:.3f} s")
    for name, date, label, _ in missing:
        print(f"  not comparable (no event in both): {name} {date:%Y-%m-%d} {label}")
    return worst


def tz_shift(tz):
    return dt.timedelta(hours=tz)


def ayanamsa_lahiri(jd_tt):
    """Same published formula as pe-astro (CRC value + IAU 2006 p_A)."""
    def pa(t):
        return t * (5028.796195 + t * (1.1054348 + t * (0.00007964 + t * (-0.000023857 + t * -0.0000000383))))
    t0 = (2435553.5 - 2451545.0) / 36525.0  # 1956-03-21 0h
    t = (jd_tt - 2451545.0) / 36525.0
    return 23 + 15 / 60 + 0.658 / 3600 + (pa(t) - pa(t0)) / 3600


def angle_at(kind, tt):
    s = earth.at(tt).observe(sun).apparent()
    m = earth.at(tt).observe(moon).apparent()
    ls, ms = s.ecliptic_latlon(epoch="date")[1].degrees, m.ecliptic_latlon(epoch="date")[1].degrees
    # nutation in longitude is inside both; Skyfield's date ecliptic uses mean
    # obliquity with nutation applied, so subtract it for the sidereal zodiac
    from skyfield.nutationlib import iau2000b_radians
    dpsi = iau2000b_radians(tt)[0] * 180 / math.pi
    ay = ayanamsa_lahiri(tt.tt) + dpsi
    if kind in ("tithi", "karana"):
        return (ms - ls) % 360.0
    if kind == "nakshatra":
        return (ms - ay) % 360.0
    return ((ms - ay) + (ls - ay)) % 360.0


WIDTH = {"tithi": 12.0, "karana": 6.0, "nakshatra": 360 / 27, "yoga": 360 / 27}


def their_end(kind, start):
    """Next time the element changes, by scanning then bisection."""
    w = WIDTH[kind]
    target = (math.floor(angle_at(kind, start) / w) + 1) * w
    f = lambda tt: wrap(angle_at(kind, tt) - target)
    a = start
    step = 0.05
    while True:
        b = ts.tt_jd(a.tt + step)
        if f(a) < 0 <= f(b) and abs(f(a)) < 90 and abs(f(b)) < 90:
            break
        a = b
    lo, hi = a.tt, b.tt
    for _ in range(60):
        mid = 0.5 * (lo + hi)
        if f(ts.tt_jd(mid)) < 0:
            lo = mid
        else:
            hi = mid
    return ts.tt_jd(0.5 * (lo + hi))


def check_elements(days):
    name, lat, lon, tz = CITIES[0]
    worst = {k: 0.0 for k in WIDTH}
    n = 0
    for k in range(days):
        date = dt.datetime(2026, 12, 15) + dt.timedelta(days=3 * k)
        text = mine_day(lat, lon, tz, date)
        sr = re.search(r"^Sunrise\s+(\S+)", text, re.M)
        start_utc = parse_clock(sr[1], date) - tz_shift(tz)
        start = ts.utc(start_utc.year, start_utc.month, start_utc.day, start_utc.hour,
                       start_utc.minute, start_utc.second + start_utc.microsecond / 1e6)
        for kind, label in (("tithi", "Tithi"), ("nakshatra", "Nakshatra"), ("yoga", "Yoga"), ("karana", "Karana")):
            m = re.search(rf"^{label}\s+.*? until (\S+(?: [+-]\d+d)?)\s*$", text, re.M)
            mine = parse_clock(m[1], date) - tz_shift(tz)
            theirs = to_dt(their_end(kind, start))
            worst[kind] = max(worst[kind], abs((mine - theirs).total_seconds()))
        n += 1
    print(f"Element ends at {name}, {n} days from 2026-12-15 every 3 days (maximum error, seconds)")
    print("  " + "  ".join(f"{k} {v:.3f}" for k, v in worst.items()))
    print("  (nakshatra and yoga use the same ayanamsa formula on both sides: this checks the")
    print("   apparent-place chain and root finding, not the choice of ayanamsa)")
    return worst


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("what", choices=["apparent", "risesets", "elements", "all"])
    ap.add_argument("--count", type=int, default=100)
    ap.add_argument("--days", type=int, default=10)
    ap.add_argument("--from-year", type=int, default=1975)
    ap.add_argument("--to-year", type=int, default=2026)
    a = ap.parse_args()
    if not os.path.exists(BINARY):
        sys.exit("build first: cargo build --release")
    if a.what in ("apparent", "all"):
        check_apparent(a.count, a.from_year, a.to_year)
    if a.what in ("risesets", "all"):
        check_risesets()
    if a.what in ("elements", "all"):
        check_elements(a.days)
