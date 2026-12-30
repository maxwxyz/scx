// Written for solidcorex. Apache-2.0.
//! The wall of a tube of one radius along a free path, and how far it is from the tube.
//!
//! **Made** of the exact circles at some parameters of the path, the stations: their centres and two
//! radii that are carried along the path without a twist are each a cubic spline through the stations,
//! smooth to the second derivative, with the exact speed at the ends. All rows of the net are sums of
//! these three. So the wall runs in the path's own parameter, and its sections are the images of one
//! circle.
//!
//! **Held against the tube** ([`off`]) on the whole of each piece between two stations, at the same
//! parameter of the path and the same place round the circle. Each control across is compared with
//! that of the exact circle, whose way round starts where the wall's does; as both go once round and
//! once along, no point of the tube is farther from the wall either. Where that is too much the piece
//! has more stations.
//!
//! **Without a fold.** On the inside of a bend that is hardly wider than the disc the tube goes forward
//! very slowly, and a wall that is near it may still go back. So each point of the wall is proved to go
//! forward, the way that the path faces, no less than half as fast as that of the tube; where it is not,
//! the piece has more stations too.

use std::f64::consts::PI;
use std::sync::Arc;

use scx_num::fmath;
use scx_num::interval::Ivl;
use scx_num::ring::Ring;
use scx_num::taylor_model::Tm;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::fit::{self, End};
use scx_nurbs::{KnotVector, NurbsCurve};
use scx_nurbs_surface::bezier::{Hb, Patch, patches};
use scx_nurbs_surface::{Net, NurbsSurface};
use scx_surface::nurbs_health;

use super::clear::Cell;
use super::way::{Way, is_positive, over, unit};

/// The most stations of a wall.
const MOST: usize = 1024;

/// How often a wall is made again with more of them.
const ROUNDS: usize = 12;

/// Where the controls of a circle are, one after another round it, for its two radii: every other one
/// is a corner of the square about it.
const ROUND: [[f64; 2]; 9] = [
    [1.0, 0.0],
    [1.0, 1.0],
    [0.0, 1.0],
    [-1.0, 1.0],
    [-1.0, 0.0],
    [-1.0, -1.0],
    [0.0, -1.0],
    [1.0, -1.0],
    [1.0, 0.0],
];

/// A section of the tube: the centre, the way it faces and the radius that its seam starts at, both of
/// length one.
#[derive(Clone, Copy)]
pub(super) struct Section {
    pub(super) centre: Vec3,
    pub(super) faces: Vec3,
    pub(super) seam: Vec3,
}

/// A wall, its seam and its sections at both ends.
pub(super) struct Wall {
    pub(super) surface: Arc<NurbsSurface<3>>,
    pub(super) seam: Arc<NurbsCurve<3>>,
    pub(super) span: [f64; 2],
    pub(super) ends: [Section; 2],
    pub(super) radius: f64,
    /// How far (mm) it is from the tube at most, and the tube from it.
    pub(super) by: f64,
}

/// The wall of the tube of `radius` along `way`, which is proved to be off by no more than `aim`, or
/// where that takes too many stations by no more than `most`. `None` where neither is. `spend` is
/// asked for each control before it is made and once more before it is held against the tube.
///
/// # Errors
///
/// Those of `spend`.
pub(super) fn fit<E>(
    way: &Way,
    cells: &[Cell],
    radius: f64,
    [aim, most]: [f64; 2],
    spend: &mut impl FnMut(usize) -> Result<(), E>,
) -> Result<Option<Wall>, E> {
    let aim = aim.min(most);
    let mut stations = with_tightest(first(way, cells), way, cells);
    let mut kept = None;
    for _ in 0..ROUNDS {
        spend(ROUND.len() * stations.len())?;
        let Some(mut wall) = through(way, &stations, radius) else {
            break;
        };
        spend(4 * ROUND.len() * stations.len())?;
        let Some(offs) = off(&wall.surface, way, &stations, radius) else {
            break;
        };
        let worst = offs.iter().map(|off| off.by).fold(0.0, f64::max);
        let forward = offs.iter().all(|off| off.forward);
        if worst <= most && forward && nurbs_health(&wall.surface).is_healthy() {
            wall.by = worst;
            kept = Some(wall);
        }
        if worst <= aim && forward {
            break;
        }
        let Some(more) = refined(&stations, &offs, aim) else {
            break;
        };
        stations = more;
    }
    Ok(kept)
}

/// The stations to begin with, no more than a sixteenth of a turn apart: as many of the cells go
/// together.
fn first(way: &Way, cells: &[Cell]) -> Vec<f64> {
    let mut out = vec![way.span[0]];
    let mut turned = 0.0;
    for cell in cells {
        if turned + cell.turn > PI / 8.0 {
            out.push(cell.span[0]);
            turned = 0.0;
        }
        turned += cell.turn;
    }
    out.push(way.span[1]);
    out
}

/// `stations` with one wherever the path bends more than before and after, by the ends and the middles
/// of its cells; one that is close by moves there.
///
/// Where the disc almost reaches the centre of such a bend, the wall on its inside goes on as a cubic
/// does that all but stops there. The net of that turns back wherever the place is between two
/// stations: a square is nowhere below nothing, but its control for a span about nothing is.
fn with_tightest(mut stations: Vec<f64>, way: &Way, cells: &[Cell]) -> Vec<f64> {
    let bend = |t: f64| {
        let [_, v, a] = way.jet(t);
        let speed = v.length();
        v.cross(a).length() / (speed * speed * speed)
    };
    let of = |c: &Cell| [c.span[0], f64::midpoint(c.span[0], c.span[1])];
    let mut places: Vec<(f64, f64)> = cells.iter().flat_map(of).map(|t| (t, bend(t))).collect();
    places.push((way.span[1], bend(way.span[1])));
    for three in places.windows(3) {
        let &[(mut lo, before), (_, most), (mut hi, after)] = three else {
            continue;
        };
        if most <= before || most < after {
            continue;
        }
        for _ in 0..60 {
            let third = (hi - lo) / 3.0;
            if bend(lo + third) < bend(hi - third) {
                lo += third;
            } else {
                hi -= third;
            }
        }
        let t = f64::midpoint(lo, hi);
        let next = stations.partition_point(|s| *s < t);
        let last = stations.len() - 1;
        let Some(&[a, b]) = next.checked_sub(1).and_then(|k| stations.get(k..=next)) else {
            continue;
        };
        let part = (t - a) / (b - a);
        if part < 0.25 && next > 1 {
            stations.splice(next - 1..next, [t]);
        } else if part > 0.75 && next < last {
            stations.splice(next..=next, [t]);
        } else if a < t && t < b {
            stations.insert(next, t);
        }
    }
    stations
}

/// What is known of a piece of a wall between two stations.
#[derive(Clone, Copy)]
struct Off {
    /// How far (mm) it is from the tube at most.
    by: f64,
    /// Whether it goes forward everywhere, at least half as fast as the tube.
    forward: bool,
}

/// `stations` with more on each piece that is off by more than `aim` or does not go forward: an error
/// goes with the fourth power of the piece. `None` where there is no room or that is too many.
fn refined(stations: &[f64], offs: &[Off], aim: f64) -> Option<Vec<f64>> {
    let mut out = Vec::with_capacity(2 * stations.len());
    for (pair, off) in stations.windows(2).zip(offs) {
        let &[a, b] = pair else { return None };
        out.push(a);
        if off.by <= aim && off.forward {
            continue;
        }
        let times = fmath::powf(off.by / aim, 0.25) * 1.1;
        // One that is not known, too.
        let parts = if times < 8.0 {
            times.ceil().max(2.0)
        } else {
            8.0
        };
        let mut k = 1.0;
        while k < parts {
            let at = a + (b - a) * (k / parts);
            if at <= out.last().copied()? || at >= b {
                return None;
            }
            out.push(at);
            k += 1.0;
        }
    }
    out.push(*stations.last()?);
    (out.len() <= MOST).then_some(out)
}

/// The sections of the tube along `way` at the `stations`, and how the centre and the two radii go on
/// for one of the parameter at the first and at the last of them.
///
/// The radii are carried from one to the next by two reflections, in the plane between the two
/// centres and in the one between the two ways that they then face.
fn sections(way: &Way, stations: &[f64]) -> Option<(Vec<Section>, [[Vec3; 3]; 2])> {
    let mut out: Vec<Section> = Vec::with_capacity(stations.len());
    let mirrored = |v: Vec3, across: Vec3| {
        let size = across.dot(across);
        if size > 0.0 {
            v - across * (2.0 * v.dot(across) / size)
        } else {
            v
        }
    };
    let goes = |at: &Section, t: f64| -> Option<[Vec3; 3]> {
        let [_, v, a] = way.jet(t);
        let speed = v.length();
        let faces = at.faces;
        let turn = (a - faces * a.dot(faces)) / speed;
        let other = faces.cross(at.seam);
        Some([v, faces * -at.seam.dot(turn), faces * -other.dot(turn)])
    };
    for &t in stations {
        let [centre, v, _] = way.jet(t);
        let faces = v.normalized()?.as_vec();
        let seam = match out.last() {
            None => pole(way, faces),
            Some(before) => {
                let across = centre - before.centre;
                let [seam, faced] = [before.seam, before.faces].map(|v| mirrored(v, across));
                mirrored(seam, faces - faced)
            }
        };
        let seam = (seam - faces * seam.dot(faces)).normalized()?.as_vec();
        out.push(Section {
            centre,
            faces,
            seam,
        });
    }
    let ends = [
        goes(out.first()?, *stations.first()?)?,
        goes(out.last()?, *stations.last()?)?,
    ];
    Some((out, ends))
}

/// Where the seam of the first section is, seen from its centre: square to the plane that the path
/// bends in the most.
fn pole(way: &Way, faces: Vec3) -> Vec3 {
    let [lo, hi] = way.span;
    let at = |k: u8| {
        let [_, v, a] = way.jet(lo + (hi - lo) * f64::from(k) / 8.0);
        let speed = v.length();
        v.cross(a) / (speed * speed * speed)
    };
    let most = (0..=8)
        .map(at)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    let square = |v: Vec3| (v - faces * v.dot(faces)).normalized();
    most.and_then(square)
        .unwrap_or_else(|| faces.any_perp())
        .as_vec()
}

/// The wall of `radius` through the sections at the `stations`.
fn through(way: &Way, stations: &[f64], radius: f64) -> Option<Wall> {
    let (sections, [start, end]) = sections(way, stations)?;
    let ([lo, .., hi], [first, .., last]) = (stations, sections.as_slice()) else {
        return None;
    };
    let mut knots = vec![*lo; 3];
    knots.extend(stations);
    knots.extend([*hi; 3]);
    let along = KnotVector::new(3, knots).ok()?;
    let spline = |of: fn(&Section) -> Vec3, k: usize| {
        let data: Vec<_> = sections.iter().map(|s| of(s).to_array()).collect();
        let held = |by: &[Vec3; 3]| {
            let d1 = by.get(k)?.to_array();
            Some(End::Tangent { d1 })
        };
        let made = fit::interpolate_on(&along, &data, stations, &held(&start)?, &held(&end)?);
        let made = made.ok()?;
        Some(
            made.points()
                .iter()
                .map(|p| Vec3::from_array(*p))
                .collect::<Vec<_>>(),
        )
    };
    let centres = spline(|s| s.centre, 0)?;
    let ones = spline(|s| s.seam, 1)?;
    let others = spline(|s| s.faces.cross(s.seam), 2)?;
    let mut points = Vec::with_capacity(ROUND.len() * centres.len());
    let mut weights = Vec::with_capacity(ROUND.len() * centres.len());
    for (k, [x, y]) in ROUND.into_iter().enumerate() {
        let weight = if k % 2 == 0 { 1.0 } else { 0.5_f64.sqrt() };
        for ((c, one), other) in centres.iter().zip(&ones).zip(&others) {
            points.push((*c + (*one * x + *other * y) * radius).to_array());
            weights.push(weight);
        }
    }
    let seam = points.get(..centres.len())?.to_vec();
    let seam = NurbsCurve::new(along.clone(), seam, None).ok()?;
    let round = [
        0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
    ];
    let round = KnotVector::new(2, round.to_vec()).ok()?;
    let net = |of| Net::new(ROUND.len(), centres.len(), of).ok();
    let weights = Net::new(ROUND.len(), centres.len(), weights).ok()?;
    let surface = NurbsSurface::new(round, along, net(points)?, Some(weights)).ok()?;
    Some(Wall {
        surface: Arc::new(surface),
        seam: Arc::new(seam),
        span: [*lo, *hi],
        ends: [*first, *last],
        radius,
        by: f64::INFINITY,
    })
}

/// How far (mm) `wall` is from the tube of `radius` along `way` at most on each piece between two of
/// the `stations`; any distance on one where that is not known.
fn off(wall: &NurbsSurface<3>, way: &Way, stations: &[f64], radius: f64) -> Option<Vec<Off>> {
    let all = patches(wall);
    let count = stations.len() - 1;
    let whole = |p: &Patch| p.degrees == (2, 3) && p.net.len() == 12;
    if all.len() != 4 * count || !all.iter().all(whole) {
        return None;
    }
    let of = |at: usize| {
        let &[lo, hi] = stations.get(at..at + 2)? else {
            return None;
        };
        let quarter = |k: usize| all.get(k * count + at);
        let round = [quarter(0)?, quarter(1)?, quarter(2)?, quarter(3)?];
        piece_off(round, way, [lo, hi], Ivl::from(radius))
    };
    let unknown = Off {
        by: f64::INFINITY,
        forward: false,
    };
    Some((0..count).map(|at| of(at).unwrap_or(unknown)).collect())
}

/// [`off`] on the piece `span`, whose four quarters round are `round`.
fn piece_off(round: [&Patch; 4], way: &Way, span: [f64; 2], radius: Ivl) -> Option<Off> {
    // The four controls along of the row `k` across, one for each coordinate and the weight.
    let controls = |p: &Patch, k: usize| -> Option<[[Ivl; 4]; 4]> {
        let net: &[Hb; 4] = p.net.get(4 * k..4 * k + 4)?.try_into().ok()?;
        Some([0, 1, 2, 3].map(|c| {
            net.map(|(p, error)| {
                let at = |v: [f64; 4]| v.get(c).copied().unwrap_or(f64::NAN);
                let error = at(error);
                Ivl::from(at(p)) + Ivl::new(-error, error)
            })
        }))
    };
    let row = |p, k| Some(controls(p, k)?.map(Tm::from_cubic_bernstein));
    let jet @ [centre, v, _] = way.jet(over(span));
    let faces = unit(&v)?;
    // The exact circle starts where the wall does, seen from the exact centre.
    let [x, y, z, w] = row(round[0], 0)?;
    let seam = Vec3::new(x, y, z) - centre * w;
    let one = unit(&(seam - faces * seam.dot(faces)))?;
    let other = faces.cross(one);
    let root = Ivl::from(0.5).sqrt();
    let mut worst = 0.0_f64;
    for (k, [x, y]) in ROUND.into_iter().enumerate() {
        // A control between two quarters is the last of the one and the first of the other.
        let on = [(k / 2, k % 2), (k.wrapping_sub(1) / 2, 2)];
        let on = on.into_iter().take(if k > 0 && k % 2 == 0 { 2 } else { 1 });
        let ideal = if k % 2 == 0 { Ivl::from(1.0) } else { root };
        let out = one * Tm::lift(x) + other * Tm::lift(y);
        for (quarter, of) in on {
            let Some(patch) = round.get(quarter) else {
                continue;
            };
            let [px, py, pz, w] = row(patch, of)?;
            let weight = w.range();
            if !weight.is_positive() {
                return None;
            }
            // The wall is H / W and the circle C + D / B, with D and B the sums of the ideal
            // controls. (H - W C - D) + (B - W) D / B over W is what is between them. Across, the
            // basis is nowhere less than nothing, so the most of it at a control, over the weight
            // there, is the most of it all.
            let gap = Vec3::new(px, py, pz) - centre * w - out.map(|d| d.scale(ideal * radius));
            let shift = gap.map(|d| d.range()).norm();
            let change = Ivl::from((w - Tm::constant(ideal)).range().mag());
            let by = (shift + radius * change) / weight;
            if !by.is_finite() {
                return None;
            }
            worst = worst.max(by.hi);
        }
    }
    let lines = [
        controls(round[0], 0)?,
        controls(round[0], 2)?,
        controls(round[1], 2)?,
    ];
    Some(Off {
        by: worst,
        forward: goes_forward(&lines, &jet, &[faces, one, other], span, radius),
    })
}

/// Whether each point of a wall on the piece `span` goes forward, along the first of the `frame` of the
/// tube there, more than half as fast as the point of the tube beside it. The `lines` along are those a
/// quarter of a turn apart from the start of the frame's circle; `jet` is the path.
///
/// Both speeds are `a + b cos w + c sin w` round a section, which is nowhere less than a - |(b, c)|. For
/// the tube a is that of the path, and the two others what the radii take from it in the bend.
fn goes_forward(
    lines: &[[[Ivl; 4]; 4]; 3],
    [_, v, turns]: &[Vec3<Tm>; 3],
    [faces, one, other]: &[Vec3<Tm>; 3],
    [lo, hi]: [f64; 2],
    radius: Ivl,
) -> bool {
    let third = Ivl::from(1.0) / Ivl::from(3.0);
    let (two, half) = (Ivl::from(2.0), Ivl::from(0.5));
    let step = Ivl::from(3.0) / (Ivl::from(hi) - Ivl::from(lo));
    // The way that a cubic goes on, raised to a cubic.
    let goes = |[a, b, c, d]: [Ivl; 4]| {
        let (x, y, z) = ((b - a) * step, (c - b) * step, (d - c) * step);
        Tm::from_cubic_bernstein([x, (x + y * two) * third, (y * two + z) * third, z])
    };
    let [zero, quarter, across] = lines.map(|[x, y, z, _]| Vec3::new(goes(x), goes(y), goes(z)));
    // Nor may the net turn back, on the four lines that are on the wall, as the points of a cubic that
    // only goes forward can: each step goes more forward than aside.
    let ahead = faces.map(|x| x.at(0.0).mid());
    let steps = |line: [[Ivl; 4]; 4]| {
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| {
            let at = |c: [Ivl; 4]| c.get(k).map_or(f64::NAN, |x| x.mid());
            let [x, y, z, _] = line;
            Vec3::new(at(x), at(y), at(z))
        });
        [b - a, c - b, d - c]
    };
    let onward = |step: Vec3| {
        let along = step.dot(ahead);
        along > (step - ahead * along).length()
    };
    let [from, side, over] = lines.map(steps);
    let all = from.into_iter().zip(side).zip(over);
    let four = all.flat_map(|((from, side), over)| [from, side, over, from + over - side]);
    if !four.into_iter().all(onward) {
        return false;
    }
    let halved = Tm::constant(half);
    let centre = (zero + across) * halved;
    let speed = v.dot(*faces);
    let slower = Tm::constant(radius * half) * speed.recip();
    let along = centre.dot(*faces) - speed * halved;
    let b = (zero - centre).dot(*faces) + one.dot(*turns) * slower;
    let c = (quarter - centre).dot(*faces) + other.dot(*turns) * slower;
    is_positive(&along) && is_positive(&(along * along - b * b - c * c))
}

/// The point of `section` where its seam starts, on the circle of `radius`.
pub(super) fn seam_of(section: &Section, radius: f64) -> Point3 {
    (section.centre + section.seam * radius).to_point()
}
