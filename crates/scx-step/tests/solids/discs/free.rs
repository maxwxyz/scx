// Written for solidcorex. Apache-2.0.
//! Discs along free paths, each held against the tube itself. What that is comes from the path's own
//! formula alone: its length is an integral of its speed, and the distance of a wall is that to the
//! nearest point of the path.

use scx_brep::{EdgeShape, Face, FaceSide};
use scx_curve::Curve;
use scx_num::vector2d::Point2;
use scx_nurbs::Approach;
use scx_nurbs_surface::ParamAxis;
use scx_surface::Surface;

use super::*;

/// A path as the test knows it: where it is at a parameter and how it goes on there, in the frame of
/// a place and the unit of the file.
struct Path<'a> {
    at: &'a dyn Fn(f64) -> [Vec3; 2],
    /// Where the disc starts, ends, and is where the path is less smooth: up or down.
    stops: &'a [f64],
    place: Place,
    unit: Unit,
}

impl Path<'_> {
    /// The place on it in millimetres, and the way the disc faces there.
    fn world(&self, t: f64) -> (Point3, Vec3) {
        let [p, d] = (self.at)(t);
        let p = self.place.point(p.to_array()).map(|x| x * self.unit.mm());
        let d = Vec3::from(self.place.direction(d.to_array()));
        let up = self.stops[0] < self.stops[self.stops.len() - 1];
        let d = d.normalized().unwrap().as_vec();
        (Point3::from(p), if up { d } else { -d })
    }

    /// Its length in millimetres, by Simpson's rule on its speed.
    fn length(&self) -> f64 {
        let n = 1 << 12;
        let speed = |t| (self.at)(t)[1].length();
        let of = |a: f64, b: f64| {
            let h = (b - a) / f64::from(n);
            let one = |i: i32| {
                let t = a + h * f64::from(i);
                (speed(t) + 4.0 * speed(t + 0.5 * h) + speed(t + h)) * h / 6.0
            };
            (0..n).map(one).sum::<f64>().abs()
        };
        let parts = self.stops.windows(2).map(|w| of(w[0], w[1]));
        parts.sum::<f64>() * self.unit.mm()
    }

    /// Many places on it, with their parameters.
    fn many(&self) -> Vec<(f64, Point3)> {
        let n = 600;
        let of = |w: &[f64]| {
            let (a, b) = (w[0], w[1]);
            let at = move |i: i32| a + (b - a) * f64::from(i) / f64::from(n);
            (0..=n).map(at).collect::<Vec<_>>()
        };
        let all = self.stops.windows(2).flat_map(of);
        all.map(|t| (t, self.world(t).0)).collect()
    }

    /// The point of the path nearest to `p`, from the nearest of `many` on: where the way there is
    /// square to the path, or an end of it.
    fn nearest(&self, p: Point3, many: &[(f64, Point3)]) -> Point3 {
        let far = |q: Point3| p.distance(q);
        let best = (0..many.len())
            .min_by(|a, b| far(many[*a].1).total_cmp(&far(many[*b].1)))
            .unwrap();
        let side = |t: f64| {
            let (q, d) = self.world(t);
            (p - q).dot(d)
        };
        let mut lo = many[best.saturating_sub(1)].0;
        let mut hi = many[(best + 1).min(many.len() - 1)].0;
        for _ in 0..60 {
            let mid = f64::midpoint(lo, hi);
            if side(mid) > 0.0 { lo = mid } else { hi = mid }
        }
        self.world(f64::midpoint(lo, hi)).0
    }
}

/// How many walls and caps a solid has.
#[derive(Clone, Copy)]
struct Faces {
    walls: usize,
    caps: usize,
}

/// The way out of the solid at `uv` on `f`.
fn outward(f: Face<'_, scx_brep::Finished>, body: &Brep, uv: Point2) -> Vec3 {
    let normal = f.surface().normal(uv, [Approach::Above; 2]).unwrap();
    let front = f.shell(FaceSide::Front).region().id() == body.outside().id();
    normal.as_vec() * if front { 1.0 } else { -1.0 }
}

/// The one solid of `text`, a disc or ring of `radii` (in the file's unit) along `path`: sound, of the
/// size that the integral gives, with each wall no farther from the tube than the note says and the
/// caps where the path ends. It comes back from a file as it is.
fn tube(text: &str, path: &Path<'_>, radii: Radii, faces: Faces, what: &str) -> Brep {
    let mm = path.unit.mm();
    let got = read(text);
    assert!(got.unbuilt.is_empty(), "{what}: {:?}", got.unbuilt);
    let [b] = got.built.as_slice() else {
        panic!("{what}: {} bodies", got.built.len())
    };
    let body = &b.body;
    assert_eq!(b.findings.class, scx_check::Class::Solid, "{what}");
    assert!(b.findings.list.is_empty(), "{what}: {:?}", b.findings);
    let full = run(|cx| check(body, cx, Scope::Full)).unwrap();
    assert!(full.list.is_empty(), "{what}: {full:?}");
    assert!(full.undecided.is_empty(), "{what}: {full:?}");
    let [Note::DirectrixMoved { solid: 40, by }] = b.notes[..] else {
        panic!("{what}: {:?}", b.notes)
    };
    let zone = Document::default().resolution().zone().mm();
    assert!(by > 0.0 && by <= zone, "{what}: {by}");

    let (outer, inner) = (radii.0 * mm, radii.1.map(|r| r * mm));
    let hole = inner.unwrap_or(0.0);
    let length = path.length();
    let section = PI * (outer * outer - hole * hole);
    let walls = TAU * (outer + hole) * length;
    let caps = section * f64::from(u32::try_from(faces.caps).unwrap());
    let m = measure(body);
    // No more than a wall that is off by so much all over, one way.
    let off = (m.volume - section * length).abs();
    assert!(
        off <= walls * by,
        "{what}: {} for {}",
        m.volume,
        section * length
    );
    let off = (m.area - walls - caps).abs() / walls;
    assert!(off < 1e-6, "{what}: {} for {}", m.area, walls + caps);

    let flat = |f: &Face<'_, _>| matches!(f.surface(), Surface::Plane(_));
    let (flats, rounds): (Vec<_>, Vec<_>) = body.faces().partition(flat);
    let count = (rounds.len(), flats.len());
    assert_eq!(count, (faces.walls, faces.caps), "{what}");
    let many = path.many();
    for f in rounds {
        wall(f, body, path, &many, (outer, inner), by, what);
    }
    if faces.caps > 0 {
        let [start, .., end] = path.stops else {
            panic!("{what}")
        };
        let (from, along) = path.world(*start);
        let (to, on) = path.world(*end);
        for (at, out) in [(from, -along), (to, on)] {
            let is = |f: &&Face<'_, _>| {
                let Surface::Plane(p) = f.surface() else {
                    return false;
                };
                let way = outward(**f, body, Point2::new(0.0, 0.0));
                way.dot(out) > 1.0 - 1e-12 && (at - p.frame().origin()).dot(out).abs() < 1e-9 * mm
            };
            let cap = flats.iter().find(is);
            let cap = cap.unwrap_or_else(|| panic!("{what}: no cap at {at:?}"));
            let mut round: Vec<f64> = Vec::new();
            for u in cap.uses() {
                let edge = u.edge();
                let EdgeShape::Curve { curve, .. } = edge.shape() else {
                    panic!("{what}")
                };
                let Curve::Circle(c) = curve else {
                    panic!("{what}: {curve:?}")
                };
                assert!(c.frame().origin().distance(at) < 1e-9 * mm, "{what}");
                round.push(c.radius().mm());
            }
            round.sort_by(f64::total_cmp);
            let known: Vec<f64> = inner.into_iter().chain([outer]).collect();
            assert_eq!(round.len(), known.len(), "{what}");
            for (got, want) in round.into_iter().zip(known) {
                near(got, want, want, what);
            }
        }
    }
    comes_back(body, faces.walls + faces.caps, what);
    b.body.clone()
}

/// Holds one wall against the tube, at its stations and between them, and which way its material is.
fn wall(
    f: Face<'_, scx_brep::Finished>,
    body: &Brep,
    path: &Path<'_>,
    many: &[(f64, Point3)],
    (outer, inner): Radii,
    by: f64,
    what: &str,
) {
    let s = f.surface();
    let along: Vec<f64> = match s {
        Surface::Nurbs(n) => {
            let knots = n.knots(ParamAxis::V).to_vec();
            let of = |k: &[f64]| [0.0, 0.21, 0.5, 0.79].map(|by| k[0] + (k[1] - k[0]) * by);
            let mut at: Vec<f64> = knots
                .windows(2)
                .filter(|k| k[0] < k[1])
                .flat_map(of)
                .collect();
            at.push(knots[knots.len() - 1]);
            at
        }
        s => panic!("{what}: {s:?}"),
    };
    let mut radius = None;
    for v in along {
        for u in 0..8 {
            let uv = Point2::new((f64::from(u) + 0.3) / 8.0, v);
            let p = s.point(uv);
            let out = p - path.nearest(p, many);
            let nearer = |r: f64| (out.length() - r).abs();
            let r = *radius.get_or_insert_with(|| {
                let hole = inner.filter(|r| nearer(*r) < nearer(outer));
                hole.unwrap_or(outer)
            });
            // What the points of the test are rounded by.
            let more = 1e-12 * (p - Point3::ORIGIN).length();
            assert!(
                nearer(r) <= by + more,
                "{what}: {uv:?} off by {}",
                nearer(r)
            );
            let facing = outward(f, body, uv).dot(out) / r;
            let want = if r == outer { 1.0 } else { -1.0 };
            // Where the disc almost reaches the centre of a bend the wall hardly goes on, and the way it
            // faces is told by what it is off by as well.
            assert!((facing - want).abs() < 1e-2, "{what}: {uv:?} {facing}");
        }
    }
}

/// The point at `t` of the ellipse about the origin with the axes `[a, b]`, and how it goes on.
fn on_ellipse([a, b]: [f64; 2], t: f64) -> [Vec3; 2] {
    let (s, c) = (sin(t), cos(t));
    [Vec3::new(a * c, b * s, 0.0), Vec3::new(-a * s, b * c, 0.0)]
}

/// A disc of `radii` along a part of an ellipse, from the first of `span` to the last. Down, the file
/// has a curve that is trimmed the other way round.
fn part_of_ellipse(
    [a, b]: [f64; 2],
    [from, to]: [f64; 2],
    radii: Radii,
    place: Place,
    unit: Unit,
) -> String {
    let mut d = Drawing::new(place);
    let frame = d.frame([0.0; 3], X, Y);
    let path = d.add(&format!("ELLIPSE('',#{frame},{a:?},{b:?})"));
    let (path, span) = if from < to {
        (path, [from, to])
    } else {
        (d.trimmed(path, from, to), [0.0, from - to])
    };
    part(
        unit,
        "#40",
        &(place.records() + &d.disc(40, path, radii, span)),
    )
}

/// Parts of an ellipse, short ones and all but a slit, over each end of its axes, run up and down.
#[test]
fn a_part_of_an_ellipse() {
    let axes = [10.0, 6.0];
    for (span, r) in [
        ([0.3, 1.2], 2.0),
        ([-0.5, 2.0], 1.0),
        ([1.0, 4.5], 3.0),
        ([4.5, 1.0], 3.0),
        ([5.5, 8.0], 2.5),
        ([0.02, TAU - 0.02], 2.0),
        ([PI - 0.01, 0.01 - PI], 3.5),
    ] {
        for (place, unit) in [(PLAIN, Unit::Mm), (TURNED, Unit::Mm), (TURNED, Unit::Inch)] {
            let path = Path {
                at: &|t| on_ellipse(axes, t),
                stops: &span,
                place,
                unit,
            };
            let text = part_of_ellipse(axes, span, (r, None), place, unit);
            let what = format!("{span:?}, {r}, {place:?}, {unit:?}");
            tube(&text, &path, (r, None), Faces { walls: 1, caps: 2 }, &what);
        }
    }
}

/// What comes of `text` when a build has no more work than `budget`, and is stopped where `stops`.
fn within_work(text: &str, budget: u64, stops: bool) -> Result<Brep, BuildError> {
    let ex = exchange(text);
    let read = scx_step::read(&ex, &ReadOptions::default()).unwrap();
    let (doc, settings) = (Document::default(), Settings::new().with_budget(budget));
    let (mut scratch, stop) = (Scratch::default(), Stop::new());
    if stops {
        stop.set();
    }
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    scx_step::build(&ex, &read.bodies[0], &mut cx).map(|b| b.body)
}

/// Each budget up to one that is enough is told as that, never as a wall that is not near enough; and
/// a stop is told as one.
fn tells_its_work(text: &str, what: &str) {
    let mut budget = 1;
    let mut spent = 0;
    while let Err(why) = within_work(text, budget, false) {
        assert!(matches!(why, BuildError::Exhausted(_)), "{what}: {why:?}");
        spent += 1;
        budget *= 4;
    }
    assert!(spent > 4, "{what}: enough at {budget}");
    let why = within_work(text, u64::MAX, true).unwrap_err();
    assert!(matches!(why, BuildError::Cancelled), "{what}: {why:?}");
}

/// The disc may be as wide as the part it is swept along lets it, which is wider than the whole
/// ellipse does: right up to the zone short of the tightest bend there, and no farther. That bend is
/// at an end of the long axis where the path comes by one, else at the end of the path closer to one.
#[test]
fn a_part_of_an_ellipse_up_to_its_tightest_bend() {
    let zone = Document::default().resolution().zone().mm();
    for (axes, span, at) in [
        ([10.0, 6.0], [0.6, 1.4], 0.6),
        ([10.0, 6.0], [0.6, 2.7], 2.7),
        ([6.0, 10.0], [-0.9, 0.8], -0.9),
        ([10.0, 6.0], [-0.4, 1.4], 0.0),
        ([6.0, 10.0], [1.0, 2.0], FRAC_PI_2),
        ([10.0, 6.0], [6.0, 6.9], TAU),
        ([10.0, 6.0], [3.0, 4.0], PI),
    ] {
        // The speed cubed, over the product of the axes.
        let [a, b] = axes;
        let speed = on_ellipse(axes, at)[1].length();
        let bend = speed * speed * speed / (a * b);
        let units: &[_] = if at == 0.6 || at == FRAC_PI_2 {
            &[Unit::Mm, Unit::Inch]
        } else {
            &[Unit::Mm]
        };
        for &unit in units {
            let small = zone / unit.mm();
            let path = Path {
                at: &|t| on_ellipse(axes, t),
                stops: &span,
                place: PLAIN,
                unit,
            };
            for (short, builds) in [
                (2.0, true),
                (1.1, true),
                (0.9, false),
                (0.0, false),
                (-0.1, false),
            ] {
                let r = bend - short * small;
                let text = part_of_ellipse(axes, span, (r, None), PLAIN, unit);
                let what = format!("{axes:?} {span:?} {unit:?}, short by {short} zones");
                if builds {
                    let faces = Faces { walls: 1, caps: 2 };
                    tube(&text, &path, (r, None), faces, &what);
                    continue;
                }
                let why = why_not(&text);
                let BuildError::Directrix { cause, .. } = why else {
                    panic!("{what}: {why:?}")
                };
                let DirectrixFault::Tight(told) = cause else {
                    panic!("{what}: {cause:?}")
                };
                near(told, bend * unit.mm(), bend * unit.mm(), &what);
            }
        }
    }
}

/// The work of a part of an ellipse is told apart from a wall that is not near enough.
#[test]
fn a_part_of_an_ellipse_tells_its_work() {
    let text = part_of_ellipse([10.0, 6.0], [0.3, 4.0], (2.0, None), PLAIN, Unit::Mm);
    tells_its_work(&text, "a part of an ellipse");
}
