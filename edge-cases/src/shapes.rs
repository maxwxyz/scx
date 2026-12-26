//! Bodies from plain numbers and the operations on them, every error kept as scx words it.

use std::fmt::Debug;

use scx_blend::{BlendAsk, Chamfer, Size, blend};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document, Edge, EdgeId, EdgeShape, Entity, FaceId};
use scx_make::loft::{Loft, Section as LoftSection, loft};
use scx_make::{PathFrame, Shape, Span, Turn};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::{Frame, Sense};
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, UnitVec3, Vec3};
use scx_offset::Join;
use scx_planar::{Region, Segment};
use scx_surface::blend::Section;
use scx_surface::frames::{Path, Piece};
use scx_surface::{Plane, Surface};

use crate::{Fail, R, setup};

pub use core::f64::consts::PI;

pub fn mm(v: f64) -> Length {
    Length::from_mm(v)
}
pub fn p3(p: [f64; 3]) -> Point3 {
    Point3::new(p[0], p[1], p[2])
}
pub fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// Whether operations may decide by samples where a proof is not had ([`Proofs::Sample`]):
/// asked for by the environment variable `EDGE_CASES_PROOFS=sample`, so that each case's own
/// process has it too. scx's default is to prove.
pub fn sampling() -> bool {
    std::env::var("EDGE_CASES_PROOFS").is_ok_and(|v| v == "sample")
}

/// Runs `f` on a fresh context with the default settings, or with samples ([`sampling`]).
pub fn with<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let doc = Document::default();
    if sampling() {
        let settings = Settings::new().with_proofs(Proofs::Sample);
        let (mut scratch, stop) = (Scratch::new(), Stop::new());
        return f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace));
    }
    proving(f)
}

/// Runs `f` on a fresh context with the default settings, whatever is asked for.
pub fn proving<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let doc = Document::default();
    let mut own = PlainCx::new();
    f(&mut own.cx(&doc))
}

pub fn fail<E: Debug>(step: &str, kind: impl Debug, e: E) -> Fail {
    Fail { step: step.into(), kind: format!("{kind:?}"), text: format!("{e:?}") }
}

/// A frame at `o` with axis `z`, its x axis (a cylinder's seam) turned `deg` about `z`.
pub fn frame(o: [f64; 3], z: [f64; 3], deg: f64) -> Frame {
    let zv = v3(z);
    let l = zv.length();
    let (a, b, c) = (z[0] / l, z[1] / l, z[2] / l);
    // x at 0 degrees: world x for a vertical axis, else z cross the axis
    let x0 = if a.hypot(b) < 1e-12 { [1.0, 0.0, 0.0] } else { let h = a.hypot(b); [-b / h, a / h, 0.0] };
    let y0 = [b * x0[2] - c * x0[1], c * x0[0] - a * x0[2], a * x0[1] - b * x0[0]];
    let (s, k) = deg_sin_cos(deg);
    let x = [k * x0[0] + s * y0[0], k * x0[1] + s * y0[1], k * x0[2] + s * y0[2]];
    Frame::new(p3(o), zv, v3(x)).expect("frame")
}

/// Sine and cosine of an angle in degrees, exact at the quarter turns.
pub fn deg_sin_cos(deg: f64) -> (f64, f64) {
    match deg.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => d.to_radians().sin_cos(),
    }
}

pub fn at(o: [f64; 3]) -> Frame {
    frame(o, [0.0, 0.0, 1.0], 0.0)
}

pub fn bx(o: [f64; 3], size: [f64; 3]) -> R<Brep> {
    block_in(&at(o), size)
}
pub fn block_in(f: &Frame, size: [f64; 3]) -> R<Brep> {
    with(|cx| scx_make::block(f, size.map(mm), cx)).map(|m| m.body).map_err(|e| fail("block", e.kind(), e))
}
/// A cylinder standing at `o` along z, its seam at `seam` degrees.
pub fn cyl(o: [f64; 3], r: f64, h: f64, seam: f64) -> R<Brep> {
    cyl_in(&frame(o, [0.0, 0.0, 1.0], seam), r, h)
}
pub fn cyl_in(f: &Frame, r: f64, h: f64) -> R<Brep> {
    with(|cx| scx_make::cylinder(f, mm(r), mm(h), cx)).map(|m| m.body).map_err(|e| fail("cylinder", e.kind(), e))
}
pub fn cone_in(f: &Frame, r0: f64, r1: f64, h: f64) -> R<Brep> {
    with(|cx| scx_make::cone(f, [mm(r0), mm(r1)], mm(h), cx)).map(|m| m.body).map_err(|e| fail("cone", e.kind(), e))
}
pub fn sphere_in(f: &Frame, r: f64) -> R<Brep> {
    with(|cx| scx_make::sphere(f, mm(r), cx)).map(|m| m.body).map_err(|e| fail("sphere", e.kind(), e))
}
pub fn torus_in(f: &Frame, big: f64, small: f64) -> R<Brep> {
    with(|cx| scx_make::torus(f, mm(big), mm(small), cx)).map(|m| m.body).map_err(|e| fail("torus", e.kind(), e))
}

fn op(a: &Brep, b: &Brep, o: BooleanOp, step: &str) -> R<Brep> {
    with(|cx| boolean(a, b, o, cx)).map(|d| d.body).map_err(|e| fail(step, e.kind(), e))
}
pub fn union(a: &Brep, b: &Brep) -> R<Brep> {
    op(a, b, BooleanOp::Union, "union")
}
pub fn cut(a: &Brep, b: &Brep) -> R<Brep> {
    op(a, b, BooleanOp::Subtract, "subtract")
}
pub fn common(a: &Brep, b: &Brep) -> R<Brep> {
    op(a, b, BooleanOp::Intersect, "intersect")
}

// ---- profiles ----

pub fn p2(p: [f64; 2]) -> Point2 {
    Point2::new(p[0], p[1])
}
pub fn line(a: [f64; 2], b: [f64; 2]) -> Segment {
    Segment::line(p2(a), p2(b))
}
/// The arc about `c` from `a` to `b`, counter-clockwise when `ccw`.
pub fn arc(c: [f64; 2], a: [f64; 2], b: [f64; 2], ccw: bool) -> Segment {
    Segment::arc(p2(c), p2(a), p2(b), if ccw { Sense::Forward } else { Sense::Reversed })
}
pub fn circle(c: [f64; 2], r: f64) -> Segment {
    Segment::circle(p2(c), r, Sense::Forward)
}
/// A whole circle whose joint stands at `deg`.
pub fn circle_at(c: [f64; 2], r: f64, deg: f64) -> Segment {
    let (s, k) = deg_sin_cos(deg);
    Segment::circle_seamed_at(p2(c), r, p2([c[0] + r * k, c[1] + r * s]), Sense::Forward).expect("circle")
}
pub fn polygon(pts: &[[f64; 2]]) -> Vec<Segment> {
    (0..pts.len()).map(|i| line(pts[i], pts[(i + 1) % pts.len()])).collect()
}
pub fn region(outer: Vec<Segment>, holes: Vec<Vec<Segment>>) -> R<Region> {
    Region::new(outer, holes, Document::default().resolution()).map_err(|e| fail("region", "Planar", e))
}

pub fn extrude(outer: Vec<Segment>, holes: Vec<Vec<Segment>>, f: &Frame, h: [f64; 2]) -> R<Brep> {
    let g = region(outer, holes)?;
    with(|cx| scx_make::extrude(&g, f, Span::new(mm(h[0]), mm(h[1])), cx))
        .map(|m| m.body)
        .map_err(|e| fail("extrude", e.kind(), e))
}
/// Extrusion with leaning walls; a positive angle as scx-taper reads it.
pub fn tapered(outer: Vec<Segment>, holes: Vec<Vec<Segment>>, h: f64, deg: f64) -> R<Brep> {
    let g = region(outer, holes)?;
    let t = scx_taper::Taper::new(deg.to_radians(), scx_planar::Corner::Extend);
    with(|cx| scx_taper::extrude(&g, &at([0.0; 3]), scx_taper::Span::new(mm(0.0), mm(h)), t, cx))
        .map(|m| m.body)
        .map_err(|e| fail("taper", e.kind(), e))
}
/// The profile (x: distance from the axis, y: height) turned about world z, starting at `seam`
/// degrees; `sweep` the angle in degrees, 360 for a whole turn.
pub fn revolve(outer: Vec<Segment>, holes: Vec<Vec<Segment>>, seam: f64, sweep: f64) -> R<Brep> {
    let g = region(outer, holes)?;
    let (s, k) = deg_sin_cos(seam);
    // the profile's plane: x away from the axis, y along world z
    let f = Frame::new(p3([0.0; 3]), v3([s, -k, 0.0]), v3([k, s, 0.0])).expect("frame");
    let turn = if sweep >= 360.0 { Turn::Full } else { Turn::Partial { from: 0.0, to: sweep.to_radians() } };
    with(|cx| scx_make::revolve(&g, &f, turn, cx)).map(|m| m.body).map_err(|e| fail("revolve", e.kind(), e))
}

// ---- sweeps and lofts ----

pub fn pl(a: [f64; 3], b: [f64; 3]) -> Piece {
    Piece::Line { from: p3(a), to: p3(b) }
}
pub fn pa(centre: [f64; 3], axis: [f64; 3], start: [f64; 3], deg: f64) -> Piece {
    Piece::Arc { centre: p3(centre), axis: v3(axis).normalized().expect("axis"), start: p3(start), angle: deg.to_radians() }
}
pub fn sweep(outer: Vec<Segment>, plane: &Frame, path: &[Piece]) -> R<Brep> {
    sweep_shaped(outer, plane, path, Shape::PLAIN)
}
/// The same through `scx_paths`, which skins a path the exact walls refuse.
pub fn sweep_points(outer: Vec<Segment>, plane: &Frame, points: &[[f64; 3]]) -> R<Brep> {
    let g = region(outer, Vec::new())?;
    let path = scx_paths::PointPath::polyline(points.iter().map(|&p| p3(p)).collect());
    let mut budget = Budget::unlimited();
    with(|cx| scx_paths::sweep_point_path(&g, plane, &path, &PathFrame::Shaped(Shape::PLAIN), cx, &mut budget))
        .map(|m| m.body)
        .map_err(|e| fail("sweep along points", "PathSweep", e))
}
pub fn sweep_shaped(outer: Vec<Segment>, plane: &Frame, path: &[Piece], shape: Shape) -> R<Brep> {
    let g = region(outer, Vec::new())?;
    let p = Path::new(path, Document::default().resolution()).map_err(|e| fail("path", "Path", e))?;
    with(|cx| scx_make::sweep(&g, plane, &p, &PathFrame::Shaped(shape), cx))
        .map(|m| m.body)
        .map_err(|e| fail("sweep", e.kind(), e))
}
pub fn lofted(sections: Vec<(Frame, Vec<Segment>)>) -> R<Brep> {
    let s: Vec<LoftSection> = sections.into_iter().map(|(f, g)| LoftSection::new(f, g)).collect();
    with(|cx| loft(&s, &Loft::new(), cx)).map(|m| m.body).map_err(|e| fail("loft", e.kind(), e))
}
pub fn loft_to_point(outer: Vec<Segment>, f: &Frame, apex: [f64; 3]) -> R<Brep> {
    with(|cx| scx_paths::loft_to_point(&outer, f, p3(apex), cx, &mut Budget::unlimited()))
        .map(|m| m.body)
        .map_err(|e| fail("loft to point", "Helix", e))
}

// ---- picks ----

pub fn points_on(e: &Edge<'_>, n: usize) -> Vec<[f64; 3]> {
    match e.shape() {
        EdgeShape::Curve { curve, interval } => (0..=n)
            .map(|i| {
                let p = curve.point(interval.min() + interval.length() * (i as f64) / (n as f64));
                [p.x, p.y, p.z]
            })
            .collect(),
        EdgeShape::Collapsed => Vec::new(),
    }
}
/// A seam: one face on both sides.
pub fn is_seam(e: &Edge<'_>) -> bool {
    let mut fs = e.fins().map(|f| f.face);
    fs.next().is_some_and(|f0| fs.all(|f| f == f0))
}
/// The edges, seams left out, all of whose points pass `on`; at least one.
pub fn edges_where(b: &Brep, on: impl Fn([f64; 3]) -> bool) -> R<Vec<EdgeId>> {
    let v: Vec<EdgeId> = b
        .edges()
        .filter(|e| !is_seam(e))
        .filter(|e| {
            let p = points_on(e, 12);
            !p.is_empty() && p.into_iter().all(&on)
        })
        .map(|e| e.id())
        .collect();
    if v.is_empty() { setup("no edge there") } else { Ok(v) }
}
/// The edge passing nearest `p` (within 1e-3), seams left out.
pub fn edge_at(b: &Brep, p: [f64; 3]) -> R<EdgeId> {
    edge_near(b, p, 1e-3)
}
/// The edge passing nearest `p`, within `most`, seams left out.
pub fn edge_near(b: &Brep, p: [f64; 3], most: f64) -> R<EdgeId> {
    let near = |e: &Edge<'_>| -> f64 {
        let EdgeShape::Curve { curve, interval } = e.shape() else { return f64::INFINITY };
        let d = |t: f64| (curve.point(t) - p3(p)).length();
        let n = 256;
        let t = |i: usize| interval.min() + interval.length() * i as f64 / n as f64;
        let i = (0..=n).min_by(|&a, &b| d(t(a)).total_cmp(&d(t(b)))).unwrap_or(0);
        let (mut lo, mut hi) = (t(i.saturating_sub(1)), t((i + 1).min(n)));
        for _ in 0..80 {
            let (a, b) = (lo + 0.382 * (hi - lo), hi - 0.382 * (hi - lo));
            if d(a) < d(b) { hi = b } else { lo = a }
        }
        d(0.5 * (lo + hi)).min(d(t(i)))
    };
    let best = b.edges().filter(|e| !is_seam(e)).map(|e| (near(&e), e.id())).min_by(|a, b| a.0.total_cmp(&b.0));
    match best {
        Some((d, e)) if d < most => Ok(e),
        other => setup(format!("no edge at {p:?}: {other:?}")),
    }
}
/// The face passing nearest `p` (within 1e-3 mm).
pub fn face_at(b: &Brep, p: [f64; 3]) -> R<FaceId> {
    face_near(b, p, 1e-3)
}
pub fn face_near(b: &Brep, p: [f64; 3], most: f64) -> R<FaceId> {
    let all: Vec<FaceId> = b.faces().map(|f| f.id()).collect();
    let near = scx_bodyq::closest_to_point(b, &all, &[], p3(p), &mut Budget::unlimited(), &Stop::new())
        .map_err(|e| fail("pick", "Bodyq", e))?;
    match near {
        Some(n) if n.distance.mm() < most => match n.member {
            Entity::Face(f) => Ok(f),
            _ => setup("not a face"),
        },
        _ => setup(format!("no face at {p:?}")),
    }
}
pub fn faces_where(b: &Brep, on: impl Fn(&Surface) -> bool) -> Vec<FaceId> {
    b.faces().filter(|f| on(f.surface())).map(|f| f.id()).collect()
}

// ---- finishing ----

pub fn round(b: &Brep, edges: Vec<EdgeId>, r: f64) -> R<Brep> {
    blends(b, &[BlendAsk { edges, size: Size::Radius(mm(r)), section: Section::Circle }])
}
pub fn rounds(b: &Brep, asks: Vec<(Vec<EdgeId>, f64)>) -> R<Brep> {
    let asks: Vec<BlendAsk> = asks
        .into_iter()
        .map(|(edges, r)| BlendAsk { edges, size: Size::Radius(mm(r)), section: Section::Circle })
        .collect();
    blends(b, &asks)
}
pub fn chamfer(b: &Brep, edges: Vec<EdgeId>, c: f64) -> R<Brep> {
    blends(b, &[BlendAsk { edges, size: Size::Chamfer(Chamfer::Equal(mm(c))), section: Section::Chord }])
}
pub fn blends(b: &Brep, asks: &[BlendAsk]) -> R<Brep> {
    with(|cx| blend(b, asks, cx)).map(|d| d.done.body).map_err(|e| fail("blend", e.kind(), e))
}
/// Shell with the given faces open, the wall inside the body where `wall` is positive
/// (scx-offset's sign is the other way).
pub fn shell(b: &Brep, open: &[FaceId], wall: f64) -> R<Brep> {
    shell_join(b, open, wall, Join::Extend)
}
pub fn shell_join(b: &Brep, open: &[FaceId], wall: f64, join: Join) -> R<Brep> {
    with(|cx| scx_offset::shell(b, open, mm(-wall), join, cx)).map(|d| d.body).map_err(|e| fail("shell", e.kind(), e))
}
pub fn offset(b: &Brep, faces: &[FaceId], by: f64) -> R<Brep> {
    let asks: Vec<_> = faces.iter().map(|&f| (f, mm(by))).collect();
    with(|cx| scx_offset::offset_faces(b, &asks, Join::Extend, cx)).map(|d| d.body).map_err(|e| fail("offset", e.kind(), e))
}
pub fn offset_all(b: &Brep, by: f64) -> R<Brep> {
    let all: Vec<FaceId> = b.faces().map(|f| f.id()).collect();
    offset(b, &all, by)
}
/// Drafts `faces` about the plane at height `z0`, pull +z.
pub fn draft(b: &Brep, faces: &[FaceId], z0: f64, deg: f64) -> R<Brep> {
    let f = at([0.0, 0.0, z0]);
    let pull = UnitVec3::Z;
    with(|cx| scx_local::draft_faces(b, faces, &Plane::new(f), pull, deg.to_radians(), cx))
        .map(|d| d.body)
        .map_err(|e| fail("draft", e.kind(), e))
}

// ---- motions ----

pub fn affine(origin: [f64; 3], x: [f64; 3], y: [f64; 3], z: [f64; 3]) -> Affine {
    Affine::from_axes(v3(x), v3(y), v3(z), p3(origin))
}
pub fn moved(b: &Brep, a: &Affine) -> R<Brep> {
    let doc = Document::default();
    let mut d = b.clone().into_draft();
    d.transform(a, &doc).map_err(|e| fail("transform", "Brep", e))?;
    d.finish(&doc).map(|x| x.0).map_err(|u| fail("finish", "Brep", u.cause))
}
pub fn shifted(b: &Brep, by: [f64; 3]) -> R<Brep> {
    moved(b, &affine(by, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]))
}
pub fn scaled(b: &Brep, s: f64) -> R<Brep> {
    moved(b, &affine([0.0; 3], [s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]))
}
/// Mirrored in the plane x = 0.
pub fn mirrored(b: &Brep) -> R<Brep> {
    moved(b, &affine([0.0; 3], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]))
}
