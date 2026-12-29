// Written for solidcorex. Apache-2.0.
//! A rectangular flat with a round on each of its four sides, two opposite ones of which meet
//! in its middle (issue 1483): a block's top rounded by exactly half its narrower side.
//!
//! **The case.** The two rounds touch along the flat's middle line and leave nothing of it. The
//! body is there: over an oblong flat the two are one half cylinder, over a square one all four
//! meet in one point. A joint build has no flat left to end its corners' rails on (the oblong was
//! refused as [`InsertError::CornerSolve`](crate::InsertError::CornerSolve), the square as too
//! large, its deepest point taken, [`taken_whole`](crate::taken_whole)).
//!
//! **Read** ([`found`]) from the flat's edges and the planes beside it, before anything is built:
//! one plane face with one loop of four asked straight edges, circular rounds of one radius, each
//! opposite two a pair rule B ties (`ties`: parallel, side by side over their whole length, convex,
//! their other faces parallel). The rounds of one pair, or of both, meet: the strip they leave is
//! nothing to within the resolution, and the other pair's do not cross. At each corner three edges
//! meet and only the flat's two are asked, so its two rounds end in a mitre; with the third asked
//! too a ball fills the corner, which is another body.
//!
//! **Built** as rule B builds two bands that cross, `A ∩ B`: the pair that meets is blended as any
//! ask is, a full round, and each of the other two is rounded alone and intersected with it. In a
//! corner where two convex rounds end in a mitre that is the round itself.
//!
//! Where the caller chose how one of the flat's corners closes (a setback, a corner style, a swept
//! turn), it need not be the mitre, and the blend answers as before.
//!
//! Smooth (Gⁿ) rounds are not taken: the intersection does not read their nets on both sides. Nor
//! are chamfers: their four planes over a square flat meet in a pyramid's tip, which stays refused
//! as too large (the pin's #2401).

use scx_brep::{Brep, EdgeId, EdgeShape, FaceId, VertexId};
use scx_num::vector3d::Vec3;
use scx_surface::Surface;
use scx_surface::blend::Section;

use crate::corner::{BlendOptions, CornerChoice, TurnChoice};
use crate::flat_corner::half_turn_tan;
use crate::runout::outward;
use crate::{BlendAsk, Size};

/// The two opposite asked edges of a flat whose rounds meet in its middle, and the two others.
pub(crate) struct FullTop {
    /// The flat.
    pub flat: FaceId,
    /// The pair whose rounds meet: blended first.
    pub meet: [EdgeId; 2],
    /// The other pair, whose rounds are carried.
    pub ends: [EdgeId; 2],
}

/// The flats of `body` that `asks` round on all four sides to their middle line (module docs),
/// but for whether each pair ties, which the caller reads. `tol` is the resolution's.
pub(crate) fn found(body: &Brep, asks: &[BlendAsk], opts: &BlendOptions, tol: f64) -> Vec<FullTop> {
    let mut flats: Vec<FaceId> = asks
        .iter()
        .filter(|a| matches!(a.size, Size::Radius(_)))
        .flat_map(|a| &a.edges)
        .filter_map(|&e| body.edge(e))
        .flat_map(|e| e.fins().map(|f| f.face).collect::<Vec<_>>())
        .collect();
    flats.sort_unstable();
    flats.dedup();
    let read = |&f: &FaceId| full_top(body, asks, f, tol);
    let mitred = |t: &FullTop| t.meet.iter().chain(&t.ends).all(|&e| mitres(body, opts, e));
    flats.iter().filter_map(read).filter(mitred).collect()
}

/// Whether `opts` leave the corners at the ends of `e` to close as they do by default.
fn mitres(body: &Brep, opts: &BlendOptions, e: EdgeId) -> bool {
    let swept = |t: TurnChoice| t == TurnChoice::Swept;
    let own = |v: VertexId| opts.corner_style(v) == CornerChoice::Auto;
    !swept(opts.turn)
        && !opts.edge_turns.iter().any(|t| t.edge == e && swept(t.turn))
        && !opts.setbacks.iter().any(|s| s.edge == e)
        && body.edge(e).is_some_and(|x| x.ends().into_iter().all(own))
}

/// The radius of the circular round asked on `e`, if one is.
fn round_on(asks: &[BlendAsk], e: EdgeId) -> Option<f64> {
    let a = asks.iter().find(|a| a.edges.contains(&e))?;
    match (&a.size, a.section) {
        (Size::Radius(r), Section::Circle) => Some(r.mm()),
        _ => None,
    }
}

fn full_top(body: &Brep, asks: &[BlendAsk], flat: FaceId, tol: f64) -> Option<FullTop> {
    let face = body.face(flat)?;
    if !matches!(face.surface(), Surface::Plane(_)) {
        return None;
    }
    let mut loops = face.loops();
    let (l, None) = (loops.next()?, loops.next()) else {
        return None;
    };
    let mut edges = [EdgeId::from_raw(0); 4];
    let mut uses = l.uses();
    for e in &mut edges {
        *e = uses.next()?.edge().id();
    }
    if uses.next().is_some() {
        return None;
    }
    let [e0, e1, e2, e3] = edges;
    let r = round_on(asks, e0)?;
    for e in edges {
        if (round_on(asks, e)? - r).abs() > tol {
            return None;
        }
        // the corner's third edge is not asked
        for v in body.edge(e)?.ends() {
            let at: Vec<EdgeId> = body.vertex(v)?.edges().map(scx_brep::Edge::id).collect();
            let asked = |x: &&EdgeId| asks.iter().any(|a| a.edges.contains(*x));
            if at.len() != 3 || at.iter().filter(asked).count() != 2 {
                return None;
            }
        }
    }
    let first = strip(body, flat, [e0, e2], r)?;
    let second = strip(body, flat, [e1, e3], r)?;
    let (meet, ends, left, other) = if first <= second {
        ([e0, e2], [e1, e3], first, second)
    } else {
        ([e1, e3], [e0, e2], second, first)
    };
    (left.abs() <= tol && other >= -tol).then_some(FullTop { flat, meet, ends })
}

/// What rounds of `r` on the opposite edges `pair` leave between them of the plane `flat`: below
/// 0 where they cross.
fn strip(body: &Brep, flat: FaceId, pair: [EdgeId; 2], r: f64) -> Option<f64> {
    let n = outward(body, flat)?;
    let [a, b] = pair;
    let mut reach = 0.0;
    for e in pair {
        let beside = body.edge(e)?.fins().map(|f| f.face).find(|&g| g != flat)?;
        reach += r * half_turn_tan(n, outward(body, beside)?);
    }
    let (a, b) = (body.edge(a)?, body.edge(b)?);
    let EdgeShape::Curve { curve, interval } = a.shape() else {
        return None;
    };
    let [p, q] = [interval.min(), interval.max()].map(|t| curve.point(t));
    let along = Vec3::from((q - p).normalized()?);
    let across = b.start().point() - p;
    Some((across - along * across.dot(along)).length() - reach)
}
