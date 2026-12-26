// Written for solidcorex. Apache-2.0.
//! A law round's law less the wall (rows `PF4819`, `PF4879`): where the round's offset keeps a
//! round, and the law it is asked again at there.
//!
//! The inward offset of a rolling-ball round is the round about the same centres at the law
//! less the wall, `r(t) - s_0 d` ([`crate::blends`]' `law_round`). Where that is zero or less
//! the ball is gone: the offset of the round's corner is the moved supports' sharp edge, as a
//! constant round of `r <= s_0 d` leaves it (its `Route::Exact(None)`). A ball of no radius at
//! a centre `r` off each support lies `r - s_0 d <= 0` off each moved support, on their meet:
//! where the law less the wall crosses zero the moved round closes to a point on the moved
//! edge, and the round's offset is a round whose law runs to zero at each end of a stretch
//! (scx-blend's zero ends, row `PF535`), the edge sharp between the stretches.
//!
//! Here the law is a list of polynomial pieces in Bernstein form over shares of its run
//! (`0` to `1` from its start). [`stretches`] finds where it stays above zero: each piece's
//! roots by subdivision of its control values (a Bernstein polynomial has no more roots in its
//! span than its control values have sign changes), each root to the last bit by bisection;
//! each stretch's law is its pieces cut there (de Casteljau), zero at the cuts. On a closed
//! edge a stretch above zero at the law's end runs on into one above zero at its start.

use scx_blend::EdgeLaw;
use scx_brep::VertexId;
use scx_num::units::Length;
use scx_surface::blend::{LawRound, Measure};

/// One polynomial piece of a law over the shares `[a, b]` of its run, its Bernstein values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) values: Vec<f64>,
}

/// A stretch of a law's run where it is above zero, from share `from` to `to` (`to` past `1`
/// where, on a closed edge, it runs on past the law's start), and the law over it, zero where
/// the stretch is cut (its first value at an unplaced stand-in vertex).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stretch {
    pub(crate) from: f64,
    pub(crate) to: f64,
    pub(crate) law: EdgeLaw,
}

/// Where the law of `pieces` (one after another over `0` to `1`, one degree) is above zero,
/// read on a `closed` edge or not: empty where it is nowhere above zero, one stretch `0` to `1`
/// with the pieces' own law where it is above zero all along. `None` where a stretch's law is
/// one [`EdgeLaw::bspline`] does not take (a value below zero inside a cut piece, a pinch).
pub(crate) fn stretches(
    pieces: &[Piece],
    closed: bool,
    measure: Measure,
    round: LawRound,
    stand_in: VertexId,
) -> Option<Vec<Stretch>> {
    // every piece cut at its roots; each part with whether it is above zero
    let mut parts: Vec<(Piece, bool)> = Vec::new();
    for p in pieces {
        let mut cuts: Vec<f64> = Vec::new();
        roots(&p.values, 0.0, 1.0, &mut cuts);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let mut lo = 0.0;
        for t in cuts.into_iter().chain(std::iter::once(1.0)) {
            if t <= lo {
                continue;
            }
            let mut values = sub(&p.values, lo, t);
            // a cut is a root: exactly zero there
            if lo > 0.0
                && let Some(v) = values.first_mut()
            {
                *v = 0.0;
            }
            if t < 1.0
                && let Some(v) = values.last_mut()
            {
                *v = 0.0;
            }
            let mid = eval(&p.values, 0.5 * (lo + t));
            let at = |s: f64| p.a + s * (p.b - p.a);
            parts.push((
                Piece {
                    a: at(lo),
                    b: if t == 1.0 { p.b } else { at(t) },
                    values,
                },
                mid > 0.0,
            ));
            lo = t;
        }
    }
    // the runs of parts above zero
    let mut runs: Vec<Vec<Piece>> = Vec::new();
    let mut open = false;
    for (part, above) in parts {
        if !above {
            open = false;
            continue;
        }
        match runs.last_mut() {
            Some(run) if open => run.push(part),
            _ => runs.push(vec![part]),
        }
        open = true;
    }
    // on a closed edge, a run to the law's end runs on into one from its start
    let ends_at = |r: &[Piece], s: f64| r.last().is_some_and(|p| p.b == s);
    let starts_at = |r: &[Piece], s: f64| r.first().is_some_and(|p| p.a == s);
    if closed
        && runs.len() > 1
        && runs.last().is_some_and(|r| ends_at(r, 1.0))
        && runs.first().is_some_and(|r| starts_at(r, 0.0))
    {
        let first = runs.remove(0);
        if let Some(last) = runs.last_mut() {
            last.extend(first.into_iter().map(|p| Piece {
                a: p.a + 1.0,
                b: p.b + 1.0,
                values: p.values,
            }));
        }
    }
    let mut out = Vec::with_capacity(runs.len());
    for run in runs {
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            continue;
        };
        let (from, to) = (first.a, last.b);
        let law = law_of(&run, measure, round, stand_in)?;
        out.push(Stretch { from, to, law });
    }
    Some(out)
}

/// The law of the pieces `run` (one after another, one degree) as one B-spline over their
/// span: each interior break repeated to the degree, so its control values are the pieces'
/// Bernstein values, neighbours sharing their end value.
pub(crate) fn law_of(
    run: &[Piece],
    measure: Measure,
    round: LawRound,
    from: VertexId,
) -> Option<EdgeLaw> {
    let (first, last) = (run.first()?, run.last()?);
    let degree = first.values.len().checked_sub(1).filter(|&p| p > 0)?;
    let (t0, t1) = (first.a, last.b);
    let mut knots = vec![0.0; degree + 1];
    let mut values: Vec<Length> = Vec::new();
    for (j, p) in run.iter().enumerate() {
        if j > 0 {
            knots.extend(std::iter::repeat_n((p.a - t0) / (t1 - t0), degree));
        }
        let skip = usize::from(j > 0);
        values.extend(p.values.iter().skip(skip).map(|&v| Length::from_mm(v)));
    }
    knots.extend(std::iter::repeat_n(1.0, degree + 1));
    EdgeLaw::bspline(measure, round, degree, &knots, &values, from).ok()
}

/// The pieces `run` (one after another) over `[from, to]`: those outside it left out, the first
/// and the last cut at its ends, or run on to them by their own polynomials.
pub(crate) fn cut_to(run: &[Piece], [from, to]: [f64; 2]) -> Vec<Piece> {
    let n = run.len();
    let inside = |(j, p): &(usize, &Piece)| (*j == 0 || p.a < to) && (*j + 1 == n || p.b > from);
    let mut out: Vec<Piece> = run
        .iter()
        .enumerate()
        .filter(inside)
        .map(|(_, p)| p.clone())
        .collect();
    let share = |p: &Piece, t: f64| (t - p.a) / (p.b - p.a);
    if let Some(p) = out.last_mut() {
        (p.values, p.b) = (split(&p.values, share(p, to)).0, to);
    }
    if let Some(p) = out.first_mut() {
        (p.values, p.a) = (split(&p.values, share(p, from)).1, from);
    }
    out
}

/// The Bernstein polynomial of `values` at `t` (de Casteljau).
fn eval(values: &[f64], t: f64) -> f64 {
    let mut v = values.to_vec();
    for k in 1..v.len() {
        for i in 0..v.len() - k {
            let (Some(&x), Some(&y)) = (v.get(i), v.get(i + 1)) else {
                continue;
            };
            if let Some(slot) = v.get_mut(i) {
                *slot = (1.0 - t) * x + t * y;
            }
        }
    }
    v.first().copied().unwrap_or(0.0)
}

/// The Bernstein values of `values` at `t` split in two (de Casteljau): over `[0, t]` and
/// `[t, 1]`, sharing the value at `t`.
fn split(values: &[f64], t: f64) -> (Vec<f64>, Vec<f64>) {
    let n = values.len();
    let mut v = values.to_vec();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for k in 0..n {
        if let Some(&x) = v.first() {
            left.push(x);
        }
        if let Some(&x) = v.get(n - 1 - k) {
            right.push(x);
        }
        for i in 0..n.saturating_sub(k + 1) {
            let (Some(&x), Some(&y)) = (v.get(i), v.get(i + 1)) else {
                continue;
            };
            if let Some(slot) = v.get_mut(i) {
                *slot = (1.0 - t) * x + t * y;
            }
        }
    }
    right.reverse();
    (left, right)
}

/// The Bernstein values of `values` over its sub-span `[a, b]` of `[0, 1]`.
fn sub(values: &[f64], a: f64, b: f64) -> Vec<f64> {
    let right = if a > 0.0 {
        split(values, a).1
    } else {
        values.to_vec()
    };
    if b < 1.0 {
        split(&right, (b - a) / (1.0 - a)).0
    } else {
        right
    }
}

/// The roots strictly inside `(lo, hi)` (the span of `values`, Bernstein over it, as a share
/// of the piece) where the polynomial changes sign, pushed onto `out`: none where the control
/// values keep one sign (zero counted with neither), one found by bisection where the end
/// values have opposite signs and the control values change sign once, else the span halved.
fn roots(values: &[f64], lo: f64, hi: f64, out: &mut Vec<f64>) {
    let changes = values
        .iter()
        .filter(|&&v| v != 0.0)
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| matches!(w, [a, b] if (**a > 0.0) != (**b > 0.0)))
        .count();
    if changes == 0 {
        return;
    }
    let (Some(&first), Some(&last)) = (values.first(), values.last()) else {
        return;
    };
    let mid = 0.5 * (lo + hi);
    if !(lo < mid && mid < hi) {
        // the span is one bit wide: the sign changes here
        if lo > 0.0 && hi < 1.0 {
            out.push(mid);
        }
        return;
    }
    if changes == 1 && first != 0.0 && last != 0.0 && (first > 0.0) != (last > 0.0) {
        // one root: bisect the polynomial to the last bit
        let (mut a, mut b) = (0.0_f64, 1.0_f64);
        let up = last > 0.0;
        loop {
            let m = 0.5 * (a + b);
            if !(a < m && m < b) {
                break;
            }
            if (eval(values, m) > 0.0) == up {
                b = m;
            } else {
                a = m;
            }
        }
        let t = lo + 0.5 * (a + b) * (hi - lo);
        if t > 0.0 && t < 1.0 {
            out.push(t);
        }
        return;
    }
    let (l, r) = split(values, 0.5);
    roots(&l, lo, mid, out);
    // a root on the split itself leaves both halves zero there, a sign change in neither
    let before = l.iter().rev().find(|&&v| v != 0.0);
    let after = r.iter().find(|&&v| v != 0.0);
    if l.last() == Some(&0.0)
        && matches!((before, after), (Some(a), Some(b)) if (*a > 0.0) != (*b > 0.0))
        && mid > 0.0
        && mid < 1.0
    {
        out.push(mid);
    }
    roots(&r, mid, hi, out);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    fn v0() -> VertexId {
        VertexId::from_raw(0)
    }

    #[test]
    fn a_law_run_on_keeps_its_end_pieces_lines_and_a_cut_one_leaves_out_what_is_past_it() {
        let run = [line(0.0, 0.5, 4.0, 3.0), line(0.5, 1.0, 3.0, 1.0)];
        let near = |got: Vec<Piece>, want: &[Piece]| {
            assert_eq!(got.len(), want.len(), "{got:?}");
            for (g, w) in got.iter().zip(want) {
                let flat = |p: &Piece| [p.a, p.b, p.values[0], p.values[1]];
                for (x, y) in flat(g).into_iter().zip(flat(w)) {
                    assert!((x - y).abs() < 1e-14, "{got:?}");
                }
            }
        };
        let on = [line(-0.25, 0.5, 4.5, 3.0), line(0.5, 1.125, 3.0, 0.5)];
        near(cut_to(&run, [-0.25, 1.125]), &on);
        near(cut_to(&run, [0.0, 1.0]), &run);
        near(cut_to(&run, [0.625, 0.75]), &[line(0.625, 0.75, 2.5, 2.0)]);
        near(cut_to(&run, [0.25, 0.5]), &[line(0.25, 0.5, 3.5, 3.0)]);
    }

    fn line(a: f64, b: f64, va: f64, vb: f64) -> Piece {
        Piece {
            a,
            b,
            values: vec![va, vb],
        }
    }

    /// The test's law `0.08, 0.28, 0.08` less a wall of `0.12`: above zero from share `0.1`
    /// to `0.9`, the law there `0` to `0.16` and back, its break at the middle.
    #[test]
    fn a_law_above_the_wall_in_its_middle_is_one_stretch_zero_at_its_cuts() {
        let pieces = [line(0.0, 0.5, -0.04, 0.16), line(0.5, 1.0, 0.16, -0.04)];
        let s = stretches(&pieces, true, Measure::Radius, LawRound::RollingBall, v0()).unwrap();
        assert_eq!(s.len(), 1);
        assert!(
            (s[0].from - 0.1).abs() < 1e-15 && (s[0].to - 0.9).abs() < 1e-15,
            "{s:?}"
        );
        let law = &s[0].law;
        assert_eq!(law.pieces(), 2);
        assert_eq!(law.values(0), &[0.0, 0.16]);
        assert_eq!(law.values(1), &[0.16, 0.0]);
        assert!((law.breaks()[1] - 0.5).abs() < 1e-15);
    }

    /// The law `0.28, 0.08, 0.28` less `0.12` on a closed edge: one stretch through the law's
    /// start, from share `0.6` round to `1.4`.
    #[test]
    fn a_stretch_through_a_closed_edges_start_is_one() {
        let pieces = [line(0.0, 0.5, 0.16, -0.04), line(0.5, 1.0, -0.04, 0.16)];
        let s = stretches(&pieces, true, Measure::Radius, LawRound::RollingBall, v0()).unwrap();
        assert_eq!(s.len(), 1);
        assert!((s[0].from - 0.6).abs() < 1e-15, "{s:?}");
        assert!((s[0].to - 1.4).abs() < 1e-15, "{s:?}");
        assert_eq!(s[0].law.values(0), &[0.0, 0.16]);
        assert_eq!(s[0].law.values(1), &[0.16, 0.0]);
        // an open edge keeps the two apart
        let s = stretches(&pieces, false, Measure::Radius, LawRound::RollingBall, v0()).unwrap();
        assert_eq!(s.len(), 2);
    }

    /// A law nowhere above zero has no stretch; one above zero all along is its own law.
    #[test]
    fn a_law_under_the_wall_has_no_stretch_and_one_above_is_whole() {
        let under = [line(0.0, 1.0, -0.06, -0.02)];
        let s = stretches(&under, true, Measure::Radius, LawRound::RollingBall, v0()).unwrap();
        assert!(s.is_empty());
        let above = [line(0.0, 0.5, 0.02, 0.16), line(0.5, 1.0, 0.16, 0.02)];
        let s = stretches(&above, true, Measure::Radius, LawRound::RollingBall, v0()).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].from, s[0].to), (0.0, 1.0));
        assert_eq!(s[0].law.values(0), &[0.02, 0.16]);
    }

    /// A cubic's root found to the last bit, its cut piece's values its own.
    #[test]
    fn a_cubics_root_is_bisected_and_its_pieces_cut_there() {
        // three sign changes in the control values, one root of the polynomial, at the
        // first split
        let cube = [-1.0, 1.0, -1.0, 1.0];
        let mut out = Vec::new();
        roots(&cube, 0.0, 1.0, &mut out);
        for &t in &out {
            assert!(eval(&cube, t).abs() < 1e-12, "{t}");
        }
        assert_eq!(out, [0.5]);
        // and one off the splits
        let skew = [-1.0, 2.0, -1.0, 1.0];
        let mut out = Vec::new();
        roots(&skew, 0.0, 1.0, &mut out);
        assert_eq!(out.len(), 1);
        assert!(eval(&skew, out[0]).abs() < 1e-12, "{out:?}");
        let (l, r) = split(&cube, 0.3);
        for s in [0.0, 0.2, 0.5, 1.0] {
            assert!((eval(&l, s) - eval(&cube, 0.3 * s)).abs() < 1e-15);
            assert!((eval(&r, s) - eval(&cube, 0.3 + 0.7 * s)).abs() < 1e-15);
        }
        let m = sub(&cube, 0.25, 0.75);
        assert!((eval(&m, 0.5) - eval(&cube, 0.5)).abs() < 1e-15);
    }
}
