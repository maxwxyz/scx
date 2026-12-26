// Written for solidcorex. Apache-2.0.
//! Bodies from plain numbers and what scx says about them, every error kept as scx words it.

use std::fmt::Debug;

use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, PlainCx, Scratch};
use scx_brep::{Brep, Document, FaceId};
use scx_check::{Contacts, Scope, check, contract};
use scx_make::Span;
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_paths::{Helix, sweep_helix};
use scx_planar::{Region, Segment};
use scx_surface::Surface;
use scx_tess::{TessSpec, tessellate};

pub use core::f64::consts::PI;

/// A body, or scx's error in its own words.
pub type R = Result<Brep, String>;

pub fn mm(v: f64) -> Length {
    Length::from_mm(v)
}
pub fn p2(p: [f64; 2]) -> Point2 {
    Point2::new(p[0], p[1])
}
pub fn p3(p: [f64; 3]) -> Point3 {
    Point3::new(p[0], p[1], p[2])
}
pub fn v3(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// `s` on one line and no longer than `n` characters.
pub fn short(s: &str, n: usize) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match s.char_indices().nth(n) {
        Some((at, _)) => format!("{}...", &s[..at]),
        None => s,
    }
}

/// Runs `f` on a fresh context with the default document and settings.
pub fn with<T, E: Debug>(f: impl FnOnce(&mut Cx<'_>) -> Result<T, E>) -> Result<T, String> {
    let doc = Document::default();
    f(&mut PlainCx::new().cx(&doc)).map_err(|e| format!("{e:?}"))
}

/// A frame at `o` with normal `z` and x axis `x`.
pub fn frame(o: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame {
    Frame::new(p3(o), v3(z), v3(x)).expect("a frame")
}
/// The upright frame at the origin, its x axis (the seam of what stands on it) at `seam` degrees.
pub fn upright(seam: f64) -> Frame {
    let (s, c) = seam.to_radians().sin_cos();
    frame([0.0; 3], [0.0, 0.0, 1.0], [c, s, 0.0])
}

pub fn block(lo: [f64; 3], size: [f64; 3]) -> R {
    let f = frame(lo, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
    with(|cx| scx_make::block(&f, size.map(mm), cx)).map(|m| m.body)
}
pub fn cylinder(f: &Frame, r: f64, h: f64) -> R {
    with(|cx| scx_make::cylinder(f, mm(r), mm(h), cx)).map(|m| m.body)
}
pub fn cone(f: &Frame, r: [f64; 2], h: f64) -> R {
    with(|cx| scx_make::cone(f, r.map(mm), mm(h), cx)).map(|m| m.body)
}
/// The half space under the plane `z = c + k x`, as a block of 200.
pub fn under(c: f64, k: f64) -> R {
    let l = 1.0_f64.hypot(k);
    let (x, z) = ([1.0 / l, 0.0, k / l], [-k / l, 0.0, 1.0 / l]);
    let o = [
        -100.0 * x[0] - 200.0 * z[0],
        -100.0,
        c - 100.0 * x[2] - 200.0 * z[2],
    ];
    let f = frame(o, z, x);
    with(|cx| scx_make::block(&f, [mm(200.0); 3], cx)).map(|m| m.body)
}
pub fn common(a: &Brep, b: &Brep) -> R {
    with(|cx| boolean(a, b, BooleanOp::Intersect, cx)).map(|d| d.body)
}
pub fn cut(a: &Brep, b: &Brep) -> R {
    with(|cx| boolean(a, b, BooleanOp::Subtract, cx)).map(|d| d.body)
}

pub fn line(a: [f64; 2], b: [f64; 2]) -> Segment {
    Segment::line(p2(a), p2(b))
}
pub fn polygon(p: &[[f64; 2]]) -> Vec<Segment> {
    (0..p.len())
        .map(|i| line(p[i], p[(i + 1) % p.len()]))
        .collect()
}
pub fn cubic(c: [[f64; 2]; 4]) -> Segment {
    let [start, c1, c2, end] = c.map(p2);
    Segment::Cubic { start, c1, c2, end }
}
/// The outline, read as a sketch draws it, extruded from 0 to `h`.
pub fn extruded(outline: Vec<Segment>, h: f64) -> R {
    let resolution = Document::default().resolution();
    let drawn = Region::drawn(outline, Vec::new(), resolution).map_err(|e| format!("{e:?}"))?;
    let f = upright(0.0);
    with(|cx| scx_make::extrude(drawn.region(), &f, Span::new(mm(0.0), mm(h)), cx)).map(|m| m.body)
}
/// A polygon (x the distance from the z axis, y the height) carried round z from the angle 0.
pub fn screw(profile: &[[f64; 2]], pitch: f64, turns: f64, law: &[(f64, f64)]) -> R {
    let resolution = Document::default().resolution();
    let g = Region::new(polygon(profile), Vec::new(), resolution).map_err(|e| format!("{e:?}"))?;
    let f = frame([0.0; 3], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
    let helix = Helix { pitch, turns, law };
    let (o, up) = (p3([0.0; 3]), v3([0.0, 0.0, 1.0]));
    with(|cx| sweep_helix(&g, &f, o, up, &helix, cx)).map(|m| m.body)
}
/// The flat face of `b` whose plane `q` lies on and whose normal's z part is the largest.
pub fn top_at(b: &Brep, q: [f64; 3]) -> FaceId {
    let mut found: Vec<(f64, FaceId)> = b
        .faces()
        .filter_map(|f| {
            let Surface::Plane(p) = f.surface() else {
                return None;
            };
            let n = Vec3::from(p.normal(Point2::new(0.0, 0.0)));
            let on = (p3(q) - p.frame().origin()).dot(n).abs() < 1e-9;
            on.then_some((n.z.abs(), f.id()))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.first().expect("a flat face there").1
}

/// Adaptive Simpson quadrature, for expected values without a closed form.
pub fn integral(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> f64 {
    fn go(f: &dyn Fn(f64) -> f64, a: f64, b: f64, y: [f64; 3], tol: f64, depth: u32) -> f64 {
        let (m, [fa, fm, fb]) = (0.5 * (a + b), y);
        let (fl, fr) = (f(0.5 * (a + m)), f(0.5 * (m + b)));
        let whole = (b - a) / 6.0 * (fa + 4.0 * fm + fb);
        let left = (m - a) / 6.0 * (fa + 4.0 * fl + fm);
        let right = (b - m) / 6.0 * (fm + 4.0 * fr + fb);
        let d = left + right - whole;
        if depth == 0 || d.abs() <= 15.0 * tol {
            return left + right + d / 15.0;
        }
        go(f, a, m, [fa, fl, fm], 0.5 * tol, depth - 1)
            + go(f, m, b, [fm, fr, fb], 0.5 * tol, depth - 1)
    }
    // 16 parts first, so that nothing narrow is stepped over
    let h = (b - a) / 16.0;
    (0..16)
        .map(|i| {
            let (p, q) = (a + h * f64::from(i), a + h * f64::from(i + 1));
            go(f, p, q, [f(p), f(0.5 * (p + q)), f(q)], tol / 16.0, 40)
        })
        .sum()
}

/// The triangles of the display mesh at `chord`, or why there is none.
pub fn mesh(b: &Brep, chord: f64) -> Result<usize, String> {
    let spec = TessSpec::new(mm(chord), b.resolution()).map_err(|e| format!("{e:?}"))?;
    tessellate(b, &spec, &mut Budget::unlimited(), &Stop::new())
        .map(|m| m.triangles.len())
        .map_err(|e| format!("{e:?}"))
}
pub fn volume_of(b: &Brep) -> Result<f64, String> {
    let acc = RelAccuracy::new(1e-9).expect("an accuracy");
    volume(
        b,
        acc,
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .map(|e| e.value)
    .map_err(|e| format!("{e:?}"))
}
/// The full check: `clean`, what it finds, or what it cannot decide.
pub fn full(b: &Brep) -> String {
    match with(|cx| check(b, cx, Scope::Full)) {
        Err(e) => format!("fails: {}", short(&e, 160)),
        Ok(f) if f.is_clean() => "clean".into(),
        Ok(f) if !f.list.is_empty() => {
            let mut kinds: Vec<String> = f
                .list
                .iter()
                .map(|x| short(&format!("{x:?}"), 150))
                .collect();
            kinds.sort();
            kinds.dedup();
            format!("finds {}: {}", f.list.len(), kinds[0])
        }
        Ok(f) => format!(
            "undecided {}: {}",
            f.undecided.len(),
            short(&format!("{:?}", f.undecided[0]), 170)
        ),
    }
}
/// The contract of an operation's result: `kept`, or what it says.
pub fn kept(b: &Brep) -> String {
    match with(|cx| contract(b, cx, Contacts::Manifold)) {
        Ok(_) => "kept".into(),
        Err(e) => short(&e, 170),
    }
}
