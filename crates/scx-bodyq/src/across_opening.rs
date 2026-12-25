// Written for solidcorex. Apache-2.0.
//! [`edges_across_openings`]: at each end of an edge, the piece the same edge goes on in past
//! an opening that splits it (a hole through a box's edge), or why there is none. It is the
//! question a tangent chain for rounds and chamfers asks where [`tangent_edge_chain`] stops:
//! the two pieces share no vertex. A read; nothing in the kernel follows it by itself (a blend
//! takes the picked edges only, row PF7443).
//!
//! **One edge.** The next piece is the first edge met going on along the picked edge's own
//! line or circle, and it is crossed to only when all of these hold:
//!
//! 1. it lies on that line or circle within the coincidence, between the same two surfaces,
//!    with the same side out on each and the same solid behind them. A surface split into
//!    several faces is still one surface;
//! 2. it is convex where the picked edge is convex, and concave where that is concave;
//! 3. the wall at the picked edge's end and the wall at the next piece's end are one surface,
//!    and its faces join the two ends (a seam in it changes nothing). A slot's or a notch's two
//!    flats are two walls; so are a countersink's cone and its barrel. The ends of a round wall
//!    may also be joined by the hole's other faces about the same axis, its barrel, its ledges
//!    or its floor: a countersink too shallow for its flanks to meet is crossed as a deeper one
//!    is. A flat milled on a round rim is one wall that joins the rim's two ends: it is crossed;
//! 4. nothing of the body comes to the line or circle between the two ends, and the middle of
//!    that stretch is outside the material. So no other edge lies between.
//!
//! Where a proof does not settle, the answer is [`NotAcross::Unsure`], never a crossing.
//!
//! **Both ways alike.** Each of the four reads the two pieces and the stretch between them, not
//! which was picked: where an edge answers with a next piece, that piece answers with the edge at
//! the end entered, over the same length (to rounding), and an opening not crossed from one side
//! is not crossed from the other.
//!
//! **No opening** ([`PastEnd::NoOpening`]) is an end past which no piece of the same edge lies:
//! nothing on its line or circle, only edges between other surfaces (an aligned edge of another
//! flange), or an edge that goes on from the very same place (a shared vertex, which is
//! [`tangent_edge_chain`]'s to walk).
//!
//! **A smooth edge is neither asked about nor answered with**, and nor is one of the other
//! convexity.
//!
//! **A closed rim** with one opening is one edge whose two ends face each other: the next piece
//! is the edge itself. A caller that walks on stops at an edge it already has.
//!
//! **Cost.** The body's open lines and circles are read once for the whole list. An edge listed
//! again costs nothing more. An end with no matching piece past it costs a comparison with each
//! line and circle; the wall and the stretch between are read only where there is one.
//!
//! [`tangent_edge_chain`]: crate::tangent_edge_chain

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, Edge, EdgeId, EdgeShape, Face, FaceId, FaceSide, RegionId, VertexId};
use scx_curve::{Circle, Curve, Line};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Owed;
use scx_num::extent1d::Extent1d;
use scx_num::extent3d::Extent3d;
use scx_num::fmath;
use scx_num::frame::Sense;
use scx_num::units::{Accuracy, Length, coincident};
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::datum::{Analytic, analytic_of};
use scx_surface::{Aim, Short, Surface, same_surface};

use crate::classify::{PointClass, classify_point};
use crate::contact::{ContactError, curve_contact};
use crate::error::{BodyqError, BodyqRefusal};
use crate::face_pair::material_sense;
use crate::face_surface::face_surface;
use crate::joint::{Convexity, convex_at};
use crate::one_surface::face_covers;
use crate::reads::outward_normal_near;
use crate::seam::one_side_out;
use crate::tangent::{Tangency, tangent_all_along};

const UNIT: u64 = 1;

/// How far in from an end of the gap, in coincidences, the faces that meet it there (the wall
/// and the carrying faces) are first asked to stand clear of it: they touch it at the end itself,
/// and a wall at a thousandth of a radian to the edge is a coincidence off it there.
const FROM_END: f64 = 1e3;

/// The caller's budget and stop, and the surfaces read so far.
struct Reads<'r> {
    budget: &'r mut Budget,
    stop: &'r Stop,
    /// The analytic surface each spline face asked about is proved to be, if one.
    forms: BTreeMap<FaceId, Option<Surface>>,
}

impl Reads<'_> {
    /// `f`'s surface: for a spline face the analytic one it is proved to be within the
    /// resolution, the same way out ([`FaceSurface::recognized`]), if there is one.
    ///
    /// [`FaceSurface::recognized`]: crate::FaceSurface::recognized
    fn form(&mut self, body: &Brep, f: Face<'_>) -> Result<Surface, BodyqError> {
        let own = f.surface();
        if !matches!(own, Surface::Nurbs(_)) {
            return Ok(own.clone());
        }
        if !self.forms.contains_key(&f.id()) {
            let acc = body.resolution().zone_accuracy();
            let known = match face_surface(body, f.id())?.recognized(acc, self.budget, self.stop) {
                Ok(r) => r.filter(|r| r.owed.is_empty()).map(|r| r.surface),
                Err(BodyqError::Unsupported(_)) => None,
                Err(e) => return Err(e),
            };
            self.forms.insert(f.id(), known);
        }
        let known = self.forms.get(&f.id()).cloned().flatten();
        Ok(known.unwrap_or_else(|| own.clone()))
    }
}

/// What lies past each end of an edge ([`edges_across_openings`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeOpenings {
    /// The edge asked about.
    pub edge: EdgeId,
    /// Its start and its end, or why it has no ends to ask about.
    pub ends: Result<[EndOpening; 2], NoOpenEnds>,
}

/// What lies past one end of an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndOpening {
    /// The end.
    pub at: VertexId,
    /// What lies past it.
    pub past: PastEnd,
}

/// What lies past an end of an edge, along its own line or circle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PastEnd {
    /// No piece of the same edge past an opening (the module docs).
    NoOpening,
    /// An opening with a piece of the same edge past it, not to be crossed.
    NotCrossed {
        /// The opening's length along the missing stretch of the edge: on a circle, along the
        /// arc.
        length: Length,
        /// Why not.
        why: NotAcross,
    },
    /// The piece the edge goes on in.
    Next {
        /// The piece.
        edge: EdgeId,
        /// Its end at the opening.
        enters: VertexId,
        /// Its other end, where a walk goes on.
        leaves: VertexId,
        /// The opening's length along the missing stretch of the edge: on a circle, along the
        /// arc.
        length: Length,
        /// Which way the one wall at both ends bends: what tells a hole in the edge from the part's
        /// own outline.
        wall: OpeningWall,
        /// The proof still owed, where a wall or a carrying surface is split into faces on two
        /// free-form spline surfaces that were only sampled as one; `None` when nothing was
        /// sampled.
        owed: Option<Owed>,
    },
}

/// Which way the wall at both ends of an opening bends: what tells a hole in the edge from the
/// part's own outline. (Whether the opening's rim closes does not: a hole through an edge leaves
/// both faces open at the edge, as a flat does.)
///
/// It is read on the straight line from one end to the other, for any kind of surface, so a
/// spline copy of a bore answers as the bore: nothing is said of the wall's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpeningWall {
    /// The line runs outside the material from the wall at both ends: a bore, a countersink, a
    /// round or ball-shaped bite. Every opening in a straight edge is one.
    Hollow,
    /// The wall is flat (within the resolution) and the line lies in it: a flat on a round rim.
    Flat,
    /// The line runs into the material from the wall at both ends: a round side that cuts a rim
    /// short.
    Bulged,
    /// None of these: a wall that bends one way at one end and another at the other, or too
    /// little to tell.
    Other,
}

/// Why an opening is not crossed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NotAcross {
    /// The two ends lie on different walls: a slot, a notch, two holes run together, a cone and
    /// its barrel.
    TwoWalls,
    /// The two ends lie on one surface whose faces do not join them.
    WallNotJoined,
    /// Something of the body stands in the opening on the edge's line or circle.
    Blocked,
    /// The piece past the opening is concave where this one is convex, or the reverse.
    OtherConvexity,
    /// A proof did not settle.
    Unsure,
}

/// Why an edge has no ends to ask about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoOpenEnds {
    /// The body has no such edge.
    NoSuchEdge,
    /// A closed edge.
    Closed,
    /// An edge that is not between two different faces.
    NotTwoFaces,
    /// A smooth edge: its faces meet within the angle all along it.
    Smooth,
    /// Its curve is neither a line nor a circle.
    NotLineOrCircle,
    /// Whether it is smooth is not settled, or a face of it has not one solid side.
    Unsure,
}

/// The line or circle an edge lies on, in the edge's own parameter.
#[derive(Clone, Copy)]
enum Carrier<'a> {
    Line(&'a Line),
    Circle(&'a Circle),
}

impl<'a> Carrier<'a> {
    const fn of(curve: &'a Curve) -> Option<Self> {
        match curve {
            Curve::Line(l) => Some(Self::Line(l)),
            Curve::Circle(c) => Some(Self::Circle(c)),
            _ => None,
        }
    }

    /// Length per unit of parameter.
    fn speed(self) -> f64 {
        match self {
            Self::Line(l) => l.direction().length(),
            Self::Circle(c) => c.radius().mm(),
        }
    }

    /// The parameter of the point nearest `p` (a circle's within one turn).
    fn param(self, p: Point3) -> f64 {
        match self {
            Self::Line(l) => {
                let d = l.direction();
                (p - l.origin()).dot(d) / d.dot(d)
            }
            Self::Circle(c) => {
                let f = c.frame();
                let v = p - f.origin();
                fmath::atan2(
                    v.dot(f.y().as_vec()) * c.sense().sign(),
                    v.dot(f.x().as_vec()),
                )
            }
        }
    }

    /// How far `p` stands off a line; nothing for a circle, whose records are compared.
    fn off(self, p: Point3) -> f64 {
        match self {
            Self::Line(l) => {
                let d = l.direction();
                (p - l.origin()).cross(d).length() / d.length()
            }
            Self::Circle(_) => 0.0,
        }
    }
}

/// An open edge on a line or a circle.
struct Piece<'a> {
    edge: Edge<'a>,
    carrier: Carrier<'a>,
    points: [Point3; 2],
    acc: Accuracy,
}

impl Piece<'_> {
    /// Whether `other` lies on this one's line or circle within `tol`, read alike from either:
    /// `Some(true)` when it runs the same way, `Some(false)` the other way.
    fn runs_with(&self, other: &Self, tol: f64) -> Option<bool> {
        match (self.carrier, other.carrier) {
            (Carrier::Line(a), Carrier::Line(b)) => {
                let on = |c: Carrier<'_>, ps: &[Point3; 2]| ps.iter().all(|&p| c.off(p) <= tol);
                (on(self.carrier, &other.points) && on(other.carrier, &self.points))
                    .then(|| a.direction().dot(b.direction()) > 0.0)
            }
            (Carrier::Circle(a), Carrier::Circle(b)) => {
                let (za, zb) = (a.frame().z().as_vec(), b.frame().z().as_vec());
                let (ra, rb) = (a.radius().mm(), b.radius().mm());
                let apart = (b.frame().origin() - a.frame().origin()).length()
                    + (ra - rb).abs()
                    + za.cross(zb).length() * ra.max(rb);
                (apart <= tol).then(|| za.dot(zb) * a.sense().sign() * b.sense().sign() > 0.0)
            }
            _ => None,
        }
    }
}

/// The body's open edges on lines and circles, by id.
fn pieces<'a>(
    body: &'a Brep,
    at: &mut Reads<'_>,
) -> Result<BTreeMap<EdgeId, Piece<'a>>, BodyqError> {
    let mut out = BTreeMap::new();
    for edge in body.edges() {
        at.stop.check()?;
        at.budget.charge(UNIT)?;
        let [a, b] = edge.ends();
        if a == b {
            continue;
        }
        if let EdgeShape::Curve { curve, .. } = edge.shape()
            && let Some(carrier) = Carrier::of(curve)
        {
            let piece = Piece {
                edge,
                carrier,
                points: [edge.start().point(), edge.end().point()],
                acc: edge.accuracy().map_or(Accuracy::ZERO, |r| r.acc),
            };
            out.insert(edge.id(), piece);
        }
    }
    Ok(out)
}

/// The two faces of an edge as someone going along it, standing outside the material, has them:
/// the one on the left, then the one on the right.
#[derive(Clone, Copy)]
struct Sides<'a>([Face<'a>; 2]);

impl<'a> Sides<'a> {
    /// The sides of `edge` along its own direction; `None` unless it has two different faces,
    /// each with material on one side, one on each hand.
    fn of(body: &'a Brep, edge: Edge<'a>) -> Option<Self> {
        let mut fins = edge.fins();
        let (Some(a), Some(b), None) = (fins.next(), fins.next(), fins.next()) else {
            return None;
        };
        if a.face == b.face {
            return None;
        }
        let (fa, fb) = (body.face(a.face)?, body.face(b.face)?);
        // a face lies left of its loop seen from its natural normal's side
        let left = |f: Face<'_>, s: Sense| Some(material_sense(f)? * s.sign() > 0.0);
        match (left(fa, a.sense)?, left(fb, b.sense)?) {
            (true, false) => Some(Self([fa, fb])),
            (false, true) => Some(Self([fb, fa])),
            _ => None,
        }
    }

    /// The sides seen going the other way.
    const fn turned(self) -> Self {
        let Self([l, r]) = self;
        Self([r, l])
    }
}

/// The solid behind `f`; `None` unless exactly one side of it is solid.
fn solid_of(f: Face<'_>) -> Option<RegionId> {
    let [front, back] = [FaceSide::Front, FaceSide::Back].map(|s| f.shell(s).region());
    match (front.is_solid(), back.is_solid()) {
        (true, false) => Some(front.id()),
        (false, true) => Some(back.id()),
        _ => None,
    }
}

/// Whether two faces lie on one surface, the same side of it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Same {
    No,
    Yes,
    Sampled,
}

/// Whether `a` and `b` lie on one surface with the same side out: the same face, two analytic
/// records of one surface over both faces ([`Reads::form`]), or, where a free-form spline face is
/// one of them, faces that cover each other by the drop grid ([`face_covers`]), which is sampled.
fn same_side(body: &Brep, [a, b]: [Face<'_>; 2], at: &mut Reads<'_>) -> Result<Same, BodyqError> {
    let yes = |same: bool| Ok(if same { Same::Yes } else { Same::No });
    if a.id() == b.id() {
        return yes(true);
    }
    at.budget.charge(UNIT)?;
    let (Some(ma), Some(mb)) = (material_sense(a), material_sense(b)) else {
        return yes(false);
    };
    let alike = ma * mb > 0.0;
    if a.surface() == b.surface() {
        return yes(alike);
    }
    let (sa, sb) = (at.form(body, a)?, at.form(body, b)?);
    let (Some(ba), Some(bb)) = (a.bounding_box(), b.bounding_box()) else {
        return yes(false);
    };
    if same_surface(&sa, &sb, &ba.union(bb), body.resolution()) {
        return yes(one_side_out(body, [(&sa, ma), (&sb, mb)]));
    }
    // the grid finds the natural normals agreeing, so the same side out is the same material side
    let free = matches!(sa, Surface::Nurbs(_)) || matches!(sb, Surface::Nurbs(_));
    if !free || !alike {
        return yes(false);
    }
    let approx = body.resolution().approx().mm();
    let covers = |a: Face<'_>, b: Face<'_>, at: &mut Reads<'_>| {
        face_covers(body, a.id(), b.surface(), approx, at.budget, at.stop).map(|r| r.is_ok())
    };
    let covered = covers(a, b, at)? && covers(b, a, at)?;
    Ok(if covered { Same::Sampled } else { Same::No })
}

/// The next piece past an end, before it is asked whether the opening is crossed.
struct Ahead<'a, 'p> {
    piece: &'p Piece<'a>,
    /// Its ends: where it is entered, where it is left.
    ends: [VertexId; 2],
    /// The opening's length in the picked edge's parameter.
    gap: f64,
    /// What its sides are to the picked edge's.
    sides: Match,
    tol: f64,
}

/// How a piece's two sides lie on the picked edge's two surfaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Match {
    /// Each on its own.
    Same { sampled: bool },
    /// The two changed over: the same surfaces with the material in the other corner.
    Crossed,
}

/// The walk along one edge.
struct Walk<'a, 'q> {
    body: &'a Brep,
    pieces: &'q BTreeMap<EdgeId, Piece<'a>>,
    picked: &'q Piece<'a>,
    curve: &'a Curve,
    interval: Extent1d,
    sides: Sides<'a>,
    solid: RegionId,
    smooth: f64,
}

/// What lies past each end of each of `edges`, one answer an entry in the order given (the
/// module docs). `smooth` (radians, in `(0, pi / 2)`) is the caller's angle within which an
/// edge's faces are tangent, as [`ChainAngles::smooth`](crate::ChainAngles::smooth).
///
/// An edge that cannot be asked about is answered by name in [`EdgeOpenings::ends`], and the
/// others still are.
///
/// # Errors
///
/// [`BodyqRefusal::Tolerance`] for a smooth angle out of range. [`BodyqError::Exhausted`] when
/// `budget` runs out and [`BodyqError::Cancelled`] by `stop`, for the whole list: no answer is
/// given in part.
pub fn edges_across_openings(
    body: &Brep,
    edges: &[EdgeId],
    smooth: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<EdgeOpenings>, BodyqError> {
    if !(smooth > 0.0 && smooth < core::f64::consts::FRAC_PI_2) {
        return Err(BodyqError::Refused(BodyqRefusal::Tolerance));
    }
    let at = &mut Reads {
        budget,
        stop,
        forms: BTreeMap::new(),
    };
    let pieces = pieces(body, at)?;
    let mut known: BTreeMap<EdgeId, EdgeOpenings> = BTreeMap::new();
    let mut out = Vec::with_capacity(edges.len());
    for &edge in edges {
        let answer = if let Some(&a) = known.get(&edge) {
            a
        } else {
            let ends = match walk(body, &pieces, edge, smooth, at)? {
                Ok(w) => Ok(w.ends(at)?),
                Err(why) => Err(why),
            };
            let a = EdgeOpenings { edge, ends };
            known.insert(edge, a);
            a
        };
        out.push(answer);
    }
    Ok(out)
}

/// The walk along `id`, or why there is none.
fn walk<'a, 'q>(
    body: &'a Brep,
    pieces: &'q BTreeMap<EdgeId, Piece<'a>>,
    id: EdgeId,
    smooth: f64,
    at: &mut Reads<'_>,
) -> Result<Result<Walk<'a, 'q>, NoOpenEnds>, BodyqError> {
    let Some(edge) = body.edge(id) else {
        return Ok(Err(NoOpenEnds::NoSuchEdge));
    };
    let EdgeShape::Curve { curve, interval } = edge.shape() else {
        return Ok(Err(NoOpenEnds::NotLineOrCircle));
    };
    let distinct: BTreeSet<FaceId> = edge.fins().map(|f| f.face).collect();
    if edge.fins().len() != 2 || distinct.len() != 2 {
        return Ok(Err(NoOpenEnds::NotTwoFaces));
    }
    let [a, b] = edge.ends();
    if a == b {
        return Ok(Err(NoOpenEnds::Closed));
    }
    let Some(picked) = pieces.get(&id) else {
        return Ok(Err(NoOpenEnds::NotLineOrCircle));
    };
    match smoothness(body, id, smooth, at)? {
        Some(false) => {}
        Some(true) => return Ok(Err(NoOpenEnds::Smooth)),
        None => return Ok(Err(NoOpenEnds::Unsure)),
    }
    let Some(sides) = Sides::of(body, edge) else {
        return Ok(Err(NoOpenEnds::Unsure));
    };
    let Sides([left, _]) = sides;
    let Some(solid) = solid_of(left) else {
        return Ok(Err(NoOpenEnds::Unsure));
    };
    Ok(Ok(Walk {
        body,
        pieces,
        picked,
        curve,
        interval: *interval,
        sides,
        solid,
        smooth,
    }))
}

/// Whether `edge` is smooth; `None` where it is not settled or not read.
fn smoothness(
    body: &Brep,
    edge: EdgeId,
    smooth: f64,
    at: &mut Reads<'_>,
) -> Result<Option<bool>, BodyqError> {
    match tangent_all_along(body, edge, smooth, at.budget, at.stop) {
        Ok(Tangency::Tangent { .. }) => Ok(Some(true)),
        Ok(Tangency::NotTangent { .. }) => Ok(Some(false)),
        Ok(Tangency::Undecided { .. }) | Err(BodyqError::Unsupported(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A box holding `curve` over `[lo, hi]`.
fn curve_box(curve: &Curve, lo: f64, hi: f64) -> Option<Extent3d> {
    let over = curve.enclose_over(lo, hi);
    Extent3d::hull([
        Point3::new(over.x.lo, over.y.lo, over.z.lo),
        Point3::new(over.x.hi, over.y.hi, over.z.hi),
    ])
}

/// Whether `edge` may come to `bx`: its box, grown by its accuracy, meets it.
fn beside(edge: Edge<'_>, bx: Extent3d) -> bool {
    let EdgeShape::Curve { curve, interval } = edge.shape() else {
        return true;
    };
    let acc = edge.accuracy().map_or(0.0, |r| r.acc.length().mm());
    curve_box(curve, interval.min(), interval.max())
        .and_then(|b| b.expanded(acc))
        .is_none_or(|b| !b.are_disjoint(&bx, 0.0))
}

/// The faces round `v`.
fn faces_at(body: &Brep, v: VertexId) -> BTreeSet<FaceId> {
    let Some(vertex) = body.vertex(v) else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::new();
    for e in vertex.edges() {
        out.extend(e.fins().map(|f| f.face));
    }
    out
}

impl<'a> Walk<'a, '_> {
    /// What lies past the edge's start and past its end.
    fn ends(&self, at: &mut Reads<'_>) -> Result<[EndOpening; 2], BodyqError> {
        let [a, b] = self.picked.edge.ends();
        Ok([
            EndOpening {
                at: a,
                past: self.past(false, at)?,
            },
            EndOpening {
                at: b,
                past: self.past(true, at)?,
            },
        ])
    }

    /// What lies past the start of the edge, or past its end where `at_end`.
    fn past(&self, at_end: bool, at: &mut Reads<'_>) -> Result<PastEnd, BodyqError> {
        let Some(next) = self.ahead(at_end, at)? else {
            return Ok(PastEnd::NoOpening);
        };
        let length = Length::from_mm(next.gap * self.picked.carrier.speed());
        let [enters, leaves] = next.ends;
        Ok(match self.crossed(&next, at_end, at)? {
            Ok((wall, owed)) => PastEnd::Next {
                edge: next.piece.edge.id(),
                enters,
                leaves,
                length,
                wall,
                owed,
            },
            Err(why) => PastEnd::NotCrossed { length, why },
        })
    }

    /// The nearest piece past the end between the same two surfaces of the same solid; `None`
    /// also where any edge of the line or circle goes on from the end itself.
    fn ahead(&self, at_end: bool, at: &mut Reads<'_>) -> Result<Option<Ahead<'a, '_>>, BodyqError> {
        let c = self.picked.carrier;
        let round = matches!(c, Carrier::Circle(_));
        let (from, way) = if at_end {
            (self.interval.max(), 1.0)
        } else {
            (self.interval.min(), -1.0)
        };
        let turn = core::f64::consts::TAU;
        let mut met = Vec::new();
        for p in self.pieces.values() {
            if !round && p.edge.id() == self.picked.edge.id() {
                continue;
            }
            let tol = coincident(self.body.resolution(), self.picked.acc, p.acc).mm();
            let Some(with) = self.picked.runs_with(p, tol) else {
                continue;
            };
            at.stop.check()?;
            at.budget.charge(UNIT)?;
            // it is entered at its start when it runs the way the walk goes
            let forward = with == at_end;
            let [s, e] = p.points;
            let mut gap = (c.param(if forward { s } else { e }) - from) * way;
            let near = tol / c.speed();
            if round {
                gap = gap.rem_euclid(turn);
                if turn - gap <= near {
                    gap = 0.0;
                }
            }
            if gap < -near {
                continue;
            }
            if gap <= near {
                return Ok(None);
            }
            met.push((gap, p, forward, tol));
        }
        met.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.edge.id().cmp(&b.1.edge.id())));
        for (gap, piece, forward, tol) in met {
            if let Some(sides) = self.matches(piece, forward == at_end, at)? {
                let [s, e] = piece.edge.ends();
                return Ok(Some(Ahead {
                    piece,
                    ends: if forward { [s, e] } else { [e, s] },
                    gap,
                    sides,
                    tol,
                }));
            }
        }
        Ok(None)
    }

    /// How `piece` lies between the picked edge's two surfaces on the same solid, if it does;
    /// `with` when it runs the way the picked edge does.
    fn matches(
        &self,
        piece: &Piece<'a>,
        with: bool,
        at: &mut Reads<'_>,
    ) -> Result<Option<Match>, BodyqError> {
        let Some(sides) = Sides::of(self.body, piece.edge) else {
            return Ok(None);
        };
        let Sides([l, r]) = if with { sides } else { sides.turned() };
        if solid_of(l) != Some(self.solid) {
            return Ok(None);
        }
        let Sides([a, b]) = self.sides;
        let mut both = |x: [Face<'_>; 2], y: [Face<'_>; 2]| -> Result<Option<bool>, BodyqError> {
            let first = same_side(self.body, x, at)?;
            if first == Same::No {
                return Ok(None);
            }
            let second = same_side(self.body, y, at)?;
            Ok((second != Same::No).then_some(first == Same::Sampled || second == Same::Sampled))
        };
        if let Some(sampled) = both([a, l], [b, r])? {
            return Ok(Some(Match::Same { sampled }));
        }
        Ok(both([a, r], [b, l])?.map(|_| Match::Crossed))
    }

    /// Whether the opening before `next` is crossed: how its wall bends and the proof still owed, or why not.
    fn crossed(
        &self,
        next: &Ahead<'a, '_>,
        at_end: bool,
        at: &mut Reads<'_>,
    ) -> Result<Result<(OpeningWall, Option<Owed>), NotAcross>, BodyqError> {
        let Match::Same { sampled } = next.sides else {
            return Ok(Err(NotAcross::OtherConvexity));
        };
        let [start, end] = self.picked.edge.ends();
        let from = if at_end { end } else { start };
        let [enters, _] = next.ends;
        let (own, id) = (self.picked.edge.id(), next.piece.edge.id());
        let turns =
            [(own, from), (id, enters)].map(|(e, v)| convex_at(self.body, e, v, self.smooth));
        match turns {
            [Ok(Convexity::Convex), Ok(Convexity::Convex)]
            | [Ok(Convexity::Concave), Ok(Convexity::Concave)] => {}
            [Ok(Convexity::Convex), Ok(Convexity::Concave)]
            | [Ok(Convexity::Concave), Ok(Convexity::Convex)] => {
                return Ok(Err(NotAcross::OtherConvexity));
            }
            _ => return Ok(Err(NotAcross::Unsure)),
        }
        if id != own && smoothness(self.body, id, self.smooth, at)? != Some(false) {
            return Ok(Err(NotAcross::Unsure));
        }
        let [lo, hi] = self.stretch(next.gap, at_end);
        let middle = self.curve.point(0.5 * (lo + hi));
        let wall = match self.wall([from, enters], middle, next.tol, at)? {
            Ok(w) => w,
            Err(why) => return Ok(Err(why)),
        };
        if let Err(why) = self.empty(next, [lo, hi], &wall.faces, at)? {
            return Ok(Err(why));
        }
        let owed = (sampled || wall.sampled).then_some(Owed::SurfaceCover);
        Ok(Ok((wall.shape, owed)))
    }

    /// The picked edge's parameters over the stretch of length `gap` past an end.
    const fn stretch(&self, gap: f64, at_end: bool) -> [f64; 2] {
        if at_end {
            [self.interval.max(), self.interval.max() + gap]
        } else {
            [self.interval.min() - gap, self.interval.min()]
        }
    }

    /// Whether `f` lies on one of the two carrying surfaces.
    fn carries(&self, f: Face<'_>, at: &mut Reads<'_>) -> Result<bool, BodyqError> {
        let Sides([a, b]) = self.sides;
        Ok(same_side(self.body, [a, f], at)? != Same::No
            || same_side(self.body, [b, f], at)? != Same::No)
    }

    /// The faces at `v` off the two carrying surfaces.
    fn walls_at(&self, v: VertexId, at: &mut Reads<'_>) -> Result<BTreeSet<FaceId>, BodyqError> {
        let mut out = BTreeSet::new();
        for id in faces_at(self.body, v) {
            if let Some(f) = self.body.face(id)
                && !self.carries(f, at)?
            {
                out.insert(id);
            }
        }
        Ok(out)
    }

    /// The one wall surface at the opening's two ends, proved joined between them: over faces on
    /// that surface, and where it is round also over the opening's other faces about its axis
    /// ([`Turned`]). `middle` is the middle of the stretch between the ends.
    fn wall(
        &self,
        [from, to]: [VertexId; 2],
        middle: Point3,
        tol: f64,
        at: &mut Reads<'_>,
    ) -> Result<Result<Wall, NotAcross>, BodyqError> {
        let near = self.walls_at(from, at)?;
        let far = self.walls_at(to, at)?;
        if near.is_empty() || far.is_empty() {
            return Ok(Err(NotAcross::Unsure));
        }
        // the seed is the same whichever end the walk comes from
        let ends: BTreeSet<FaceId> = near.union(&far).copied().collect();
        let Some(first) = ends.first().and_then(|&f| self.body.face(f)) else {
            return Ok(Err(NotAcross::Unsure));
        };
        for &f in &ends {
            if let Some(f) = self.body.face(f)
                && same_side(self.body, [first, f], at)? == Same::No
            {
                return Ok(Err(NotAcross::TwoWalls));
            }
        }
        let form = at.form(self.body, first)?;
        let shape = if matches!(form, Surface::Plane(_)) {
            OpeningWall::Flat
        } else {
            self.bend([(&near, from), (&far, to)], tol, at)?
        };
        let turned = Turned::of(&form, middle, tol);
        for sampled in [false, true] {
            let faces = self.joined(first, turned.as_ref(), sampled, at)?;
            if ends.iter().all(|f| faces.contains_key(f)) {
                let on = |(f, on): (FaceId, bool)| on.then_some(f);
                return Ok(Ok(Wall {
                    faces: faces.into_iter().filter_map(on).collect(),
                    shape,
                    sampled,
                }));
            }
        }
        Ok(Err(NotAcross::WallNotJoined))
    }

    /// Which way the curved wall bends between the opening's two ends, each a vertex and the wall's
    /// faces there.
    fn bend(
        &self,
        ends: [(&BTreeSet<FaceId>, VertexId); 2],
        tol: f64,
        at: &mut Reads<'_>,
    ) -> Result<OpeningWall, BodyqError> {
        let [Some(a), Some(b)] = ends.map(|(_, v)| self.body.vertex(v)) else {
            return Ok(OpeningWall::Other);
        };
        let line = b.point() - a.point();
        // how far the line comes out of the wall at each end, over its whole length
        let mut out = [0.0; 2];
        for ((faces, p, d), out) in [(ends[0].0, a.point(), line), (ends[1].0, b.point(), -line)]
            .into_iter()
            .zip(&mut out)
        {
            let Some(&f) = faces.first() else {
                return Ok(OpeningWall::Other);
            };
            let Some(n) = outward_normal_near(self.body, f, p, at.budget, at.stop)? else {
                return Ok(OpeningWall::Other);
            };
            *out = n.dot(d);
        }
        Ok(if out.iter().all(|&o| o > tol) {
            OpeningWall::Hollow
        } else if out.iter().all(|&o| o < -tol) {
            OpeningWall::Bulged
        } else {
            OpeningWall::Other
        })
    }

    /// The faces `first` reaches over edges between faces on its surface (with `sampled`, also
    /// those only sampled on it) and faces `turned` about its axis; each with whether it is on
    /// the surface.
    fn joined(
        &self,
        first: Face<'a>,
        turned: Option<&Turned>,
        sampled: bool,
        at: &mut Reads<'_>,
    ) -> Result<BTreeMap<FaceId, bool>, BodyqError> {
        let mut out = BTreeMap::from([(first.id(), true)]);
        let mut not = BTreeSet::new();
        let mut open = vec![first];
        while let Some(f) = open.pop() {
            for u in f.uses() {
                at.stop.check()?;
                at.budget.charge(UNIT)?;
                for fin in u.edge().fins() {
                    if out.contains_key(&fin.face) || not.contains(&fin.face) {
                        continue;
                    }
                    let Some(g) = self.body.face(fin.face) else {
                        continue;
                    };
                    let on = match same_side(self.body, [first, g], at)? {
                        Same::Yes => true,
                        Same::Sampled => sampled,
                        Same::No => false,
                    };
                    let about = match turned {
                        Some(t) if !on => t.holds(g, &at.form(self.body, g)?),
                        _ => false,
                    };
                    if on || about {
                        out.insert(fin.face, on);
                        open.push(g);
                    } else {
                        not.insert(fin.face);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether nothing of the body comes to the stretch before `next`, and its middle is outside
    /// the material. The `wall` and the carrying faces' edges meet the stretch at its ends, and
    /// are asked from [`FROM_END`] in.
    fn empty(
        &self,
        next: &Ahead<'a, '_>,
        [lo, hi]: [f64; 2],
        wall: &[FaceId],
        at: &mut Reads<'_>,
    ) -> Result<Result<(), NotAcross>, BodyqError> {
        let (gap, tol) = (next.gap, next.tol);
        let middle = self.curve.point(0.5 * (lo + hi));
        match classify_point(self.body, middle, at.budget, at.stop) {
            Ok(PointClass::In(r)) if self.body.region(r).is_some_and(|r| !r.is_solid()) => {}
            Ok(_) => return Ok(Err(NotAcross::Blocked)),
            Err(e @ (BodyqError::Exhausted { .. } | BodyqError::Cancelled)) => return Err(e),
            Err(_) => return Ok(Err(NotAcross::Unsure)),
        }
        let Some(bx) = curve_box(self.curve, lo, hi).and_then(|b| b.expanded(tol)) else {
            return Ok(Err(NotAcross::Unsure));
        };
        let (mut walls, mut others) = (Vec::new(), Vec::new());
        let mut rims = BTreeSet::new();
        for f in self.body.faces_meeting(bx) {
            if wall.contains(&f.id()) {
                walls.push(f.id());
            } else if self.carries(f, at)? {
                // perf: the stretch lies in this face's surface and its middle is off the face,
                // so the face comes to it only over one of its own edges: a top face of
                // thousands of edges is read by the few beside the opening
                for u in f.uses() {
                    at.budget.charge(UNIT)?;
                    if beside(u.edge(), bx) {
                        rims.insert(u.edge().id());
                    }
                }
            } else {
                others.push(f.id());
            }
        }
        let rims: Vec<EdgeId> = rims.into_iter().collect();
        let inset = (FROM_END * tol / self.picked.carrier.speed()).min(0.25 * gap);
        for (faces, edges, [lo, hi]) in [
            (&others[..], &[][..], [lo, hi]),
            (&walls[..], &rims[..], [lo + inset, hi - inset]),
        ] {
            if faces.is_empty() && edges.is_empty() {
                continue;
            }
            let Some(over) = Extent1d::new(lo, hi) else {
                return Ok(Err(NotAcross::Unsure));
            };
            let aim = Aim::near(tol);
            let near = curve_contact(
                self.curve, over, self.body, faces, edges, aim, at.budget, at.stop,
            );
            let reached = match near {
                Ok(near) => near.gap,
                Err(ContactError::Query(e)) => return Err(e),
                Err(ContactError::Short { reached, why }) => {
                    at.stop.check()?;
                    if let Short::Exhausted(x) = why {
                        return Err(x.into());
                    }
                    reached.gap
                }
            };
            match reached.exceeds(tol) {
                Some(true) => {}
                Some(false) => return Ok(Err(NotAcross::Blocked)),
                None => return Ok(Err(NotAcross::Unsure)),
            }
        }
        Ok(Ok(()))
    }
}

/// The axis of a round wall and the middle of its opening on the edge: which other faces are the
/// same opening's. A countersink too shallow for its two flanks to meet is one hole all the same,
/// joined by its barrel or its floor.
struct Turned {
    point: Point3,
    axis: Vec3,
    middle: Point3,
    tol: f64,
}

impl Turned {
    /// For the wall `surface`; `None` unless it is a cylinder or a cone.
    fn of(surface: &Surface, middle: Point3, tol: f64) -> Option<Self> {
        let (point, axis) = match analytic_of(surface).ok()? {
            Analytic::Cylinder { origin, axis, .. } => (origin, axis),
            Analytic::Cone { apex, axis, .. } => (apex, axis),
            _ => return None,
        };
        Some(Self {
            point,
            axis: axis.as_vec(),
            middle,
            tol,
        })
    }

    /// Whether face `f` on `surface` turns about the axis, within the coincidence over the face:
    /// a cylinder, a cone, a torus or a sphere about it, or a floor or ledge square to it that
    /// faces the opening's middle. A flat the hole runs out through faces away from it, and one
    /// the edge itself lies on faces neither way.
    fn holds(&self, f: Face<'_>, surface: &Surface) -> bool {
        let (Ok(kind), Some(bx)) = (analytic_of(surface), f.bounding_box()) else {
            return false;
        };
        let reach = bx.max_distance_to_point(self.point);
        let along = |d: Vec3| d.cross(self.axis).length() * reach <= self.tol;
        let on = |p: Point3| (p - self.point).cross(self.axis).length() <= self.tol;
        match kind {
            Analytic::Plane { point, normal } => {
                let n = normal.as_vec();
                along(n)
                    && material_sense(f)
                        .is_some_and(|out| (self.middle - point).dot(n) * out > self.tol)
            }
            Analytic::Cylinder { origin, axis, .. } => along(axis.as_vec()) && on(origin),
            Analytic::Cone { apex, axis, .. } => along(axis.as_vec()) && on(apex),
            Analytic::Torus { centre, axis, .. } => along(axis.as_vec()) && on(centre),
            Analytic::Sphere { centre, .. } => on(centre),
            #[allow(unreachable_patterns)]
            _ => false,
        }
    }
}

/// A wall that joins an opening's two ends.
struct Wall {
    /// The faces joined that lie on it.
    faces: Vec<FaceId>,
    shape: OpeningWall,
    /// Whether the ends are joined only through faces sampled as one surface.
    sampled: bool,
}
