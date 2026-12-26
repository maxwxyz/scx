// Written for solidcorex. Apache-2.0.
//! The filling whose rounds in front and behind meet in a ridge over the gap.

use std::sync::Arc;

use scx_curve::{Curve, Curve2, Line2};
use scx_num::extent1d::Extent1d;
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::Vec3;
use scx_nurbs::{Approach, KnotVector, NurbsCurve};
use scx_nurbs_surface::{Net, NurbsSurface, ParamAxis};
use scx_surface::blend::Blend;
use scx_surface::{Plane, Surface};

use super::sheet::{
    DEGREE, END, Filling, PAST, Parts, Rounds, Shop, along_wall, circle, fitted, rolled, row, sheet,
    through,
};
use super::track::{Run, Track, lowest_of, root};
use super::{BetweenError, one};
use crate::region_writer::{RegionFace, RegionUse, fronted_region};

/// The share of the ridge's reach along the path the wings stand on.
const JOIN: f64 = 0.75;

/// The rounds of one ball in front of the gap and behind it, that meet in a ridge.
#[derive(Debug, Clone, Copy)]
pub(super) struct Crest {
    pub(super) track: Track,
    /// The section, as `p` of [`Run::Over`], the ridge reaches down to, and the one the wings
    /// stand on.
    last: f64,
    join: f64,
    /// How the crest ends over each wall.
    ends: [Top; 2],
}

/// How the crest ends over a wall.
#[derive(Debug, Clone, Copy)]
pub(super) enum Top {
    /// On the wall: the round runs on over it from in front to behind.
    Wall,
    /// On the filling's upper plane, at the section and the place on its arc `peak`; the round
    /// leaves the wall at the section `foot`.
    Plane { peak: [f64; 2], foot: f64 },
}

impl Top {
    /// The section the wing on this wall starts at, `None` without one.
    fn wing(&self, join: f64) -> Option<f64> {
        match self {
            Self::Wall => Some(0.0),
            Self::Plane { peak: [p, _], .. } => (*p < join).then_some(*p),
        }
    }
}

impl Crest {
    /// The crest of `track` between the heights `levels`, `cut` where a wall ends at the upper one
    /// before its rail turns down again; `None` where there is no ridge or it is not told.
    pub(super) fn read(track: Track, [low, high]: [f64; 2], cut: [bool; 2]) -> Option<Self> {
        let far = track.at_level(Run::Over, 1.0, low)?;
        let last = track.ridge(far)?;
        let mut ends = [Top::Wall; 2];
        let [a, b] = track.ridge_at(last * (1.0 - 1e-9))?;
        let middle = 0.5 * (a + b);
        let height = |s: f64| {
            let p = track.crest(last, s)?;
            Some(track.station(Run::Over, p)?.on_arc(s).z)
        };
        let lowest = lowest_of(|s| height(s).unwrap_or(f64::INFINITY), -1.0, 1.0);
        let _ = middle;
        for (i, (end, s)) in ends.iter_mut().zip(END).enumerate() {
            if *one(&cut, i) {
                let peak = root(|s| Some(height(s)? - high), lowest, s)?;
                *end = Top::Plane {
                    peak: [track.crest(last, peak)?, peak],
                    foot: track.at_level(Run::Over, s, high)?,
                };
            }
        }
        Some(Self {
            track,
            last,
            join: JOIN * last,
            ends,
        })
    }

    /// Whether the filling ends on the upper plane at side `i`.
    pub(super) fn cut(&self, i: usize) -> bool {
        matches!(one(&self.ends, i), Top::Plane { .. })
    }

    /// The point at `s` of the arc at `p`.
    fn at(&self, p: f64, s: f64) -> Option<Vec3> {
        Some(self.track.station(Run::Over, p)?.on_arc(s))
    }

    /// The crest's point at `s`, on the plane through both axes.
    fn over(&self, s: f64) -> Option<Vec3> {
        let p = self.at(self.track.crest(self.last, s)?, s)?;
        Some(Vec3::new(p.x, 0.0, p.z))
    }

    /// The place on the arc at `p` where the crest passes it on side `i`.
    fn meets(&self, p: f64, i: usize) -> Option<f64> {
        Some(*one(&self.track.ridge_at(p)?, i))
    }

    /// The place on the arc at `p` that stands at the height `z` on side `i`.
    fn level(&self, p: f64, i: usize, z: f64) -> Option<f64> {
        if let Top::Plane { foot, .. } = one(&self.ends, i)
            && p >= *foot
        {
            return Some(*one(&END, i));
        }
        self.track.arc_at_level(p, i, z)
    }
}

/// `p`, in front or, for `half` 1, behind.
fn to_half(half: usize, p: Vec3) -> Vec3 {
    if half == 0 {
        p
    } else {
        Vec3::new(p.x, -p.y, p.z)
    }
}

/// The line `v` constant of a net whose `u` is an edge's parameter.
fn along(v: f64) -> Option<(Curve2, f64)> {
    row(v).map(|c| (c, 0.0))
}

/// The line `u` constant of a net whose `v` is an edge's parameter.
fn across(u: f64) -> Option<(Curve2, f64)> {
    Line2::new(Point2::new(u, 0.0), Vec2::new(0.0, 1.0))
        .ok()
        .map(|c| (Curve2::Line(c), 0.0))
}

/// A wing: the round's own surface beside the wall of side `i`, in front (`half` 0) or behind,
/// between the sections `over`, from its contact with the wall to the crest.
fn wing(
    shop: &Shop<'_>,
    crest: &Crest,
    (i, half): (usize, usize),
    over: Extent1d,
) -> Option<NurbsSurface<3>> {
    /// The turns of the arc's five control points, in quarters of its angle, and its knots.
    const KNOTS: [f64; 8] = [0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0];
    let points = |p: f64| -> Option<[f64; 20]> {
        let station = crest.track.station(Run::Over, p)?;
        let (from, to) = (*one(&END, i), crest.meets(p, i)?);
        let quarter = 0.25 * (to - from);
        let mid = 1.0 / fmath::cos(station.half * quarter);
        let mut out = [0.0; 20];
        for (k, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let on = station.on_arc(from + quarter * k as f64);
            // a control point between two of the arc's stands where their tangents meet
            let (reach, weight) = if k % 2 == 1 {
                (mid, 1.0 / mid)
            } else {
                (1.0, 1.0)
            };
            let mut at = station.centre + (on - station.centre) * reach;
            if k == 4 || p == 0.0 {
                at.y = 0.0;
            }
            let [x, y, z] = shop.at(to_half(half, at)).to_vec().to_array();
            *out = [x * weight, y * weight, z * weight, weight];
        }
        Some(out)
    };
    let net = fitted(&points, over, shop.fine(), [None; 2])?;
    let rows = net.points().len();
    let all = || net.points().iter().flat_map(|r| r.as_chunks::<4>().0);
    let weights = Net::new(rows, 5, all().map(|[_, _, _, w]| *w).collect()).ok()?;
    let weighted = Net::new(rows, 5, all().map(|[x, y, z, _]| [*x, *y, *z]).collect()).ok()?;
    let v = KnotVector::new(2, KNOTS.to_vec()).ok()?;
    NurbsSurface::from_homogeneous(net.knot_vector().clone(), v, weighted, weights).ok()
}

/// The line `v = 1` of a wing's net with `u = join sqrt(t)` for `t` from 0 to 1, `t` met to `aim`
/// everywhere: the pcurve of the ridge from its tip on.
///
/// The root has no slope at the tip. A cubic runs from there to `aim`, and each piece after it
/// meets the root's value and two derivatives at both ends.
fn root_line(join: f64, aim: f64) -> Option<Curve2> {
    let mut points: Vec<f64> = vec![0.0];
    let mut knots = vec![0.0; DEGREE + 1];
    let mut piece = |from: [f64; 3], (a, b): (f64, f64)| {
        let h = b - a;
        let root = b.sqrt();
        let to = [root, 0.5 / root, -0.25 / (root * b)];
        let near = |[f, d, dd]: [f64; 3], h: f64| {
            [f + 0.2 * h * d, f + 0.4 * h * d + 0.05 * h * h * dd]
        };
        let ([b1, b2], [b4, b3]) = (near(from, h), near(to, -h));
        points.extend([b1, b2, b3, b4, root]);
        knots.extend([b; DEGREE]);
        to
    };
    let mut a = aim.min(1.0);
    let start = a.sqrt();
    let mut at = piece([0.0, 1.875 / start, -2.5 / (start * a)], (0.0, a));
    while a < 1.0 {
        // the piece's error is at most `6.4e-4 a (h / a)^6`
        let step = (aim / (6.4e-4 * a)).cbrt().sqrt().min(1.0);
        let b = if a * (1.0 + 1.5 * step) >= 1.0 {
            1.0
        } else {
            a * (1.0 + step)
        };
        at = piece(at, (a, b));
        a = b;
    }
    knots.push(1.0);
    let points = points.iter().map(|p| [p * join, 1.0]).collect();
    let curve = NurbsCurve::new(KnotVector::new(DEGREE, knots).ok()?, points, None).ok()?;
    Some(Curve2::Nurbs(Arc::new(curve)))
}

/// The parameter of the section of a wing's net at `p` that stands at the place `s` of the arc.
fn on_wing(crest: &Crest, i: usize, p: f64, s: f64) -> Option<f64> {
    let half = crest.track.station(Run::Over, p)?.half;
    let (from, to) = (*one(&END, i), crest.meets(p, i)?);
    let share = 2.0 * (s - from) / (to - from);
    let first = if share < 1.0 { 0.0 } else { 1.0 };
    // an arc of three control points runs evenly in the tangent of half the turn from its middle
    let quarter = 0.25 * (to - from) * half;
    let tan = |t: f64| fmath::sin(t) / fmath::cos(t);
    let t = 0.5 * (1.0 + tan((share - first - 0.5) * quarter) / tan(0.5 * quarter));
    Some(0.5 * (first + t))
}

/// The filling's corners over the wall of one side; a pair is in front and behind.
#[derive(Clone, Copy)]
struct Corners {
    /// Where the rails start on the lower plane.
    low: [usize; 2],
    /// Where they end on the upper one.
    top: Option<[usize; 2]>,
    /// Where the crest ends: on the upper plane or on the wall.
    peak: usize,
    /// Where the ridge does on the rounds' own sheets.
    knee: usize,
    /// Where the ridge runs out over the wing.
    tip: Option<usize>,
    /// Where the section the wing stands on ends, on the wall or on the upper plane.
    joint: Option<[usize; 2]>,
}

/// An edge of a face, with its pcurve there where it is known and the pcurve's bound.
type Known = (usize, Option<(Curve2, f64)>);

/// A round's face: its surface, whether its front faces the ball, and its edges.
struct Panel {
    surface: Surface,
    front: Sense,
    edges: Vec<Known>,
    blend: Blend,
}

/// The filling under `crest` between the heights `levels`.
pub(super) fn crested(
    shop: &mut Shop<'_>,
    crest: &Crest,
    [low, high]: [f64; 2],
) -> Result<Filling, BetweenError> {
    let lost = || BetweenError::Definition;
    let rounds = Rounds::Crest(*crest);
    let (track, join) = (crest.track, crest.join);
    let over_run = (track, Run::Over);
    let mut parts = Parts::default();
    // the rounds' own sheets, from the wings down
    let feet = [0, 1].map(|i| track.at_level(Run::Over, *one(&END, i), low));
    let [Some(fa), Some(fb)] = feet else {
        return Err(lost());
    };
    let feet = [fa, fb];
    let far = fa.max(fb) + PAST * (fa.max(fb) - join);
    let mut stands = feet.to_vec();
    stands.extend(crest.ends.iter().filter_map(|end| match end {
        Top::Plane { foot, .. } if *foot > join => Some(*foot),
        _ => None,
    }));
    let mut mains = Vec::with_capacity(2);
    let mut rails = Vec::with_capacity(2);
    for sign in [1.0, -1.0] {
        let stands: Vec<f64> = stands.iter().map(|p| p * sign).collect();
        let made = sheet(shop, over_run, extent(sign * join, sign * far)?, &stands)?;
        rails.push((made.rails, made.bound));
        mains.push(Panel {
            surface: made.surface,
            front: made.front,
            edges: Vec::new(),
            blend: made.blend,
        });
    }
    let mut wings: Vec<(usize, NurbsSurface<3>, Panel)> = Vec::new();
    let mut walls: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut tops: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut knees = [(0, 0.0); 2];
    let mut lows = [[0; 2]; 2];
    let mut high_corners = [[0; 2]; 2];
    for i in 0..2 {
        let contact = *one(&END, i);
        let end = *one(&crest.ends, i);
        let from = end.wing(join);
        let at = |parts: &mut Parts, p: f64, s: f64| -> Result<[usize; 2], BetweenError> {
            let at = crest.at(p, s).ok_or_else(lost)?;
            Ok([0, 1].map(|half| parts.point(shop.at(to_half(half, at)))))
        };
        let over = |parts: &mut Parts, p: f64, s: f64| -> Result<usize, BetweenError> {
            let at = crest.at(p, s).ok_or_else(lost)?;
            Ok(parts.point(shop.at(Vec3::new(at.x, 0.0, at.z))))
        };
        let bottom = at(&mut parts, *one(&feet, i), contact)?;
        let (top, peak) = match end {
            Top::Wall => (None, over(&mut parts, 0.0, contact)?),
            Top::Plane { peak: [p, s], foot } => (
                Some(at(&mut parts, foot, contact)?),
                over(&mut parts, p, s)?,
            ),
        };
        let s_knee = crest.meets(join, i).ok_or_else(lost)?;
        // the place on the section the wing stands on where that one ends
        let s_joint = match end {
            Top::Plane { foot, .. } if foot > join => {
                track.arc_at_level(join, i, high).ok_or_else(lost)?
            }
            _ => contact,
        };
        let c = match from {
            None => Corners {
                low: bottom,
                top,
                peak,
                knee: peak,
                tip: None,
                joint: None,
            },
            Some(from) => Corners {
                low: bottom,
                top,
                peak,
                knee: over(&mut parts, join, s_knee)?,
                tip: if from > 0.0 {
                    None
                } else {
                    let s = crest.meets(0.0, i).ok_or_else(lost)?;
                    Some(over(&mut parts, 0.0, s)?)
                },
                joint: Some(at(&mut parts, join, s_joint)?),
            },
        };
        if let (Some(out), Some(up)) = (lows.get_mut(i), high_corners.get_mut(i)) {
            *out = c.low;
            *up = c.top.unwrap_or_default();
        }
        if let Some(out) = knees.get_mut(i) {
            *out = match end {
                Top::Plane { peak: [_, s], .. } if from.is_none() => (c.knee, s),
                _ => (c.knee, s_knee),
            };
        }
        let (Some(wall), Some(top_edges)) = (walls.get_mut(i), tops.get_mut(i)) else {
            return Err(lost());
        };
        // the rails of the rounds' own sheets
        for (half, (main, (rails, bound))) in mains.iter_mut().zip(&rails).enumerate() {
            let (to, end) = match (end, c.top, c.joint) {
                (Top::Plane { foot, .. }, Some(top), _) if foot > join => (foot, *one(&top, half)),
                (_, _, Some(joint)) => (join, *one(&joint, half)),
                _ => return Err(lost()),
            };
            let (curve, v) = one(rails, i);
            let (start, foot) = (*one(&c.low, half), *one(&feet, i));
            let (over, ends) = if half == 0 {
                (extent(to, foot)?, [end, start])
            } else {
                (extent(-foot, -to)?, [start, end])
            };
            let e = parts.edge(curve.clone(), over, ends);
            main.edges.push((e, row(*v).map(|c| (c, *bound))));
            wall.push(e);
        }
        // the curves on the upper plane
        let mut upper = |shop: &Shop<'_>,
                         parts: &mut Parts,
                         half: usize,
                         over: [f64; 2],
                         ends: [usize; 2]|
         -> Result<usize, BetweenError> {
            let Top::Plane { foot, .. } = end else {
                return Err(lost());
            };
            let [a, b] = over;
            let curve = |p: f64| {
                let s = if p >= foot {
                    contact
                } else {
                    track.arc_at_level(p, i, high)?
                };
                let mut at = crest.at(p, s)?;
                if p == 0.0 {
                    at.y = 0.0;
                }
                Some(shop.at(to_half(half, at)))
            };
            let tangent = (b == foot)
                .then(|| along_wall(shop, &rounds, (half, i), high).ok_or_else(lost))
                .transpose()?;
            let made = through(&curve, extent(a, b)?, shop.fine(), [None, tangent])?;
            let e = parts.edge(made, extent(a, b)?, ends);
            top_edges.push(e);
            Ok(e)
        };
        let Some(from) = from else {
            let (Top::Plane { peak: [p, _], foot }, Some(top)) = (end, c.top) else {
                return Err(lost());
            };
            for (half, main) in mains.iter_mut().enumerate() {
                let ends = [c.peak, *one(&top, half)];
                let e = upper(shop, &mut parts, half, [p, foot], ends)?;
                main.edges.push((e, None));
            }
            continue;
        };
        let joint = c.joint.ok_or_else(lost)?;
        let reach = extent(0.5 * from, join)?;
        let mut pair = Vec::with_capacity(2);
        for half in 0..2 {
            let net = wing(shop, crest, (i, half), reach).ok_or_else(lost)?;
            let surface = Surface::Nurbs(Arc::new(net.clone()));
            let uv = Point2::new(reach.mid(), 0.5);
            let mid = track.station(Run::Over, reach.mid()).ok_or_else(lost)?;
            let n = surface
                .normal(uv, [Approach::Above; 2])
                .ok_or_else(lost)?;
            let towards = shop.at(to_half(half, mid.centre)) - surface.point(uv);
            let front = if Vec3::from(n).dot(towards) > 0.0 {
                Sense::Forward
            } else {
                Sense::Reversed
            };
            let blend = if half == 0 {
                rolled(shop, over_run, reach, &[])?
            } else {
                rolled(shop, over_run, extent(-reach.max(), -reach.min())?, &[])?
            };
            pair.push((
                net,
                Panel {
                    surface,
                    front,
                    edges: Vec::new(),
                    blend,
                },
            ));
        }
        let iso = |net: &NurbsSurface<3>, axis: ParamAxis, at: f64| {
            net.iso(axis, at)
                .map(|c| Curve::Nurbs(Arc::new(c)))
                .map_err(|_| lost())
        };
        let shared = |parts: &mut Parts, pair: &mut Vec<(NurbsSurface<3>, Panel)>| {
            let (net, _) = pair.first().ok_or_else(lost)?;
            let mut on = Vec::with_capacity(2);
            if c.tip.is_none() {
                let ridge = iso(net, ParamAxis::V, 1.0)?;
                let e = parts.edge(ridge, extent(from, join)?, [c.peak, c.knee]);
                on.push((e, along(1.0)));
            }
            if let Some(tip) = c.tip {
                let arc = iso(net, ParamAxis::U, 0.0)?;
                let v = match end {
                    Top::Wall => 0.0,
                    Top::Plane { peak: [_, s], .. } => {
                        on_wing(crest, i, 0.0, s).ok_or_else(lost)?
                    }
                };
                let e = parts.edge(arc, extent(v, 1.0)?, [c.peak, tip]);
                on.push((e, across(0.0)));
            }
            for (_, panel) in pair {
                panel.edges.extend(on.iter().cloned());
            }
            Ok::<(), BetweenError>(())
        };
        shared(&mut parts, &mut pair)?;
        if let Some(tip) = c.tip {
            // by the square of the section's `p`: the ridge leaves its tip with it
            let ridge = |t: f64| {
                let p = join * t.sqrt();
                let at = crest.at(p, crest.meets(p, i)?)?;
                Some(shop.at(Vec3::new(at.x, 0.0, at.z)))
            };
            let unit = extent(0.0, 1.0)?;
            let ridge = through(&ridge, unit, shop.fine(), [None; 2])?;
            // as a share of about the ridge's length
            let way = join * join + track.size;
            let line = root_line(join, shop.fine() / way).ok_or_else(lost)?;
            let e = parts.edge(ridge, unit, [tip, c.knee]);
            for (_, panel) in &mut pair {
                let bound = shop.gap(&parts, e, &panel.surface, &line)?;
                panel.edges.push((e, Some((line.clone(), bound))));
            }
        }
        for (half, ((net, panel), main)) in pair.iter_mut().zip(&mut mains).enumerate() {
            let joint = *one(&joint, half);
            // the section it stands on
            let v = on_wing(crest, i, join, s_joint).ok_or_else(lost)?;
            let v = if s_joint == contact { 0.0 } else { v };
            let section = iso(net, ParamAxis::U, join)?;
            let e = parts.edge(section, extent(v, 1.0)?, [joint, c.knee]);
            panel.edges.push((e, across(join)));
            main.edges.push((e, None));
            match (end, c.top) {
                (Top::Plane { peak: [p, _], foot }, Some(top)) if foot > join => {
                    let top = *one(&top, half);
                    let e = upper(shop, &mut parts, half, [join, foot], [joint, top])?;
                    main.edges.push((e, None));
                    let e = upper(shop, &mut parts, half, [p, join], [c.peak, joint])?;
                    panel.edges.push((e, None));
                }
                (end, top) => {
                    let (start, corner) = match (end, top) {
                        (Top::Plane { peak: [p, _], foot }, Some(top)) => {
                            let top = *one(&top, half);
                            let e = upper(shop, &mut parts, half, [p, foot], [c.peak, top])?;
                            panel.edges.push((e, None));
                            (foot, top)
                        }
                        _ => (0.0, c.peak),
                    };
                    let rail = iso(net, ParamAxis::V, 0.0)?;
                    let e = parts.edge(rail, extent(start, join)?, [corner, joint]);
                    panel.edges.push((e, along(0.0)));
                    wall.push(e);
                }
            }
        }
        wings.extend(pair.into_iter().map(|(net, panel)| (i, net, panel)));
    }
    // the ridge between the rounds' own sheets
    let [(from, a), (to, b)] = knees;
    let ridge = |t: f64| Some(shop.at(crest.over(a + (b - a) * t)?));
    let unit = extent(0.0, 1.0)?;
    let curve = through(&ridge, unit, shop.fine(), [None; 2])?;
    let e = parts.edge(curve, unit, [from, to]);
    let mut low_edges = Vec::with_capacity(4);
    for (half, main) in mains.iter_mut().enumerate() {
        main.edges.push((e, None));
        let across = |t: f64| Some(shop.at(rounds.level_point(half, 1.0 - 2.0 * t, low)?));
        let ends = [0, 1].map(|i| along_wall(shop, &rounds, (half, i), low));
        let curve = through(&across, unit, shop.fine(), ends)?;
        let ends = [0, 1].map(|i| *one(one(&lows, i), half));
        let e = parts.edge(curve, unit, ends);
        main.edges.push((e, None));
        low_edges.push(e);
    }
    // the walls' circles
    let mut flats = Vec::with_capacity(3);
    for (z, upper) in [(low, false), (high, true)] {
        for i in 0..2 {
            if upper && !crest.cut(i) {
                continue;
            }
            let feet = [0, 1].map(|half| rounds.level_point(half, *one(&END, i), z));
            let [Some(front), Some(behind)] = feet else {
                return Err(lost());
            };
            let (curve, over) = circle(shop, &rounds, (i, z), [front, behind]).ok_or_else(lost)?;
            // counter-clockwise about the axes, A's runs from behind to in front
            let [from, to] = if i == 0 { [1, 0] } else { [0, 1] };
            let at = if upper {
                let Top::Plane { .. } = one(&crest.ends, i) else {
                    return Err(lost());
                };
                *one(&high_corners, i)
            } else {
                *one(&lows, i)
            };
            let e = parts.edge(curve, over, [*one(&at, from), *one(&at, to)]);
            walls.get_mut(i).ok_or_else(lost)?.push(e);
            if upper {
                let mut edges = vec![e];
                edges.extend(tops.get(i).into_iter().flatten());
                flats.push((high, edges));
            } else {
                low_edges.push(e);
            }
        }
    }
    let mut blends = Vec::with_capacity(6);
    let panels = mains.into_iter().chain(wings.into_iter().map(|w| w.2));
    for panel in panels {
        let edges: Vec<usize> = panel.edges.iter().map(|e| e.0).collect();
        let ring = parts.ring(&edges).ok_or_else(lost)?;
        let mut uses = Vec::with_capacity(ring.len());
        for (edge, sense) in ring {
            let known = panel.edges.iter().find(|e| e.0 == edge);
            let (pcurve, bound) = match known.and_then(|e| e.1.clone()) {
                Some(known) => known,
                None => shop.pcurve(&parts, edge, &panel.surface)?,
            };
            uses.push(parts.lies(edge, sense, pcurve, bound)?);
        }
        parts.faces.push(RegionFace {
            surface: panel.surface,
            uses,
        });
        parts.fronts.push(panel.front);
        blends.push(panel.blend);
    }
    // the walls: the filling is outside them
    for (surface, edges) in shop.walls.iter().zip(&walls) {
        let ring = parts.ring(edges).ok_or_else(lost)?;
        let mut uses = Vec::with_capacity(ring.len());
        for (edge, sense) in ring {
            let circle = matches!(parts.edges.get(edge).map(|e| &e.curve), Some(Curve::Circle(_)));
            uses.push(if circle {
                free(edge, sense)
            } else {
                let (pcurve, bound) = shop.pcurve(&parts, edge, surface)?;
                parts.lies(edge, sense, pcurve, bound)?
            });
        }
        parts.faces.push(RegionFace {
            surface: surface.clone(),
            uses,
        });
        parts.fronts.push(Sense::Reversed);
    }
    // the planes, each facing out of the filling
    flats.insert(0, (low, low_edges));
    for (z, edges) in &flats {
        let up = if *z == low { -shop.seat.z } else { shop.seat.z };
        let frame = Frame::new(shop.at(Vec3::new(0.0, 0.0, *z)), up, shop.seat.x);
        let uses = parts.ring(edges).ok_or_else(lost)?;
        parts.faces.push(RegionFace {
            surface: Surface::Plane(Plane::new(frame.ok_or_else(lost)?)),
            uses: uses.into_iter().map(|(e, s)| free(e, s)).collect(),
        });
        parts.fronts.push(Sense::Forward);
    }
    let made = blends.len();
    let (body, ids) = fronted_region(
        &parts.points,
        parts.edges,
        parts.faces,
        &parts.fronts,
        shop.doc,
    )
    .map_err(|e| BetweenError::Filling(Box::new(e)))?;
    let id = |k: usize| ids.get(k).copied().ok_or_else(lost);
    Ok(Filling {
        body,
        start: id(made + 2)?,
        ends: ids.iter().skip(made + 3).copied().collect(),
        walls: [id(made)?, id(made + 1)?],
        rounds: ids.iter().copied().zip(blends).collect(),
    })
}

/// A use of `edge` whose pcurve the exact writer finds.
fn free(edge: usize, sense: Sense) -> RegionUse {
    RegionUse {
        edge,
        sense,
        pcurve: None,
        bound: None,
    }
}

fn extent(a: f64, b: f64) -> Result<Extent1d, BetweenError> {
    Extent1d::new(a.min(b), a.max(b)).ok_or(BetweenError::Definition)
}
