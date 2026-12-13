"""Compare `panchang spk-state` with jplephem at random times.

Usage:
    python tools/check/jplephem_reference.py third_party/de440.bsp \
        --count 100000 --seed 1 [--target 301 --observer 399]

Draws two-part TDB Julian days (whole day + fraction, as SOFA and jplephem
use them) uniformly over the span every needed segment covers,
asks the Rust reader for positions, computes the same with jplephem
(MIT licence) and prints the largest position and velocity differences.
Exit status is 1 if the position difference exceeds --tolerance-mm.
"""

import argparse
import random
import subprocess
import sys

import numpy as np
from jplephem.spk import SPK


def chain(kernel, body):
    """Segments from `body` down to the solar-system barycentre."""
    out = []
    while body != 0:
        seg = next((s for s in kernel.segments if s.target == body), None)
        if seg is None:
            sys.exit(f"no segment for body {body}")
        out.append(seg)
        body = seg.center
    return out


def state(segments, jd1, jd2):
    pos = np.zeros(3)
    vel = np.zeros(3)
    for seg in segments:
        p, v = seg.compute_and_differentiate(jd1, jd2)
        pos += p
        vel += v / 86400.0  # jplephem gives km per day
    return pos, vel


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("bsp")
    ap.add_argument("--count", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--target", type=int, default=301)
    ap.add_argument("--observer", type=int, default=399)
    ap.add_argument("--tolerance-mm", type=float, default=1.0)
    ap.add_argument("--panchang", default="target/release/panchang")
    args = ap.parse_args()

    kernel = SPK.open(args.bsp)
    t_chain = chain(kernel, args.target)
    o_chain = chain(kernel, args.observer)
    lo = max(s.start_jd for s in t_chain + o_chain)
    hi = min(s.end_jd for s in t_chain + o_chain)

    rng = random.Random(args.seed)
    jds = []
    for _ in range(args.count):
        jd = rng.uniform(lo, hi)
        jd1 = float(int(jd)) + 0.5 if jd - int(jd) >= 0.5 else float(int(jd)) - 0.5
        jds.append((jd1, rng.random()))
    jds = [(a, b) for a, b in jds if lo <= a + b <= hi]
    text = "\n".join(f"{a!r} {b!r}" for a, b in jds)
    run = subprocess.run(
        [args.panchang, "spk-state", args.bsp, str(args.target), str(args.observer)],
        input=text,
        capture_output=True,
        text=True,
        check=True,
    )
    rows = [list(map(float, line.split())) for line in run.stdout.splitlines()]
    if len(rows) != len(jds):
        sys.exit(f"expected {len(jds)} rows, got {len(rows)}")

    worst_p = worst_v = 0.0
    worst_jd = None
    for (jd1, jd2), row in zip(jds, rows):
        jd = jd1 + jd2
        tp, tv = state(t_chain, jd1, jd2)
        op, ov = state(o_chain, jd1, jd2)
        dp = np.linalg.norm(np.array(row[1:4]) - (tp - op)) * 1e6  # mm
        dv = np.linalg.norm(np.array(row[4:7]) - (tv - ov)) * 1e6  # mm/s
        if dp > worst_p:
            worst_p, worst_jd = dp, jd
        worst_v = max(worst_v, dv)

    print(f"{len(jds)} times, JD {lo:.1f} to {hi:.1f}, body {args.target} from {args.observer}")
    print(f"max position difference {worst_p:.4f} mm (at JD {worst_jd:.6f})")
    print(f"max velocity difference {worst_v:.6f} mm/s")
    sys.exit(0 if worst_p <= args.tolerance_mm else 1)


if __name__ == "__main__":
    main()
