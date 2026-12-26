// Written for solidcorex. Apache-2.0.
//! Faces moved or drafted at the corner of two walls where an end face changes slope (row PF9348,
//! the pin's #39690): four faces meet there, their edges inside and outside edges by turns, one
//! unlike three, or all of one kind. The creases stay as they were. Every volume is by hand.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::sync::Arc;

use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, Proofs, Scratch, Settings};
use scx_brep::{Brep, Document, FaceId};
use scx_check::{Class, Scope};
use scx_local::Motion;
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::fmath::{hypot, tan};
use scx_num::frame::{Frame, Sense};
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, UnitVec3, Vec3};
use scx_offset::{Join, draft_faces, offset_faces};
use scx_planar::{Region, Segment};
use scx_surface::{Plane, Surface};

type P = [f64; 3];

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

fn with_cx<T>(proofs: Proofs, f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let doc = Document::default();
    let settings = Settings::new().with_proofs(proofs);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace))
}

fn v3([x, y, z]: P) -> Vec3 {
    Vec3::new(x, y, z)
}

fn p3([x, y, z]: P) -> Point3 {
    Point3::new(x, y, z)
}

fn extruded(segs: Vec<Segment>, z: P, z0: f64, z1: f64) -> Brep {
    let f = Frame::new(p3([0.0; 3]), v3(z), Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let region = Region::new(segs, vec![], Document::default().resolution()).unwrap();
    let span = scx_make::Span::new(mm(z0), mm(z1));
    with_cx(Proofs::Prove, |cx| scx_make::extrude(&region, &f, span, cx))
        .unwrap()
        .body
}

fn lines(pts: &[[f64; 2]]) -> Vec<Segment> {
    let at = |i: usize| Point2::new(pts[i % pts.len()][0], pts[i % pts.len()][1]);
    (0..pts.len())
        .map(|i| Segment::line(at(i), at(i + 1)))
        .collect()
}

/// The corner's x and that of every crease; the part's far end and its back.
const S: f64 = 20.0;
const END: f64 = 40.0;
const BACK: f64 = 30.0;

/// The first wall: the plane y = 0, or a cylinder through (0, 0) and (20, 0) of this radius,
/// hollow or bulging.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wall {
    Flat,
    Bulging(f64),
    Hollow(f64),
}

impl Wall {
    /// Its axis' y.
    fn axis(self) -> f64 {
        let rise = |r: f64| (r * r - S * S / 4.0).sqrt();
        match self {
            Self::Flat => 0.0,
            Self::Bulging(r) => rise(r),
            Self::Hollow(r) => -rise(r),
        }
    }

    /// Its y at `x`, moved out by `d`.
    fn front(self, x: f64, d: f64) -> f64 {
        let half = |r: f64| (r * r - (x - S / 2.0) * (x - S / 2.0)).sqrt();
        match self {
            Self::Flat => -d,
            Self::Bulging(r) => self.axis() - half(r + d),
            Self::Hollow(r) => self.axis() + half(r - d),
        }
    }
}

/// The part: the first wall (x < 20) and y = `slope` (x - 20) in front, y = 30 behind, between a
/// lower face through z = 0 and an upper one through z = 40 at x = 20, with the slopes `lower`
/// and `upper` before and after it.
#[derive(Clone, Copy, Debug)]
struct Part {
    wall: Wall,
    slope: f64,
    lower: [f64; 2],
    upper: [f64; 2],
}

/// The moved faces: the first wall, the second, the lower face's halves, the upper one's.
type Out = [f64; 6];

impl Part {
    fn body(self) -> Brep {
        let far = self.slope * (END - S);
        let mut plan = lines(&[[0.0, 0.0], [S, 0.0], [END, far], [END, BACK], [0.0, BACK]]);
        let sense = match self.wall {
            Wall::Flat => None,
            Wall::Bulging(_) => Some(Sense::Forward),
            Wall::Hollow(_) => Some(Sense::Reversed),
        };
        if let Some(sense) = sense {
            let c = Point2::new(S / 2.0, self.wall.axis());
            let (a, b) = (Point2::new(0.0, 0.0), Point2::new(S, 0.0));
            plan[0] = Segment::arc(c, a, b, sense);
        }
        let mut side = Vec::new();
        for (x, [l, r], base) in [
            (-5.0, self.lower, 0.0),
            (S, self.lower, 0.0),
            (END + 5.0, self.lower, 0.0),
            (END + 5.0, self.upper, 40.0),
            (S, self.upper, 40.0),
            (-5.0, self.upper, 40.0),
        ] {
            #[allow(clippy::float_cmp)]
            if x != S || l != r {
                side.push([x, base + (x - S) * if x < S { l } else { r }]);
            }
        }
        let block = extruded(plan, [0.0, 0.0, 1.0], -60.0, 100.0);
        let between = extruded(lines(&side), [0.0, -1.0, 0.0], -100.0, 100.0);
        with_cx(Proofs::Prove, |cx| {
            boolean(&block, &between, BooleanOp::Intersect, cx)
        })
        .unwrap()
        .body
    }

    /// Whether the edges at the corner over the lower face or under the upper one are inside and
    /// outside edges by turns.
    fn by_turns(self) -> bool {
        let steep = self.wall.front(S, 0.0) - self.wall.front(S - 1e-3, 0.0);
        self.slope < 1e3 * steep && (self.upper[1] > self.upper[0] || self.lower[1] < self.lower[0])
    }

    /// The front wall's y, the lower face's z and the upper one's at `x`, each wall and each half
    /// moved out by `out`: of the two lines on either side of a crease the part has the farther
    /// out where it is an inside edge, and the nearer where it is an outside one.
    fn at(self, x: f64, out: Out) -> [f64; 3] {
        let pick = |a: f64, b: f64, low: bool| if low { a.min(b) } else { a.max(b) };
        let line = |m: f64, d: f64| m * (x - S) + d * hypot(1.0, m);
        let steep = 1e3 * (self.wall.front(S, 0.0) - self.wall.front(S - 1e-3, 0.0));
        let front = pick(
            self.wall.front(x, out[0]),
            line(self.slope, -out[1]),
            self.slope < steep,
        );
        let [a, b] = self.lower;
        let low = pick(line(a, -out[2]), line(b, -out[3]), b < a);
        let [a, b] = self.upper;
        let high = 40.0 + pick(line(a, out[4]), line(b, out[5]), b < a);
        [front, low, high]
    }

    /// The volume with the faces moved out by `out`. Between the creases' new places the section
    /// at x is a product of two functions straight in x (Simpson's rule is exact), or with a
    /// cylinder one smooth function (over 400 pieces).
    fn volume(self, out: Out) -> f64 {
        let section = |x: f64| {
            let [front, low, high] = self.at(x, out);
            (BACK - front) * (high - low)
        };
        let mut cuts = vec![0.0, END];
        // where the two lines of a crease meet
        for (m, d, sign) in [
            ([0.0, self.slope], [out[0], out[1]], -1.0),
            (self.lower, [out[2], out[3]], -1.0),
            (self.upper, [out[4], out[5]], 1.0),
        ] {
            let gap = sign * (d[0] * hypot(1.0, m[0]) - d[1] * hypot(1.0, m[1]));
            let x = S + gap / (m[1] - m[0]);
            if x.is_finite() {
                cuts.push(x);
            }
        }
        if self.wall != Wall::Flat {
            let gap = |x: f64| {
                self.wall.front(x, out[0]) - self.slope * (x - S) + out[1] * hypot(1.0, self.slope)
            };
            let (mut a, mut b) = (S - 12.0, S + 12.0);
            assert!(gap(a) * gap(b) < 0.0);
            for _ in 0..80 {
                let m = 0.5 * (a + b);
                if gap(a) * gap(m) <= 0.0 { b = m } else { a = m }
            }
            cuts[2] = a;
        }
        cuts.sort_by(f64::total_cmp);
        let n = if self.wall == Wall::Flat { 1 } else { 400 };
        let mut sum = 0.0;
        for w in cuts.windows(2) {
            let h = (w[1] - w[0]) / f64::from(n);
            for i in 0..n {
                let a = w[0] + f64::from(i) * h;
                sum += h / 6.0 * (section(a) + 4.0 * section(a + 0.5 * h) + section(a + h));
            }
        }
        sum
    }

    /// A point of face `i` of [`Out`] and its outward normal, not to unit length.
    fn flat(self, i: usize) -> (P, P) {
        let (lower, upper) = (self.lower, self.upper);
        match i {
            0 => ([10.0, 0.0, 20.0], [0.0, -1.0, 0.0]),
            1 => ([30.0, 10.0 * self.slope, 20.0], [self.slope, -1.0, 0.0]),
            2 => ([10.0, 25.0, -10.0 * lower[0]], [lower[0], 0.0, -1.0]),
            3 => ([30.0, 25.0, 10.0 * lower[1]], [lower[1], 0.0, -1.0]),
            4 => ([10.0, 25.0, 40.0 - 10.0 * upper[0]], [-upper[0], 0.0, 1.0]),
            _ => ([30.0, 25.0, 40.0 + 10.0 * upper[1]], [-upper[1], 0.0, 1.0]),
        }
    }

    /// Face `i` of [`Out`] on `b`, this part turned by `map`.
    fn face(self, b: &Brep, i: usize, map: &Affine) -> FaceId {
        if i == 0 && self.wall != Wall::Flat {
            let round = |f: &scx_brep::Face<'_>| matches!(f.surface(), Surface::Cylinder(_));
            return b.faces().find(round).unwrap().id();
        }
        let (at, n) = self.flat(i);
        let far = map.apply(p3([at[0] + n[0], at[1] + n[1], at[2] + n[2]]));
        let at = map.apply(p3(at));
        let n = (far - at) * (1.0 / (far - at).length());
        b.faces()
            .find(|f| {
                f.outward_flat()
                    .is_some_and(|(o, m)| (m - n).length() < 1e-9 && (at - o).dot(n).abs() < 1e-7)
            })
            .expect("a face there")
            .id()
    }
}

/// `b` turned by `map`.
fn turned(b: &Brep, map: &Affine) -> Brep {
    let mut d = b.clone().into_draft();
    let doc = Document::default();
    d.transform(map, &doc).unwrap();
    d.finish(&doc).map_err(|u| u.cause).unwrap().0
}

/// `b` with every face on the NURBS image of its surface.
fn on_nets(b: &Brep) -> Brep {
    let (mut budget, stop, doc) = (Budget::unlimited(), Stop::new(), Document::default());
    let mut d = b.edit();
    for face in b.faces() {
        let net = face.surface().to_nurbs(&face.uv_box().unwrap()).unwrap();
        d.face_mut(face.id()).unwrap().surface = Surface::Nurbs(Arc::new(net));
    }
    for face in b.faces() {
        d.write_pcurves_fitting(face.id(), &doc, Proofs::Prove, &mut budget, &stop)
            .unwrap();
    }
    d.finish(&doc).map_err(|u| u.cause).unwrap().0
}

fn vol(b: &Brep) -> f64 {
    let (mut scratch, mut budget) = (Scratch::new(), Budget::unlimited());
    let within = RelAccuracy::new(1e-11).unwrap();
    volume(b, within, &mut scratch, &mut budget, &Stop::new())
        .unwrap()
        .value
}

type Made = Result<Brep, String>;

/// What is wrong in a table's cases, all of them named at once.
#[derive(Default)]
struct Table {
    cases: usize,
    wrong: Vec<String>,
}

impl Table {
    /// `made` is a clean solid of volume `want` with `faces` faces.
    fn case(&mut self, what: &str, made: Made, want: f64, faces: usize) {
        self.cases += 1;
        let b = match made {
            Ok(b) => b,
            Err(e) => return self.wrong.push(format!("{what}: refused {e}")),
        };
        let class = with_cx(Proofs::Prove, |cx| scx_check::check(&b, cx, Scope::Import))
            .unwrap()
            .class;
        let (v, n) = (vol(&b), b.faces().count());
        let right = (v - want).abs() < 1e-8 * want;
        if class != Class::Solid || !right || n != faces {
            let tag = if right { "" } else { "WRONG " };
            self.wrong.push(format!(
                "{what}: {tag}{class:?}, volume {v} for {want}, {n} faces for {faces}"
            ));
        }
    }

    fn done(self) {
        let (n, wrong) = (self.wrong.len(), self.wrong.iter().take(60));
        let wrong: Vec<_> = wrong.map(String::as_str).collect();
        assert!(n == 0, "{n} of {}\n{}", self.cases, wrong.join("\n"));
    }
}

fn said(e: &impl core::fmt::Debug) -> String {
    format!("{e:?}").chars().take(200).collect()
}

/// The pin's own seven pairs of end faces.
const ENDS: [([f64; 2], [f64; 2]); 7] = [
    ([0.0, 0.0], [-0.3, 0.4]),
    ([0.0, 0.0], [0.0, 0.5]),
    ([0.0, 0.0], [0.3, -0.4]),
    ([0.5, -0.25], [0.0, 0.0]),
    ([-0.5, 0.25], [0.0, 0.0]),
    ([1.0, -1.0], [0.6, 0.0]),
    ([0.4, -0.2], [-0.2, 0.7]),
];

/// The [`Part`]s of [`ENDS`] at an inside and an outside corner behind `wall`.
fn parts(wall: Wall) -> impl Iterator<Item = Part> {
    [-0.5, 0.5].into_iter().flat_map(move |slope| {
        ENDS.map(|(lower, upper)| Part {
            wall,
            slope,
            lower,
            upper,
        })
    })
}

/// Whether the edges at a corner of `part` are by turns and no crease of it is an outside edge.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn turns_alone(part: &Part) -> bool {
    part.by_turns() && part.upper[1] >= part.upper[0] && part.lower[1] <= part.lower[0]
}

fn still() -> Affine {
    Affine::rotation(p3([0.0; 3]), Vec3::new(0.0, 0.0, 1.0), 0.0).unwrap()
}

fn askew() -> Affine {
    Affine::rotation(p3([3.0, -7.0, 11.0]), Vec3::new(0.3, -0.5, 0.8), 0.7).unwrap()
}

/// `part`'s faces with a distance in `out` moved out by it, in that order or turned round.
fn moved(part: Part, b: &Brep, map: &Affine, out: Out, turn: bool, proofs: Proofs) -> Made {
    let mut asks: Vec<_> = (0..6)
        .filter(|&i| out[i] != 0.0)
        .map(|i| (part.face(b, i, map), mm(out[i])))
        .collect();
    asks.dedup_by_key(|a| a.0);
    if turn {
        asks.reverse();
    }
    with_cx(proofs, |cx| offset_faces(b, &asks, Join::Extend, cx))
        .map(|d| d.body)
        .map_err(|e| said(&e))
}

/// Which faces of `part` move together, as [`Out`] by 1: each alone (a flat end face's two
/// halves are one face), the two walls the same way and against each other, a wall and the end
/// face over the other.
fn picks(part: Part) -> Vec<Out> {
    let mut all = vec![
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, -1.0, 0.0, 0.0, 0.0, 0.0],
    ];
    #[allow(clippy::float_cmp)]
    let creased = |e: [f64; 2]| e[0] != e[1];
    if creased(part.lower) {
        all.push([0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        all.push([0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        all.push([1.0, 0.0, 0.0, 0.6, 0.0, 0.0]);
    }
    if creased(part.upper) {
        all.push([0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        all.push([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        all.push([1.0, 0.0, 0.0, 0.0, 0.0, 0.6]);
        all.push([0.0, 0.7, 0.0, 0.0, 1.0, 0.0]);
    }
    all
}

/// Each of [`picks`] out and in over the pin's sizes, the plain body and the turned one.
#[test]
fn creases_at_a_corner_stay_when_faces_beside_it_move() {
    let mut table = Table::default();
    for part in parts(Wall::Flat) {
        let b = part.body();
        table.case(
            &format!("{part:?}"),
            Ok(b.clone()),
            part.volume([0.0; 6]),
            b.faces().count(),
        );
        let map = askew();
        let bodies = [(b.clone(), still(), false), (turned(&b, &map), map, true)];
        for pick in picks(part) {
            for d in [-1.5, -0.3, 0.3, 1.5] {
                let out = pick.map(|p| p * d);
                for (b, map, turn) in &bodies {
                    let what = format!("{part:?} turned {turn} by {out:?}");
                    let made = moved(part, b, map, out, *turn, Proofs::Prove);
                    table.case(&what, made, part.volume(out), b.faces().count());
                }
            }
        }
    }
    table.done();
}

/// Under Sample, and, for a third of the picks of each body, with every face on a net.
#[test]
fn creases_at_a_corner_stay_on_nets_and_by_samples() {
    let mut table = Table::default();
    for (k, part) in parts(Wall::Flat).enumerate() {
        let b = part.body();
        let nets = on_nets(&b);
        for (i, pick) in picks(part).into_iter().enumerate() {
            for d in [-1.5, 1.5] {
                let out = pick.map(|p| p * d);
                for (on, b, proofs) in [
                    ("planes", &b, Proofs::Sample),
                    ("nets", &nets, Proofs::Sample),
                    ("nets", &nets, Proofs::Prove),
                ] {
                    if on == "nets" && !(i + k).is_multiple_of(3) {
                        continue;
                    }
                    let what = format!("{part:?} on {on}, {proofs:?}, by {out:?}");
                    let made = moved(part, b, &still(), out, false, proofs);
                    table.case(&what, made, part.volume(out), b.faces().count());
                }
            }
        }
    }
    table.done();
}

/// The first wall moved out 9 at an inside corner where the upper face falls 2.9 before the
/// crease: carried on to the walls' new corner at x = 38, that half lies below the lower face.
#[test]
fn a_crease_stays_where_a_steep_face_would_pass_the_corners_other_end() {
    let part = Part {
        wall: Wall::Flat,
        slope: -0.5,
        lower: [0.0, 0.0],
        upper: [-2.9, 0.1],
    };
    let b = part.body();
    let mut table = Table::default();
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let out = [9.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let made = moved(part, &b, &still(), out, false, proofs);
        table.case(
            &format!("{proofs:?}"),
            made,
            part.volume(out),
            b.faces().count(),
        );
    }
    table.done();
}

/// A wall moved as a direct edit moves it, along its normal and askew, where the edges are by
/// turns. Not asked: a wall whose other end meets an outside crease (`lower` [1, -1]), which the
/// edit pushes out as a prism, its lip past the crease; that is another rule's.
#[test]
fn creases_at_a_corner_stay_when_a_wall_is_shifted() {
    let mut table = Table::default();
    for part in parts(Wall::Flat).filter(turns_alone) {
        let b = part.body();
        for wall in [0, 1] {
            let n = v3(part.flat(wall).1);
            let n = n * (1.0 / n.length());
            for d in [-1.5, 1.5] {
                for by in [n * d, n * d + Vec3::new(0.0, 0.0, 0.8)] {
                    let mut out = [0.0; 6];
                    out[wall] = by.dot(n);
                    let f = part.face(&b, wall, &still());
                    let made = with_cx(Proofs::Prove, |cx| {
                        scx_offset::direct::move_faces(&b, &[f], Motion::Translate(by), cx)
                    });
                    let made = made.map(|d| d.body).map_err(|e| said(&e));
                    let what = format!("{part:?} wall {wall} by {by:?}");
                    table.case(&what, made, part.volume(out), b.faces().count());
                }
            }
        }
    }
    table.done();
}

/// The corners by turns with a cylinder for the first wall, which was built with a face run on past
/// the crease beside it and no word. Not asked: the second wall and the end face over the first
/// moved together, and a part with an outside crease at the other end.
#[test]
fn creases_at_a_corner_stay_beside_a_round_wall() {
    let mut table = Table::default();
    for wall in [Wall::Bulging(120.0), Wall::Hollow(120.0)] {
        for part in parts(wall).filter(turns_alone) {
            let b = part.body();
            table.case(
                &format!("{part:?}"),
                Ok(b.clone()),
                part.volume([0.0; 6]),
                b.faces().count(),
            );
            for pick in picks(part) {
                if pick[1] > 0.0 && pick[4] > 0.0 {
                    continue;
                }
                for d in [-1.5, -0.3, 0.3, 1.5] {
                    let out = pick.map(|p| p * d);
                    let what = format!("{part:?} by {out:?}");
                    let made = moved(part, &b, &still(), out, false, Proofs::Prove);
                    table.case(&what, made, part.volume(out), b.faces().count());
                }
            }
        }
    }
    table.done();
}

/// Each wall drafted 3 degrees each way about z = 0. With `t` the angle's tangent the first wall is
/// y = t z, and the front the lower (at an outside corner the higher) of it and the other wall's
/// line `w`; about the line `w` the other wall leans by `t sqrt(1 + slope^2)`. Over the height at x
/// the front adds up to a square in x between the crease and where the walls' crossing passes an
/// end face.
#[test]
fn creases_at_a_corner_stay_when_a_wall_beside_it_is_drafted() {
    let mut table = Table::default();
    for part in parts(Wall::Flat) {
        let b = part.body();
        for wall in [0, 1] {
            for (angle, proofs) in [
                (3.0_f64, Proofs::Prove),
                (-3.0, Proofs::Prove),
                (3.0, Proofs::Sample),
            ] {
                let angle = angle.to_radians();
                let f = part.face(&b, wall, &still());
                let z = Frame::new(
                    p3([0.0; 3]),
                    Vec3::new(0.0, 0.0, 1.0),
                    Vec3::new(1.0, 0.0, 0.0),
                );
                let neutral = Plane::new(z.unwrap());
                let made = with_cx(proofs, |cx| {
                    draft_faces(&b, &[f], &neutral, UnitVec3::Z, angle, cx)
                });
                let made = made.map(|d| d.body).map_err(|e| said(&e));
                let what = format!("{part:?} wall {wall} drafted {angle} {proofs:?}");
                let want = drafted(part, wall, tan(angle));
                table.case(&what, made, want, b.faces().count());
            }
        }
    }
    table.done();
}

/// The volume of `part` with a wall leaning by `t` ([`creases_at_a_corner_stay_when_a_wall_beside_it_is_drafted`]).
fn drafted(part: Part, wall: usize, t: f64) -> f64 {
    // the leaning wall less the standing one's line `w`: y = t z + base, against w
    let (t, base) = if wall == 0 {
        (t, 0.0)
    } else {
        (t * hypot(1.0, part.slope), part.slope)
    };
    let standing = part.slope - base;
    let inside = part.slope < 0.0;
    // front(x, z) = base (x - S) + the lower (higher) of t z and `w`
    let section = |x: f64| {
        let [_, low, high] = part.at(x, [0.0; 6]);
        let w = (if wall == 0 { standing } else { -base }) * (x - S);
        let lean = t * (high * high - low * low) / 2.0;
        let c = (w / t).clamp(low, high);
        let below = t * (c * c - low * low) / 2.0 + w * (high - c);
        let above = w * (c - low) + t * (high * high - c * c) / 2.0;
        let lower = if t > 0.0 { below } else { above };
        let front = if inside {
            lower
        } else {
            lean + w * (high - low) - lower
        };
        (BACK - base * (x - S)) * (high - low) - front
    };
    let m = if wall == 0 { part.slope } else { -part.slope };
    let mut cuts = vec![0.0, S, END];
    for (at, slopes) in [(0.0, part.lower), (40.0, part.upper)] {
        for (k, half) in slopes.into_iter().zip([0.0..S, S..END]) {
            let x = S + t * at / (m - t * k);
            if half.contains(&x) {
                cuts.push(x);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .map(|c| {
            (c[1] - c[0]) / 6.0
                * (section(c[0]) + 4.0 * section((c[0] + c[1]) / 2.0) + section(c[1]))
        })
        .sum()
}
