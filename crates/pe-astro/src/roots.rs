//! Root finding for event times: bracket a sign change by stepping, then
//! refine with Brent's method (Brent 1973, "Algorithms for Minimization
//! without Derivatives", ch. 4), which falls back to bisection when the
//! interpolation misbehaves and so always converges inside the bracket.

/// Root of `f` in `[a, b]`, given `f(a)` and `f(b)` of opposite sign (or
/// one of them zero). The result is within `tol` of a root of `f`.
pub fn brent<F: FnMut(f64) -> f64>(mut f: F, a: f64, b: f64, tol: f64) -> Option<f64> {
    let (mut a, mut b) = (a, b);
    let (mut fa, mut fb) = (f(a), f(b));
    if fa == 0.0 {
        return Some(a);
    }
    if fb == 0.0 {
        return Some(b);
    }
    if fa.signum() == fb.signum() {
        return None;
    }
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..200 {
        if fb.signum() == fc.signum() {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol1 = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol;
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol1 || fb == 0.0 {
            return Some(b);
        }
        if e.abs() >= tol1 && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                p = 2.0 * xm * s;
                q = 1.0 - s;
            } else {
                let q0 = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * xm * q0 * (q0 - r) - (b - a) * (r - 1.0));
                q = (q0 - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 {
                q = -q;
            }
            p = p.abs();
            if 2.0 * p < (3.0 * xm * q - (tol1 * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = xm;
                e = d;
            }
        } else {
            d = xm;
            e = d;
        }
        a = b;
        fa = fb;
        b += if d.abs() > tol1 { d } else { tol1.copysign(xm) };
        fb = f(b);
    }
    Some(b)
}

/// First rising crossing of zero (negative to non-negative) of `f` in
/// `[start, end]`, scanning in steps of `step`. Pairs of samples where
/// `|f|` exceeds `max_abs` at either end are skipped: this rejects the
/// jump of a wrapped angle from +180 to -180.
pub fn first_rising<F: FnMut(f64) -> f64>(
    f: &mut F,
    start: f64,
    end: f64,
    step: f64,
    max_abs: f64,
    tol: f64,
) -> Option<f64> {
    crossings(f, start, end, step, max_abs, tol, true)
        .into_iter()
        .next()
}

/// Every crossing of zero of `f` in `[start, end]`, as `(time, rising)`.
pub fn all_crossings<F: FnMut(f64) -> f64>(
    f: &mut F,
    start: f64,
    end: f64,
    step: f64,
    tol: f64,
) -> Vec<(f64, bool)> {
    crossings(f, start, end, step, f64::INFINITY, tol, true)
        .into_iter()
        .zip(std::iter::repeat(true))
        .chain(
            crossings(f, start, end, step, f64::INFINITY, tol, false)
                .into_iter()
                .zip(std::iter::repeat(false)),
        )
        .collect()
}

fn crossings<F: FnMut(f64) -> f64>(
    f: &mut F,
    start: f64,
    end: f64,
    step: f64,
    max_abs: f64,
    tol: f64,
    rising: bool,
) -> Vec<f64> {
    let mut out = Vec::new();
    let mut t0 = start;
    let mut f0 = f(t0);
    while t0 < end {
        let t1 = (t0 + step).min(end);
        let f1 = f(t1);
        let crosses = if rising {
            f0 < 0.0 && f1 >= 0.0
        } else {
            f0 >= 0.0 && f1 < 0.0
        };
        if crosses && f0.abs() < max_abs && f1.abs() < max_abs {
            if let Some(root) = brent(&mut *f, t0, t1, tol) {
                out.push(root);
            }
        }
        t0 = t1;
        f0 = f1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_roots_of_smooth_and_awkward_functions() {
        let r = brent(|x| x * x * x - 2.0, 0.0, 2.0, 1e-14).unwrap();
        assert!((r - 2f64.cbrt()).abs() < 1e-12);
        // A function that is nearly flat before the root.
        let r = brent(|x| (x - 0.3).powi(5), -1.0, 3.0, 1e-12).unwrap();
        assert!((r - 0.3).abs() < 1e-2);
        let r = brent(|x| x.cos() - x, 0.0, 1.0, 1e-14).unwrap();
        assert!((r - 0.739_085_133_215_160_6).abs() < 1e-12);
        assert!(brent(|x| x * x + 1.0, -1.0, 1.0, 1e-9).is_none());
        assert_eq!(brent(|x| x, 0.0, 1.0, 1e-9), Some(0.0));
    }

    #[test]
    fn scanning_finds_rising_and_falling_crossings() {
        let mut f = |x: f64| (x * 3.0).sin();
        let all = all_crossings(&mut f, 0.1, 3.0, 0.1, 1e-12);
        let pi3 = std::f64::consts::PI / 3.0;
        // Zeros at pi/3 (falling) and 2 pi/3 (rising) lie inside (0.1, 3).
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|&(t, up)| !up && (t - pi3).abs() < 1e-9));
        assert!(all
            .iter()
            .any(|&(t, up)| up && (t - 2.0 * pi3).abs() < 1e-9));
    }

    #[test]
    fn wrapped_angle_jump_is_not_a_root() {
        use crate::math::wrap180;
        // Falling at 100 degrees per unit: zero at 1.8, and the jump from
        // -180 to +180 at the start looks like a rise but is not a root.
        let mut f = |x: f64| wrap180(180.0 - 100.0 * x);
        assert!(first_rising(&mut f, 0.0, 3.0, 0.05, 90.0, 1e-12).is_none());
        let mut g = |x: f64| wrap180(100.0 * x - 90.0);
        let r = first_rising(&mut g, 0.0, 3.0, 0.05, 90.0, 1e-12).unwrap();
        assert!((r - 0.9).abs() < 1e-9, "{r}");
    }
}
