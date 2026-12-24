// Written for solidcorex. Apache-2.0.
//! XT streams made here node by node from the reference's figures, apart from the layouts the
//! reader uses, then built into bodies by `scx-cadir` and measured.

use core::f64::consts::PI;

use scx_brep::Document;
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_cadir::Gaps;
use scx_cadir_model::{CurveCarrier, SurfaceCarrier};
use scx_mass::{MassSpec, RelAccuracy, mass};
use scx_num::budget::Stop;
use scx_num::units::Length;
use scx_num::vector3d::Point3;
use scx_tess_model::Mesh;

use crate::exact::Exact;
use crate::guid::Guid;
use crate::write::{Content, Model, NewComponent, Options, write};
use crate::{File, Finding, JtError, Limits, Refusal, Structure, Unit, Unsupported, kinds};

const NULL: f64 = -3.14158e13;
type P = [f64; 3];
const X: P = [1.0, 0.0, 0.0];
const Z: P = [0.0, 0.0, 1.0];

// ---- Streams ----

/// Big-endian bytes.
#[derive(Clone, Default)]
struct Out(Vec<u8>);

impl Out {
    fn raw(mut self, b: &[u8]) -> Self {
        self.0.extend_from_slice(b);
        self
    }
    fn b(self, x: u8) -> Self {
        self.raw(&[x])
    }
    fn n(self, x: i16) -> Self {
        self.raw(&x.to_be_bytes())
    }
    fn d(self, x: i32) -> Self {
        self.raw(&x.to_be_bytes())
    }
    fn f(self, x: f64) -> Self {
        self.raw(&x.to_be_bytes())
    }
    fn v(self, p: P) -> Self {
        p.iter().fold(self, |o, &x| o.f(x))
    }
    /// A node's number.
    fn p(self, i: u32) -> Self {
        let i = i as i32;
        if i < 32767 {
            self.n((i + 1) as i16)
        } else {
            self.n(-((i % 32767 + 1) as i16)).n((i / 32767) as i16)
        }
    }
    /// As many null pointers.
    fn nulls(self, n: usize) -> Self {
        (0..n).fold(self, |o, _| o.p(0))
    }
    fn sign(self, with: bool) -> Self {
        self.b(if with { b'+' } else { b'-' })
    }
}

fn out() -> Out {
    Out::default()
}

#[derive(Clone)]
enum Geometry {
    Line(P, P),
    Circle(P, P, P, f64),
    Ellipse(P, P, P, [f64; 2]),
    /// Degree, points, weights, distinct knots and how often each counts.
    Spline(i16, Vec<P>, Option<Vec<f64>>, Vec<f64>, Vec<i16>),
    /// A piece of another curve between two parameters.
    Piece(Box<Geometry>, [P; 2], [f64; 2]),
    Intersection,
    Plane(P, P, P),
    Cylinder(P, P, P, f64),
    /// Point, axis, x, radius, half angle.
    Cone(P, P, P, f64, f64),
    Ball(P, f64),
    Ring(P, f64, f64),
    /// Degrees and counts in u and v, and points, v first; every knot at an end.
    Net([i16; 2], [usize; 2], Vec<P>),
}

/// An edge: its curve, whether they run alike, and its vertices.
struct NewEdge(Geometry, bool, Option<[usize; 2]>);

/// A face: its surface, the face's and the surface's sense, and loops of edges and senses.
struct NewFace(Geometry, [bool; 2], Vec<Vec<(usize, bool)>>);

struct Solid {
    points: Vec<P>,
    edges: Vec<NewEdge>,
    /// Shells of faces.
    shells: Vec<Vec<NewFace>>,
}

/// A stream being made.
struct Stream {
    body: Vec<u8>,
    next: u32,
    /// The numbers of nodes start here, past what one short holds where asked for.
    kind_seen: Vec<u16>,
    /// What to put after a node kind the first time it is met.
    own: Option<fn(u16) -> Vec<u8>>,
}

impl Stream {
    fn new(first: u32, own: Option<fn(u16) -> Vec<u8>>) -> Self {
        Self {
            body: Vec::new(),
            next: first,
            kind_seen: Vec::new(),
            own,
        }
    }

    fn number(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn node(&mut self, kind: i16, length: Option<usize>, index: u32, data: &Out) {
        let mut head = out().n(kind);
        if let Some(own) = self.own
            && !self.kind_seen.contains(&(kind as u16))
        {
            self.kind_seen.push(kind as u16);
            head = head.raw(&own(kind as u16));
        }
        if let Some(n) = length {
            head = head.d(n as i32);
        }
        self.body.extend_from_slice(&head.p(index).0);
        self.body.extend_from_slice(&data.0);
    }

    fn reals(&mut self, kind: i16, xs: &[f64]) -> u32 {
        let id = self.number();
        let data = xs.iter().fold(out(), |o, &x| o.f(x));
        self.node(kind, Some(xs.len()), id, &data);
        id
    }

    fn times(&mut self, xs: &[i16]) -> u32 {
        let id = self.number();
        let data = xs.iter().fold(out(), |o, &x| o.n(x));
        self.node(127, Some(xs.len()), id, &data);
        id
    }

    fn geometry(&mut self, g: &Geometry, with: bool) -> u32 {
        let id = self.number();
        let start = out().d(id as i32).nulls(5).sign(with);
        let flat = |all: &[P]| all.concat();
        let (kind, data) = match g {
            Geometry::Line(p, d) => (30, start.v(*p).v(*d)),
            Geometry::Circle(c, n, x, r) => (31, start.v(*c).v(*n).v(*x).f(*r)),
            Geometry::Ellipse(c, n, x, [a, b]) => (32, start.v(*c).v(*n).v(*x).f(*a).f(*b)),
            Geometry::Spline(degree, points, weights, knots, times) => {
                let all: Vec<f64> = match weights {
                    None => flat(points),
                    Some(w) => points
                        .iter()
                        .zip(w)
                        .flat_map(|(p, &w)| [p[0] * w, p[1] * w, p[2] * w, w])
                        .collect(),
                };
                let (v, t) = (self.reals(45, &all), self.times(times));
                let k = self.reals(128, knots);
                let nurbs = self.number();
                let rational = u8::from(weights.is_some());
                let data = out().n(*degree).d(points.len() as i32);
                let data = data.n(3 + i16::from(rational)).d(knots.len() as i32);
                let data = data.b(2).b(0).b(0).b(rational).b(2);
                self.node(136, None, nurbs, &data.p(v).p(t).p(k));
                (134, start.p(nurbs).p(0))
            }
            Geometry::Piece(basis, [a, b], [s, t]) => {
                let basis = self.geometry(basis, s < t);
                (133, start.p(basis).v(*a).v(*b).f(*s).f(*t))
            }
            Geometry::Intersection => (33, start.nulls(6)),
            Geometry::Plane(p, n, x) => (50, start.v(*p).v(*n).v(*x)),
            Geometry::Cylinder(p, a, x, r) => (51, start.v(*p).v(*a).f(*r).v(*x)),
            Geometry::Cone(p, a, x, r, angle) => {
                let (sin, cos) = scx_num::fmath::sin_cos(*angle);
                (52, start.v(*p).v(*a).f(*r).f(sin).f(cos).v(*x))
            }
            Geometry::Ball(c, r) => (53, start.v(*c).f(*r).v(Z).v(X)),
            Geometry::Ring(c, a, b) => (54, start.v(*c).v(Z).f(*a).f(*b).v(X)),
            Geometry::Net([du, dv], [nu, nv], points) => {
                let v = self.reals(45, &flat(points));
                let (tu, tv) = (self.times(&[du + 1; 2]), self.times(&[dv + 1; 2]));
                let k = self.reals(128, &[0.0, 1.0]);
                let nurbs = self.number();
                let data = out().b(0).b(0).n(*du).n(*dv).d(*nu as i32).d(*nv as i32);
                let data = data.b(2).b(2).d(2).d(2).b(0).b(0).b(0).b(2).n(3);
                self.node(126, None, nurbs, &data.p(v).p(tu).p(tv).p(k).p(k));
                (124, start.p(nurbs).p(0))
            }
        };
        self.node(kind, None, id, &data);
        id
    }

    /// The solid as body number 1, in the reference's order of fields.
    fn solid(&mut self, s: &Solid, kind: u8) {
        let points: Vec<u32> = s
            .points
            .iter()
            .map(|&p| {
                let (vertex, point) = (self.number(), self.number());
                self.node(29, None, point, &out().d(point as i32).nulls(4).v(p));
                let data = out().d(vertex as i32).nulls(4).p(point).f(NULL).p(1);
                self.node(18, None, vertex, &data);
                vertex
            })
            .collect();
        let edges: Vec<u32> = s.edges.iter().map(|_| self.number()).collect();
        // Each edge's two fins: the one that runs with it, then the other.
        let fins: Vec<[u32; 2]> = s
            .edges
            .iter()
            .map(|_| [self.number(), self.number()])
            .collect();
        for ((e, &id), fins) in s.edges.iter().zip(&edges).zip(&fins) {
            let curve = match &e.0 {
                // Nothing in the piece says which way: the basis curve does.
                piece @ Geometry::Piece(..) => self.geometry(piece, true),
                other => self.geometry(other, e.1),
            };
            let data = out().d(id as i32).p(0).f(NULL).p(fins[0]).nulls(2).p(curve);
            self.node(16, None, id, &data.nulls(3));
        }
        let shell_ids: Vec<u32> = s.shells.iter().map(|_| self.number()).collect();
        let (outside, region) = (self.number(), self.number());
        for (i, faces) in s.shells.iter().enumerate() {
            let shell = shell_ids[i];
            let face_ids: Vec<u32> = faces.iter().map(|_| self.number()).collect();
            let next = |ids: &[u32], k: usize| ids.get(k + 1).copied().unwrap_or(0);
            let data = out().d(shell as i32).nulls(2).p(next(&shell_ids, i));
            let data = data.p(face_ids[0]).nulls(2).p(region).p(0);
            self.node(13, None, shell, &data);
            for (k, NewFace(surface, [face_with, surface_with], loops)) in faces.iter().enumerate()
            {
                let id = face_ids[k];
                let surface = self.geometry(surface, *surface_with);
                let loop_ids: Vec<u32> = loops.iter().map(|_| self.number()).collect();
                for (m, ring) in loops.iter().enumerate() {
                    let used: Vec<u32> = ring
                        .iter()
                        .map(|&(e, with)| fins[e][usize::from(!with)])
                        .collect();
                    let data = out().d(loop_ids[m] as i32).p(0).p(used[0]).p(id);
                    self.node(15, None, loop_ids[m], &data.p(next(&loop_ids, m)));
                    for (n, &(e, with)) in ring.iter().enumerate() {
                        let after = used[(n + 1) % used.len()];
                        let before = used[(n + used.len() - 1) % used.len()];
                        let end = s.edges[e]
                            .2
                            .map_or(0, |ends| points[ends[usize::from(with)]]);
                        let data = out().p(0).p(loop_ids[m]).p(after).p(before).p(end);
                        let data = data.p(fins[e][usize::from(with)]).p(edges[e]);
                        self.node(17, None, used[n], &data.nulls(2).sign(with));
                    }
                }
                let data = out().d(id as i32).p(0).f(NULL).p(next(&face_ids, k)).p(0);
                let data = data.p(loop_ids.first().copied().unwrap_or(0)).p(shell);
                self.node(14, None, id, &data.p(surface).sign(*face_with).nulls(5));
            }
        }
        let data = out().d(outside as i32).p(0).p(1).p(region).nulls(2);
        self.node(19, None, outside, &data.b(b'V'));
        let inside = if kind == 1 { b'S' } else { b'V' };
        let data = out().d(region as i32).p(0).p(1).p(0).p(outside);
        self.node(19, None, region, &data.p(shell_ids[0]).b(inside));
        let data = out()
            .d(self.next as i32)
            .nulls(8)
            .f(1000.0)
            .f(1e-8)
            .nulls(3);
        let data = data
            .b(1)
            .p(0)
            .b(kind)
            .b(1)
            .nulls(6)
            .p(outside)
            .nulls(2)
            .d(0);
        self.node(12, None, 1, &data.nulls(4));
    }

    fn finish(self, schema: &str) -> Vec<u8> {
        let version = b": made by a test";
        let head = out().raw(b"PS\0\0").n(version.len() as i16).raw(version);
        let mut head = head.d(schema.len() as i32).raw(schema.as_bytes()).d(0);
        if self.own.is_some() {
            head = head.n(300);
        }
        head.raw(&self.body).n(1).p(0).0
    }
}

const SCHEMA: &str = "SCH_3210000_32101";

fn stream(s: &Solid) -> Vec<u8> {
    let mut out = Stream::new(2, None);
    out.solid(s, 1);
    out.finish(SCHEMA)
}

// ---- Files and measures ----

const SEGMENT: Guid = Guid(17, 0, 0, [1; 8]);

/// A file the crate wrote, with one more segment of type 17.
fn with_segment(file: &[u8], stream: &[u8]) -> Vec<u8> {
    let element = {
        let data = [&[1_u8, 0][..], &[0; 12], &[0]].concat();
        let mut data = [data, (stream.len() as i32).to_le_bytes().to_vec()].concat();
        data.extend_from_slice(stream);
        // No attributes on faces or edges.
        data.extend_from_slice(&[0; 8]);
        let mut out = (data.len() as i32).to_le_bytes().to_vec();
        out.extend_from_slice(&guid(kinds::XT));
        out.push(255);
        out.extend_from_slice(&1_i32.to_le_bytes());
        out.extend_from_slice(&data);
        out
    };
    let length = 24 + 9 + element.len();
    let mut segment = guid(SEGMENT);
    for x in [17, length as u32, 0, element.len() as u32 + 1] {
        segment.extend_from_slice(&x.to_le_bytes());
    }
    segment.push(1);
    segment.extend_from_slice(&element);

    // The contents move to the end, one entry longer.
    let entries = u32::from_le_bytes(file[109..113].try_into().unwrap());
    let mut out = file.to_vec();
    let offset = out.len() as u64;
    out.extend_from_slice(&segment);
    let contents = out.len() as u64;
    out.extend_from_slice(&(entries + 1).to_le_bytes());
    out.extend_from_slice(&file[113..113 + 32 * entries as usize]);
    out.extend_from_slice(&guid(SEGMENT));
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&(length as u32).to_le_bytes());
    out.extend_from_slice(&(17_u32 << 24).to_le_bytes());
    out[85..93].copy_from_slice(&contents.to_le_bytes());
    out
}

fn guid(g: Guid) -> Vec<u8> {
    let mut out = g.0.to_le_bytes().to_vec();
    out.extend_from_slice(&g.1.to_le_bytes());
    out.extend_from_slice(&g.2.to_le_bytes());
    out.extend_from_slice(&g.3);
    out
}

/// A file of one part with a mesh.
fn part_file(mesh: &Mesh, chord: f64) -> Vec<u8> {
    let content = Content::Part {
        mesh,
        chord: Some(Length::from_mm(chord)),
    };
    let model = Model {
        components: vec![NewComponent {
            name: "Part",
            colour: None,
            content,
        }],
    };
    write(&model, &Options::default()).unwrap()
}

fn read_in(stream: &[u8], unit: Unit) -> Result<Exact, JtError> {
    let bytes = with_segment(&part_file(&Mesh::default(), 0.1), stream);
    let limits = Limits::default();
    Exact::read(&File::open(&bytes, &limits)?, SEGMENT, unit, &limits)
}

fn read(stream: &[u8]) -> Result<Exact, JtError> {
    read_in(stream, Unit::Millimetre)
}

/// The volume and area of the one solid a model holds, every face built as written.
fn measure(exact: &Exact) -> [f64; 2] {
    let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
    let mut scratch = Scratch::default();
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let mut read = scx_cadir::read(&exact.model, Gaps::AsWritten, &mut cx).unwrap();
    let mut regions = read.bodies.remove(0).outcome.unwrap().regions;
    assert_eq!(regions.len(), 1);
    let region = regions.remove(0);
    assert!(region.refused.is_empty(), "{:?}", region.refused);
    let body = region.outcome.unwrap().body;
    let spec = MassSpec::new(RelAccuracy::new(1e-10).unwrap()).with_about(Point3::ORIGIN);
    let m = mass(&body, &spec, cx.scratch, &mut cx.budget(), cx.stop).unwrap();
    [m.volume, m.area]
}

fn assert_measures(solid: &Solid, volume: f64) {
    let [got, _] = measure(&read(&stream(solid)).unwrap());
    assert!((got - volume).abs() <= 1e-6 * volume, "{got} for {volume}");
}

// ---- Shapes ----

const fn corner([a, b, c]: P, i: usize) -> P {
    [
        if i & 1 == 0 { 0.0 } else { a },
        if i & 2 == 0 { 0.0 } else { b },
        if i & 4 == 0 { 0.0 } else { c },
    ]
}

fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn unit(a: P) -> P {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|x| x / l)
}

/// Each face's corners, counter-clockwise from outside; bits 0 to 2 are x, y and z.
const SIDES: [[usize; 4]; 6] = [
    [0, 2, 3, 1],
    [4, 5, 7, 6],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 4, 6, 2],
    [1, 3, 7, 5],
];

/// A block from the origin to `size`: planes and lines.
fn block(size: P) -> Solid {
    let mut edges = Vec::new();
    let mut ends: Vec<[usize; 2]> = Vec::new();
    let faces = SIDES
        .iter()
        .map(|side| {
            let ring = (0..4).map(|k| {
                let (a, b) = (side[k], side[(k + 1) % 4]);
                if let Some(e) = ends.iter().position(|&e| e == [b, a]) {
                    return (e, false);
                }
                let (p, q) = (corner(size, a), corner(size, b));
                // Every other line runs against its edge.
                let with = ends.len().is_multiple_of(2);
                let along = if with { less(q, p) } else { less(p, q) };
                edges.push(NewEdge(Geometry::Line(p, unit(along)), with, Some([a, b])));
                ends.push([a, b]);
                (ends.len() - 1, true)
            });
            let ring: Vec<_> = ring.collect();
            let [o, x, far] = [side[0], side[1], side[3]].map(|i| corner(size, i));
            let (x, y) = (unit(less(x, o)), unit(less(far, o)));
            let n = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            // Senses that are both against say the same as both with.
            NewFace(Geometry::Plane(o, n, x), [false, false], vec![ring])
        })
        .collect();
    Solid {
        points: (0..8).map(|i| corner(size, i)).collect(),
        edges,
        shells: vec![faces],
    }
}

/// A round between circles of radius `low` at z = 0 and `high` at z = `h`, without vertices.
fn round(low: f64, high: f64, h: f64, side: NewFace) -> Solid {
    let circle = |z: f64, r: f64| Geometry::Circle([0.0, 0.0, z], Z, X, r);
    let plane = |z: f64| Geometry::Plane([0.0, 0.0, z], Z, X);
    let NewFace(side, senses, _) = side;
    Solid {
        points: vec![],
        edges: vec![
            NewEdge(circle(0.0, low), true, None),
            NewEdge(circle(h, high), true, None),
        ],
        shells: vec![vec![
            NewFace(plane(0.0), [false, true], vec![vec![(0, false)]]),
            NewFace(plane(h), [true, true], vec![vec![(1, true)]]),
            NewFace(side, senses, vec![vec![(0, true)], vec![(1, false)]]),
        ]],
    }
}

fn cylinder() -> Solid {
    let side = Geometry::Cylinder([0.0; 3], Z, X, 10.0);
    round(10.0, 10.0, 30.0, NewFace(side, [true, true], vec![]))
}

/// The frustum from radius 10 at z = 0 to 5 at z = 20: the axis points to the tip.
fn frustum(with: bool) -> Solid {
    let angle = scx_num::fmath::atan2(5.0, 20.0);
    let side = Geometry::Cone([0.0; 3], Z, X, 10.0, angle);
    round(10.0, 5.0, 20.0, NewFace(side, [with, true], vec![]))
}

fn whole(surface: Geometry, out: bool) -> Vec<NewFace> {
    vec![NewFace(surface, [out, true], vec![])]
}

// ---- Tests ----

#[test]
fn a_block_has_its_size_in_every_unit() {
    let block = block([20.0, 10.0, 5.0]);
    let bytes = stream(&block);
    let exact = read(&bytes).unwrap();
    let [volume, area] = measure(&exact);
    assert!((volume - 1000.0).abs() < 1e-9 && (area - 700.0).abs() < 1e-9);
    let counts = [
        exact.model.faces.len(),
        exact.model.edges.len(),
        exact.model.vertices.len(),
        exact.face_groups.len(),
    ];
    assert_eq!(counts, [6, 12, 8, 6]);
    let inches = read_in(&bytes, Unit::Inch).unwrap();
    let want = 1000.0 * 25.4 * 25.4 * 25.4;
    assert!((measure(&inches)[0] - want).abs() < 1e-6 * want);
}

#[test]
fn cylinders_cones_balls_and_rings_have_their_volumes() {
    assert_measures(&cylinder(), PI * 100.0 * 30.0);
    let frustum_volume = PI * 20.0 / 3.0 * (100.0 + 50.0 + 25.0);
    // The description's cone has its natural normal inwards; the loops settle the face's side
    // for a stream that takes it outwards too.
    for with in [false, true] {
        assert_measures(&frustum(with), frustum_volume);
    }
    let alone = |surface| Solid {
        points: vec![],
        edges: vec![],
        shells: vec![whole(surface, true)],
    };
    let ball = alone(Geometry::Ball([1.0, 2.0, 3.0], 10.0));
    assert_measures(&ball, 4000.0 * PI / 3.0);
    let ring = alone(Geometry::Ring([1.0, 2.0, 3.0], 20.0, 5.0));
    assert_measures(&ring, 2.0 * PI * PI * 20.0 * 25.0);
}

#[test]
fn splines_and_pieces_of_curves_bound_a_block() {
    let size = [20.0, 10.0, 5.0];
    let mut solid = block(size);
    for (i, edge) in solid.edges.iter_mut().enumerate() {
        let NewEdge(curve, with, Some([a, b])) = edge else {
            panic!("an edge between corners");
        };
        let (a, b) = (corner(size, *a), corner(size, *b));
        let (from, to) = if *with { (a, b) } else { (b, a) };
        let middle = [0, 1, 2].map(|i| f64::midpoint(from[i], to[i]));
        let length = less(to, from).iter().map(|x| x.abs()).sum::<f64>();
        *curve = match i % 3 {
            0 => Geometry::Spline(
                2,
                vec![from, middle, to],
                Some(vec![1.0, 2.0, 1.0]),
                vec![0.0, 3.0],
                vec![3, 3],
            ),
            1 => {
                let Geometry::Line(_, d) = *curve else {
                    panic!("a line");
                };
                let ends = if *with { [0.0, length] } else { [length, 0.0] };
                Geometry::Piece(Box::new(Geometry::Line(from, d)), [a, b], ends)
            }
            _ => Geometry::Spline(1, vec![from, to], None, vec![0.0, 1.0], vec![2, 2]),
        };
    }
    // The top as a net of three rows of two points: u along x, v along y, its normal up.
    let net = [0.0, 10.0, 20.0]
        .iter()
        .flat_map(|&x| [[x, 0.0, 5.0], [x, 10.0, 5.0]])
        .collect();
    solid.shells[0][1].0 = Geometry::Net([2, 1], [3, 2], net);
    let exact = read(&stream(&solid)).unwrap();
    let nets = exact.model.surfaces.iter();
    let nets = nets.filter(|s| matches!(s.carrier, SurfaceCarrier::Nurbs(_)));
    assert_eq!(nets.count(), 1);
    let splines = exact.model.curves.iter();
    let splines = splines.filter(|c| matches!(c.carrier, CurveCarrier::Nurbs(_)));
    assert_eq!(splines.count(), 8);
    let [volume, area] = measure(&exact);
    assert!((volume - 1000.0).abs() < 1e-6, "{volume}");
    assert!((area - 700.0).abs() < 1e-6, "{area}");
}

#[test]
fn an_ellipse_bounds_a_cylinder_cut_aslant() {
    // The cylinder of radius 10 under the plane z = 30 + x.
    let mut solid = cylinder();
    let half = 0.5_f64.sqrt();
    let (centre, x, n) = ([0.0, 0.0, 30.0], [half, 0.0, half], [-half, 0.0, half]);
    solid.edges[1].0 = Geometry::Ellipse(centre, n, x, [10.0 / half, 10.0]);
    solid.shells[0][1].0 = Geometry::Plane(centre, n, x);
    assert_measures(&solid, PI * 100.0 * 30.0);
}

#[test]
fn a_hole_inside_a_solid_is_found_whichever_shell_comes_first() {
    let mut solid = block([40.0, 40.0, 40.0]);
    let hole = whole(Geometry::Ball([20.0; 3], 10.0), false);
    solid.shells.insert(0, hole);
    let volume = 64000.0 - 4000.0 * PI / 3.0;
    assert_measures(&solid, volume);
    solid.shells.swap(0, 1);
    assert_measures(&solid, volume);
}

#[test]
fn the_exact_cylinder_and_its_mesh_differ_by_no_more_than_the_stated_tolerance() {
    // The mesh of 72 sides: its flats are 10 (1 - cos 2.5°) inside the cylinder.
    let n = 72_u32;
    let at = |i: u32, z: f64| {
        let turn = (f64::from(i) * 5.0).to_radians();
        let (sin, cos) = scx_num::fmath::sin_cos(turn);
        Point3::new(10.0 * cos, 10.0 * sin, z)
    };
    let positions = (0..n)
        .map(|i| at(i, 0.0))
        .chain((0..n).map(|i| at(i, 30.0)));
    let mut mesh = Mesh {
        positions: positions.collect(),
        ..Mesh::default()
    };
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.triangles.extend([[i, j, n + j], [i, n + j, n + i]]);
        if i > 0 && j > 0 {
            mesh.triangles.extend([[0, j, i], [n, n + i, n + j]]);
        }
    }
    let chord = 10.0 * (1.0 - scx_num::fmath::cos(2.5_f64.to_radians())) + 1e-9;
    let bytes = with_segment(&part_file(&mesh, chord), &stream(&cylinder()));
    let limits = Limits::default();
    let file = File::open(&bytes, &limits).unwrap();
    let structure = Structure::read(&file, &limits).unwrap();
    let part = &structure.components[0];
    let exact = Exact::read(&file, SEGMENT, part.unit.unwrap(), &limits).unwrap();
    assert_eq!(exact.compare(part), None);
    // Each triangle, over a grid of points, lies as near to a face of the exact shape.
    let away = |p: Point3| {
        let of = |s: &scx_cadir_model::Surface| match &s.carrier {
            SurfaceCarrier::Plane { frame } => (p.z - frame.origin[2]).abs(),
            SurfaceCarrier::Cylinder { radius, .. } => (p.x.hypot_(p.y) - radius).abs(),
            other => panic!("{other:?}"),
        };
        exact.model.surfaces.iter().map(of).fold(f64::MAX, f64::min)
    };
    let mut worst = 0.0_f64;
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        for i in 0..=8 {
            for j in 0..=8 - i {
                let (s, t) = (f64::from(i) / 8.0, f64::from(j) / 8.0);
                worst = worst.max(away(a + (b - a) * s + (c - a) * t));
            }
        }
    }
    assert!(worst <= chord, "{worst} for {chord}");
    // And it is no looser than it has to be.
    assert!(worst >= 0.99 * chord, "{worst} for {chord}");
    let [volume, _] = measure(&exact);
    assert!((volume - 3000.0 * PI).abs() < 1e-6 && volume > 9412.820);

    // The same numbers taken as inches do not fit the mesh.
    let inches = Exact::read(&file, SEGMENT, Unit::Inch, &limits).unwrap();
    assert_eq!(inches.compare(part), Some(Finding::ExactDiffers));
}

trait Hypot {
    fn hypot_(self, other: f64) -> f64;
}

impl Hypot for f64 {
    fn hypot_(self, other: f64) -> f64 {
        scx_num::fmath::hypot(self, other)
    }
}

#[test]
fn a_surface_or_curve_not_read_stands_with_its_name() {
    let mut solid = block([1.0; 3]);
    solid.edges[0].0 = Geometry::Intersection;
    let exact = read(&stream(&solid)).unwrap();
    let other = CurveCarrier::Other {
        kind: "intersection of two surfaces".to_owned(),
    };
    assert!(exact.model.curves.iter().any(|c| c.carrier == other));
}

#[test]
fn large_node_numbers_read() {
    let mut s = Stream::new(32_700, None);
    s.solid(&block([20.0, 10.0, 5.0]), 1);
    let [volume, _] = measure(&read(&s.finish(SCHEMA)).unwrap());
    assert!((volume - 1000.0).abs() < 1e-9);
}

/// A short text.
fn short(t: &str) -> Vec<u8> {
    [&[t.len() as u8], t.as_bytes()].concat()
}

#[test]
fn a_stream_that_describes_its_nodes_reads() {
    fn own(kind: u16) -> Vec<u8> {
        match kind {
            // The point as a kind the base schema does not have.
            29 => {
                let mut out = vec![6];
                out.extend(short("POINT"));
                out.extend(short("Point"));
                let int = [0, 0, 0, 1];
                out.extend([short("node_id"), int.to_vec(), short("d")].concat());
                for name in ["attributes_groups", "owner", "next", "previous"] {
                    // Of class 1019, one value.
                    out.extend([short(name), vec![0x03, 0xfb, 0, 1]].concat());
                }
                out.extend([short("pvec"), int.to_vec(), short("v")].concat());
                out
            }
            // The body: a field gone, one described, the rest as they were.
            12 => {
                let mut out = vec![32, b'D', b'C', b'C', b'C', b'I'];
                out.extend([short("surface"), vec![0x03, 0xee, 0, 1]].concat());
                out.extend([b'C'; 28]);
                out.push(b'Z');
                out
            }
            _ => vec![0xff],
        }
    }
    let mut s = Stream::new(2, Some(own));
    s.solid(&block([20.0, 10.0, 5.0]), 1);
    let good = s.finish("SCH_3100000_31000_13006");
    let [volume, _] = measure(&read(&good).unwrap());
    assert!((volume - 1000.0).abs() < 1e-9);
    // One field fewer than the reference's body has: which one stayed is not known.
    let at = good.windows(3).rposition(|w| w == b"CCZ").unwrap();
    let mut less = good;
    less.remove(at);
    let count = less.windows(4).position(|w| w == [32, b'D', b'C', b'C']);
    less[count.unwrap()] = 31;
    assert_eq!(read(&less), Err(Unsupported::Schema.into()));
}

#[test]
fn streams_that_are_not_read_say_why() {
    let good = stream(&cylinder());
    let mut text = good.clone();
    text[0] = b'T';
    assert_eq!(read(&text), Err(Unsupported::Encoding.into()));
    let mut wire = Stream::new(2, None);
    wire.solid(&cylinder(), 2);
    let wire = wire.finish(SCHEMA);
    assert_eq!(read(&wire), Err(Unsupported::BodyKind.into()));
    // A field more at every node than this reader knows.
    let mut other = Stream::new(2, None);
    other.node(16, None, 2, &out().raw(&[0; 7]));
    let other = other.finish("SCH_1000000_10000");
    assert_eq!(read(&other), Err(Unsupported::Schema.into()));

    // The part's scale: an attribute of the kind 8051.
    let mut scaled = Stream::new(2, None);
    scaled.solid(&cylinder(), 1);
    let [kind, values, attribute] = [scaled.number(), scaled.number(), scaled.number()];
    let data = out().nulls(2).d(8051).raw(&[0; 8]).p(0).raw(&[0; 14]).b(1);
    scaled.node(80, Some(1), kind, &data);
    scaled.node(82, Some(1), values, &out().d(3));
    let data = out().d(9).p(kind).p(1).nulls(4).p(values);
    scaled.node(81, Some(1), attribute, &data);
    let scaled = read(&scaled.finish(SCHEMA));
    assert_eq!(scaled, Err(Unsupported::ScaleFactor.into()));

    // A node that stands twice.
    let mut twice = Stream::new(2, None);
    twice.node(127, Some(0), 5, &out());
    twice.node(127, Some(0), 5, &out());
    assert_eq!(read(&twice.finish(SCHEMA)), Err(Refusal::Node(5).into()));
}

#[test]
fn a_stream_cut_off_or_changed_anywhere_does_not_panic() {
    let mut solid = frustum(true);
    let round = vec![[10.0, 0.0, 0.0], [10.0, 9.0, 0.0], [0.0, 9.0, 0.0]];
    solid.edges[0].0 = Geometry::Spline(2, round, None, vec![0.0, 1.0], vec![3, 3]);
    let good = stream(&solid);
    for end in 0..good.len() {
        assert!(read(&good[..end]).is_err(), "{end}");
    }
    for at in 0..good.len() {
        for value in [0, 1, 0x7f, 0x80, 0xff] {
            let mut bytes = good.clone();
            bytes[at] = value;
            // Either answer will do; a panic will not.
            drop(read(&bytes));
        }
    }
}
