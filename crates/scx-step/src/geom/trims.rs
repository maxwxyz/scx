// Written for solidcorex. Apache-2.0.
//! Which way an edge runs along the curve made of its file's ([`run`], row PF9324). An edge is
//! bounded by its vertices and [`super::curve`] makes the basis of a `TRIMMED_CURVE`, but a
//! trimmed curve whose `sense_agreement` is false runs against its basis, and `same_sense` is
//! said of the trimmed curve (ISO 10303-42): on a closed basis the two senses together say which
//! of the two arcs between the vertices the edge is. The trims say it a second time.

use scx_curve::Curve;
use scx_num::budget::{Budget, Stop};
use scx_num::domain::ParamDomain;
use scx_num::vector3d::Point3;
use scx_p21::part42::geom::{self, Trim, TrimPreference};

use super::point;

/// How an edge runs along the curve made of the one its file gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    /// Whether from its start to its end it runs the way of the curve that is made.
    pub same: bool,
    /// Where its senses and its trims disagree.
    pub disagree: Option<Disagree>,
}

/// The arc between an edge's vertices that its two senses name is not on the piece its curve's
/// trims cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Disagree {
    /// Whether the edge is the other arc.
    pub other: bool,
}

/// Whether `c` runs as the curve [`super::curve`] makes of it: each `TRIMMED_CURVE` against its
/// basis turns it.
pub(crate) fn runs_as_made(mut c: &geom::Curve) -> bool {
    let mut same = true;
    loop {
        c = match c {
            geom::Curve::SurfaceCurve { curve_3d, .. } => curve_3d,
            geom::Curve::Trimmed { basis, sense, .. } => {
                same ^= !sense;
                basis
            }
            geom::Curve::Replica { parent, .. } => parent,
            _ => return same,
        };
    }
}

/// How the edge from `ends[0]` to `ends[1]` with this `same_sense` on `c` runs along `made`,
/// what [`super::edge_curve`] makes of `c`; `near` (mm) is how close the ends of a closed curve
/// are.
///
/// The senses decide. Where the trims cut the other arc, one of the two is written wrong, and
/// the file does not say which: on a curve against its basis the trims are believed (a
/// `same_sense` said of the basis gives that), on one along it the senses. Either is the arc
/// `same_sense` names on the basis.
pub(crate) fn run(
    c: &geom::Curve,
    made: &Curve,
    ends: [Point3; 2],
    same_sense: bool,
    near: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Run {
    let turned = !runs_as_made(c);
    let same = same_sense != turned;
    let agreed = Run {
        same,
        disagree: None,
    };
    if ends[0] == ends[1] {
        return agreed;
    }
    let mut on = On { made, budget, stop };
    let Some(cut) = on.cut(c, turned, near) else {
        return agreed;
    };
    let (Some(a), Some(b)) = (on.foot(ends[0]), on.foot(ends[1])) else {
        return agreed;
    };
    // The arc up the curve from the one vertex to the other, by the senses, and the rest.
    let (from, to) = if same { (a, b) } else { (b, a) };
    // The middle of each arc tells which the trims cut, with nothing to measure against: the two
    // are half a turn apart.
    if cut.holds_middle(from, to) {
        return agreed;
    }
    let other = turned && cut.holds_middle(to, from);
    Run {
        same: same != other,
        disagree: Some(Disagree { other }),
    }
}

/// A piece of a closed curve: from `from` up the parameter for `length`.
struct Cut {
    from: f64,
    length: f64,
    period: f64,
}

impl Cut {
    /// Whether the middle of the arc from `from` up to `to` is on the piece.
    fn holds_middle(&self, from: f64, to: f64) -> bool {
        let middle = from + 0.5 * (to - from).rem_euclid(self.period);
        (middle - self.from).rem_euclid(self.period) <= self.length
    }
}

/// The curve that is made, and what finding a point's parameter on it takes.
struct On<'a> {
    made: &'a Curve,
    budget: &'a mut Budget,
    stop: &'a Stop,
}

impl On<'_> {
    fn foot(&mut self, p: Point3) -> Option<f64> {
        let found = self.made.invert_within(p, None, self.budget, self.stop);
        found.ok().map(|i| i.foot().at)
    }

    /// The piece the outermost trims of `c` cut, `turned` where `c` runs down the curve that is
    /// made. `None` on a curve that does not close, whose ends alone say the piece, and where
    /// there is no trim or one is not read here (beyond a replica, say).
    fn cut(&mut self, mut c: &geom::Curve, turned: bool, near: f64) -> Option<Cut> {
        while let geom::Curve::SurfaceCurve { curve_3d, .. } = c {
            c = curve_3d;
        }
        let geom::Curve::Trimmed {
            basis,
            trim_1,
            trim_2,
            preference,
            ..
        } = c
        else {
            return None;
        };
        let domain = self.made.domain();
        let period = domain.period().or_else(|| match domain {
            ParamDomain::Bounded(over) => {
                let gap = self.made.point(over.min()) - self.made.point(over.max());
                (gap.length() <= near).then(|| over.length())
            }
            _ => None,
        })?;
        let first = self.end(basis, trim_1, *preference)?;
        let last = self.end(basis, trim_2, *preference)?;
        let (from, to) = if turned { (last, first) } else { (first, last) };
        let length = (to - from).rem_euclid(period);
        Some(Cut {
            from,
            // From a point round to it is the whole turn.
            length: if length > 0.0 { length } else { period },
            period,
        })
    }

    /// Where on the curve that is made a trim of `basis` is: its number where that is all there
    /// is or what the file prefers, else its point.
    fn end(&mut self, basis: &geom::Curve, trims: &[Trim], by: TrimPreference) -> Option<f64> {
        let number = trims.iter().find_map(|t| match t {
            Trim::Parameter(t) => Some(*t),
            Trim::Point(_) => None,
        });
        let at = trims.iter().find_map(|t| match t {
            Trim::Point(p) => Some(point(*p)),
            Trim::Parameter(_) => None,
        });
        match (number, at) {
            (Some(t), None) => self.parameter(basis, t),
            (Some(t), _) if by == TrimPreference::Parameter => self.parameter(basis, t),
            (_, Some(p)) => self.foot(p),
            (None, None) => None,
        }
    }

    /// Where on the curve that is made the parameter `t` of `c` is. A trimmed curve counts from
    /// its first trim on, the way it runs.
    fn parameter(&mut self, c: &geom::Curve, t: f64) -> Option<f64> {
        match c {
            geom::Curve::Circle { .. }
            | geom::Curve::Ellipse { .. }
            | geom::Curve::BSpline(_)
            | geom::Curve::Polyline(_) => Some(t),
            geom::Curve::SurfaceCurve { curve_3d, .. } => self.parameter(curve_3d, t),
            geom::Curve::Trimmed {
                basis,
                trim_1,
                preference,
                ..
            } => {
                let first = self.end(basis, trim_1, *preference)?;
                Some(if runs_as_made(c) {
                    first + t
                } else {
                    first - t
                })
            }
            _ => None,
        }
        .filter(|t| t.is_finite())
    }
}
