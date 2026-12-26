//! Area 2: rounds and chamfers of edges: seams on, beside and in the contact, sizes at a limit,
//! edges that run out, corners of several edges.

use std::sync::Arc;

use scx_blend::{BlendAsk, EdgeLaw, Size};
use scx_brep::Brep;
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, integral, like, solid};
use scx_surface::blend::{LawRound, Measure, Section};

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const SEAMS: [f64; 4] = [0.0, 37.0, 90.0, 180.0];

/// The corner a ball of radius `r` leaves in a right angle: its area, and that area's moment
/// about either leg.
fn corner(r: f64) -> (f64, f64) {
    ((1.0 - PI / 4.0) * r * r, r.powi(3) * (5.0 / 6.0 - PI / 4.0))
}
/// That corner turned about an axis `big` from the wall: `out` -1 where the corner lies nearer
/// the axis than the wall (a shaft's rim, a blind hole's floor), 1 where it lies outside.
fn ring(big: f64, r: f64, out: f64) -> f64 {
    let (a, m) = corner(r);
    2.0 * PI * (big * a + out * m)
}
/// The integral over the round's depth of how far it has come in, squared.
fn mitre(r: f64) -> f64 {
    r.powi(3) * (5.0 / 3.0 - PI / 2.0)
}
/// What a round of radius `r` along the whole outline of an upright prism's top takes off:
/// `inset(w)` the area of the outline moved in by `w`.
fn cap_round(r: f64, inset: &dyn Fn(f64) -> f64) -> f64 {
    // depth t = r (1 - cos q), inset w = r - sqrt(r2 - (r - t)2) = r (1 - sin q)
    let whole = inset(0.0);
    integral(&|q: f64| (whole - inset(r * (1.0 - q.sin()))) * r * q.sin(), 0.0, 0.5 * PI, 1e-10 * whole)
}
/// The lens of two discs `d` apart.
fn lens(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b { return 0.0; }
    if d <= (a - b).abs() { return PI * a.min(b).powi(2); }
    let x = (d * d + a * a - b * b) / (2.0 * d);
    let cap = |r: f64, x: f64| r * r * (x / r).clamp(-1.0, 1.0).acos() - x * (r * r - x * x).max(0.0).sqrt();
    cap(a, x) + cap(b, d - x)
}
fn ball(r: f64) -> f64 { 4.0 / 3.0 * PI * r.powi(3) }

struct Out(Vec<Case>);
impl Out {
    fn add(&mut self, id: impl AsRef<str>, family: &'static str, input: impl Into<String>, want: Want, how: &str, run: impl Fn() -> R<Brep> + Send + Sync + 'static) {
        self.0.push(Case::new(format!("a2-{}", id.as_ref()), family, input, want, how, run));
    }
}

fn level(z: f64) -> impl Fn([f64; 3]) -> bool { move |p| (p[2] - z).abs() < 1e-7 }
fn on_circle(x: f64, y: f64, r: f64, z: f64) -> impl Fn([f64; 3]) -> bool {
    move |p| (p[2] - z).abs() < 1e-7 && ((p[0] - x).hypot(p[1] - y) - r).abs() < 1e-6
}
fn all_edges(b: &Brep) -> R<Vec<scx_brep::EdgeId>> { edges_where(b, |_| true) }
fn law(b: &Brep, e: scx_brep::EdgeId, kind: LawRound, values: &[f64], from: [f64; 3]) -> R<Brep> {
    let v: Vec<_> = values.iter().map(|&x| mm(x)).collect();
    let start = b.vertices().min_by(|p, q| (p.point() - p3(from)).length().total_cmp(&(q.point() - p3(from)).length())).expect("vertex").id();
    let l = EdgeLaw::new(Measure::Radius, kind, &v, start).map_err(|e| fail("law", e.kind(), e))?;
    blends(b, &[BlendAsk { edges: vec![e], size: Size::Law(Arc::new(l)), section: Section::Circle }])
}

fn cases() -> Vec<Case> {
    let mut o = Out(Vec::new());
    let cube = |a: f64| bx([0.0; 3], [a; 3]);

    // ---- a round edge whose wall's seam stands anywhere
    for s in SEAMS {
        let (r, big, h) = (2.0, 10.0, 12.0);
        let post = move || cyl([0.0; 3], big, h, s);
        o.add(format!("rim-s{s}"), "seam on a round edge", format!("post R10 x 12, seam {s}, top rim round R2"), solid(PI * 1200.0 - ring(big, r, -1.0)).faces(4), "Pappus",
            move || { let b = post()?; round(&b, edges_where(&b, level(h))?, r) });
        o.add(format!("rim-chamfer-s{s}"), "seam on a round edge", format!("post R10 x 12, seam {s}, top rim chamfer 2"), solid(PI * 1200.0 - 2.0 * PI * (10.0 - 2.0 / 3.0) * 2.0).faces(4), "Pappus",
            move || { let b = post()?; chamfer(&b, edges_where(&b, level(h))?, r) });
        let boss = move || union(&bx([-20.0, -20.0, -10.0], [40.0, 40.0, 10.0])?, &post()?);
        o.add(format!("foot-s{s}"), "seam on a round edge", format!("post R10 x 12 on a plate 40 x 40 x 10, seam {s}, foot round R2"), solid(16000.0 + PI * 1200.0 + ring(big, r, 1.0)).faces(9), "Pappus",
            move || { let b = boss()?; round(&b, edges_where(&b, on_circle(0.0, 0.0, big, 0.0))?, r) });
        let hole = move || cut(&bx([-20.0, -20.0, 0.0], [40.0, 40.0, 10.0])?, &cyl([0.0, 0.0, 4.0], big, h, s)?);
        o.add(format!("blind-hole-s{s}"), "seam on a round edge", format!("blind hole R10 x 6 in a plate 40 x 40 x 10, seam {s}, rim round R2 and floor round R2"),
            solid(16000.0 - PI * 600.0 - ring(big, r, 1.0) + ring(big, r, -1.0)).faces(10), "Pappus",
            move || { let b = hole()?; let mut e = edges_where(&b, on_circle(0.0, 0.0, big, 10.0))?; e.extend(edges_where(&b, on_circle(0.0, 0.0, big, 4.0))?); round(&b, e, r) });
        // the wall's seam in the line where a flat side runs into it smoothly
        let stadium = move || {
            let b = bx([-10.0, -10.0, 0.0], [20.0, 20.0, 12.0])?;
            union(&union(&b, &cyl([10.0, 0.0, 0.0], 10.0, h, s)?)?, &cyl([-10.0, 0.0, 0.0], 10.0, h, s)?)
        };
        let v = (400.0 + PI * 100.0) * h;
        o.add(format!("stadium-top-s{s}"), "seam where a flat runs into a round", format!("stadium 40 x 20 x 12 of a block and two posts R10 with seams at {s} deg, top outline round R2"),
            solid(v - 40.0 * corner(r).0 - ring(big, r, -1.0)), "straight runs and Pappus", move || { let b = stadium()?; round(&b, edges_where(&b, level(h))?, r) });
        o.add(format!("stadium-both-s{s}"), "seam where a flat runs into a round", format!("the same stadium, seams {s} deg, both outlines round R6, half its height"),
            solid(v - 2.0 * (40.0 * corner(6.0).0 + ring(big, 6.0, -1.0))), "straight runs and Pappus", move || { let b = stadium()?; let mut e = edges_where(&b, level(h))?; e.extend(edges_where(&b, level(0.0))?); round(&b, e, 6.0) });
        o.add(format!("stadium-chamfer-s{s}"), "seam where a flat runs into a round", format!("the same stadium, seams {s} deg, top outline chamfer 2"),
            solid(v - 40.0 * 2.0 - 2.0 * PI * (10.0 - 2.0 / 3.0) * 2.0), "straight runs and Pappus", move || { let b = stadium()?; chamfer(&b, edges_where(&b, level(h))?, 2.0) });
        // one end only, the other end sharp corners
        let tongue = move || union(&bx([-20.0, -10.0, 0.0], [20.0, 20.0, 12.0])?, &cyl([0.0; 3], 10.0, h, s)?);
        o.add(format!("tongue-side-s{s}"), "seam where a flat runs into a round", format!("tongue 20 x 20 x 12 with a round end R10, seam {s} deg, one long top edge picked with its tangent run, round R2"),
            solid((400.0 + PI * 50.0) * h - 40.0 * corner(r).0 - 0.5 * ring(big, r, -1.0)), "straight runs and half a ring", move || {
                let b = tongue()?;
                round(&b, edges_where(&b, |p| (p[2] - h).abs() < 1e-7 && p[0] > -20.0 + 1e-7 || (p[2] - h).abs() < 1e-7 && (p[1].abs() - 10.0).abs() < 1e-7)?, r)
            });
    }

    // ---- a slot across a rim: the round ends on the slot's walls, the seam at, beside or on them
    let at_wall = (3.0f64 / 10.0).acos().to_degrees(); // where the wall x = 3 meets the rim
    for s in [0.0, 37.0, 90.0, 180.0, at_wall, at_wall + 1e-4, at_wall - 1e-4] {
        let arc = |rho: f64| 2.0 * PI - 4.0 * (3.0 / rho).asin();
        let take = |r: f64| integral(&|q: f64| { let rho = 10.0 - r * (1.0 - q.sin()); arc(rho) * rho * r * (1.0 - q.cos()) * r * q.cos() }, 0.0, 0.5 * PI, 1e-10);
        // the round's height taken off at rho = R - r + r sin q is r (1 - cos q)
        let slab = integral(&|x: f64| 2.0 * (100.0 - x * x).sqrt(), -3.0, 3.0, 1e-10);
        o.add(format!("slotted-rim-s{s:.4}"), "a round that ends on a slot's wall", format!("post R10 x 12 with a slot 6 wide and 5 deep across it, seam {s:.4} deg, both rim arcs round R1"),
            solid(PI * 1200.0 - slab * 5.0 - take(1.0)).within(1e-6), "quadrature over the arcs left", move || {
                let b = cut(&cyl([0.0; 3], 10.0, 12.0, s)?, &bx([-3.0, -20.0, 7.0], [6.0, 40.0, 10.0])?)?;
                round(&b, edges_where(&b, on_circle(0.0, 0.0, 10.0, 12.0))?, 1.0)
            });
    }

    // ---- balls and cones: rims beside a seam and near a pole
    for (axis, ax) in [("z", Z), ("x", X), ("y", Y), ("diag", [1.0, 1.0, 1.0])] {
        // half a ball, its flat's rim: the ball inside touches the flat and the ball
        let (big, r) = (10.0f64, 1.0f64);
        let rc = ((big - r).powi(2) - r * r).sqrt();
        let zf = r * big / (big - r);
        let take = integral(&|z: f64| PI * ((big * big - z * z) - (rc + (r * r - (z - r).powi(2)).max(0.0).sqrt()).powi(2)), 0.0, zf, 1e-9);
        for s in [0.0, 37.0] {
            o.add(format!("half-ball-rim-{axis}-s{s}"), "round where a ball meets a flat", format!("half ball R10 (axis {axis}, seam {s}) over z = 0, rim round R1"),
                solid(0.5 * ball(big) - take).within(1e-5), "quadrature of the meridian", move || {
                    let b = cut(&sphere_in(&frame([0.0; 3], ax, s), big)?, &bx([-20.0, -20.0, -20.0], [40.0, 40.0, 20.0])?)?;
                    round(&b, edges_where(&b, level(0.0))?, r)
                });
        }
        // the whole rim used up: the ball that touches the flat in its middle
        o.add(format!("half-ball-full-{axis}"), "round where a ball meets a flat", format!("half ball R10 (axis {axis}) over z = 0, rim round R5, the ball that touches the flat in its middle only"),
            solid(ball(5.0)), "what is left is the ball R5 itself", move || {
                let b = cut(&sphere_in(&frame([0.0; 3], ax, 0.0), big)?, &bx([-20.0, -20.0, -20.0], [40.0, 40.0, 20.0])?)?;
                round(&b, edges_where(&b, level(0.0))?, 5.0)
            });
    }
    for s in SEAMS {
        let (big, k, r) = (10.0f64, 0.5f64, 1.5f64);
        let q = (1.0 + k * k).sqrt();
        let (rc, zf) = (big - k * r - r * q, r + r * k / q);
        let take = integral(&|z: f64| PI * ((big - k * z).powi(2) - (rc + (r * r - (z - r).powi(2)).max(0.0).sqrt()).powi(2)), 0.0, zf, 1e-9);
        o.add(format!("cone-foot-s{s}"), "round where a cone meets a flat", format!("cone R10 x 20, seam {s}, base rim round R1.5"), solid(PI * 2000.0 / 3.0 - take).within(1e-5), "quadrature of the meridian",
            move || { let b = cone_in(&frame([0.0; 3], Z, s), 10.0, 0.0, 20.0)?; round(&b, edges_where(&b, level(0.0))?, r) });
        // the largest ball in the cone touches its base in the middle
        let rin = big / (k + q);
        o.add(format!("cone-inball-s{s}"), "round where a cone meets a flat", format!("cone R10 x 20, seam {s}, base rim round R{rin:.9}, the ball that touches the base in its middle"),
            solid({
                let zt = rin + rin * k / q;
                integral(&|z: f64| PI * (rin * rin - (z - rin).powi(2)).max(0.0), 0.0, zt, 1e-9) + PI / 3.0 * (big - k * zt).powi(2) * (20.0 - zt)
            }).within(1e-5), "ball below its contact circle, cone above", move || { let b = cone_in(&frame([0.0; 3], Z, s), 10.0, 0.0, 20.0)?; round(&b, edges_where(&b, level(0.0))?, rin) });
        o.add(format!("ring-groove-s{s}"), "round where a ring meets a flat", format!("block 60 x 60 x 20 with a ring groove R15/r4 in its top, seam {s}, both groove rims round R1"),
            like(|| groove(0.0)), "the same at seam 0", move || groove(s));
    }

    // ---- sizes at a limit
    for (name, r) in [("half", 5.0f64), ("half-1e-4", 5.0 - 1e-4), ("half-1e-6", 5.0 - 1e-6), ("tenth", 0.1), ("half+1e-3", 5.001)] {
        let a = 10.0 - 2.0 * r;
        let v = a.powi(3) + 6.0 * a * a * r + 3.0 * PI * r * r * a + ball(r);
        o.add(format!("cube-all-{name}"), "round uses up every face", format!("cube 10, all 12 edges round R{r}"), if r > 5.0 { Want::Refusal } else { solid(v).within(if a > 0.0 && a < 1e-5 { 1e-2 } else { 0.0 }) }, "box, cylinders and a ball; a ball at R5",
            move || { let b = cube(10.0)?; round(&b, all_edges(&b)?, r) });
    }
    for (name, r) in [("half", 2.0), ("half-1e-4", 2.0 - 1e-4)] {
        let (a, h) = (20.0 - 2.0 * r, 4.0 - 2.0 * r);
        o.add(format!("plate-all-{name}"), "round uses up the side faces", format!("plate 20 x 20 x 4, all 12 edges round R{r}"),
            solid(a * a * h + 2.0 * a * a * r + 4.0 * a * h * r + PI * r * r * (2.0 * a + h) + ball(r)), "box, slabs, cylinders and a ball", move || { let b = bx([0.0; 3], [20.0, 20.0, 4.0])?; round(&b, all_edges(&b)?, r) });
        o.add(format!("rib-top-{name}"), "round uses up the face between", format!("rib 4 x 10 x 10, both long top edges round R{r}"), solid(400.0 - 2.0 * corner(r).0 * 10.0), "two corners",
            move || { let b = bx([0.0; 3], [4.0, 10.0, 10.0])?; let e = vec![edge_at(&b, [0.0, 5.0, 10.0])?, edge_at(&b, [4.0, 5.0, 10.0])?]; round(&b, e, r) });
        o.add(format!("rib-top-two-asks-{name}"), "round uses up the face between", format!("rib 4 x 10 x 10, one long top edge round R{r}, then the other in a second step"), solid(400.0 - 2.0 * corner(r).0 * 10.0), "two corners",
            move || { let b = bx([0.0; 3], [4.0, 10.0, 10.0])?; let c = round(&b, vec![edge_at(&b, [0.0, 5.0, 10.0])?], r)?; round(&c, vec![edge_at(&c, [4.0, 5.0, 10.0])?], r) });
        o.add(format!("tube-end-{name}"), "round uses up the face between", format!("tube R14 / R10 x 10, both rims of one end round R{r}"),
            solid(PI * 96.0 * 10.0 - ring(14.0, r, -1.0) - ring(10.0, r, 1.0)), "Pappus", move || {
                let b = cut(&cyl([0.0; 3], 14.0, 10.0, 0.0)?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 90.0)?)?; round(&b, edges_where(&b, level(10.0))?, r) });
    }
    for (name, r) in [("edge", 10.0), ("edge-1e-4", 10.0 - 1e-4), ("edge-1e-3", 10.0 - 1e-3)] {
        o.add(format!("cube-one-edge-{name}"), "round reaches the far edges", format!("cube 10, one edge round R{r}"), solid(1000.0 - corner(r).0 * 10.0), "a quarter bar at R10", move || { let b = cube(10.0)?; round(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], r) });
        o.add(format!("cube-one-edge-chamfer-{name}"), "chamfer reaches the far edges", format!("cube 10, one edge chamfer {r}"), solid(1000.0 - 0.5 * r * r * 10.0), "half the cube at 10", move || { let b = cube(10.0)?; chamfer(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], r) });
    }
    for (name, c) in [("half", 5.0), ("half-1e-4", 5.0 - 1e-4)] {
        let a = 10.0 - 2.0 * c;
        o.add(format!("roof-chamfer-{name}"), "chamfer uses up the top", format!("cube 10, four top edges chamfer {c}"), solid(1000.0 - 100.0 * c + (100.0 + 10.0 * a + a * a) * c / 3.0), "frustum; a pyramid at 5", move || { let b = cube(10.0)?; chamfer(&b, edges_where(&b, level(10.0))?, c) });
        o.add(format!("roof-chamfer-long-{name}"), "chamfer uses up the top", format!("block 10 x 20 x 10, four top edges chamfer {c}"),
            solid(2000.0 - 200.0 * c + integral(&|t: f64| (10.0 - 2.0 * t) * (20.0 - 2.0 * t), 0.0, c, 1e-10)), "hipped roof with a ridge at 5", move || { let b = bx([0.0; 3], [10.0, 20.0, 10.0])?; chamfer(&b, edges_where(&b, level(10.0))?, c) });
        o.add(format!("cone-tip-chamfer-{name}"), "chamfer uses up the top", format!("post R5 x 10, top rim chamfer {c}"), solid(PI * 250.0 - PI * 25.0 * c + PI * c / 3.0 * (25.0 + 5.0 * (5.0 - c) + (5.0 - c).powi(2))), "a cone tip at 5", move || { let b = cyl([0.0; 3], 5.0, 10.0, 37.0)?; chamfer(&b, edges_where(&b, level(10.0))?, c) });
    }
    for s in SEAMS {
        for (name, r) in [("full", 5.0), ("full-1e-4", 5.0 - 1e-4)] {
            o.add(format!("post-dome-{name}-s{s}"), "round uses up the end of a post", format!("post R5 x 10, seam {s}, top rim round R{r}"), solid(PI * 250.0 - ring(5.0, r, -1.0)), "half a ball at R5", move || { let b = cyl([0.0; 3], 5.0, 10.0, s)?; round(&b, edges_where(&b, level(10.0))?, r) });
        }
        o.add(format!("post-both-meet-s{s}"), "round uses up the wall", format!("post R10 x 6, seam {s}, both rims round R3"), solid(PI * 600.0 - 2.0 * ring(10.0, 3.0, -1.0)), "Pappus", move || { let b = cyl([0.0; 3], 10.0, 6.0, s)?; round(&b, all_edges(&b)?, 3.0) });
        o.add(format!("post-ball-s{s}"), "round uses up the end of a post", format!("post R5 x 10, seam {s}, both rims round R5"), solid(ball(5.0)), "a ball", move || { let b = cyl([0.0; 3], 5.0, 10.0, s)?; round(&b, all_edges(&b)?, 5.0) });
        o.add(format!("hole-floor-full-s{s}"), "round uses up the floor of a hole", format!("blind hole R5 x 8 in a block 20 x 20 x 12, seam {s}, floor round R5"),
            solid(4800.0 - PI * 200.0 + ring(5.0, 5.0, -1.0)), "a round-bottomed hole", move || { let b = cut(&bx([-10.0, -10.0, 0.0], [20.0, 20.0, 12.0])?, &cyl([0.0, 0.0, 4.0], 5.0, 20.0, s)?)?; round(&b, edges_where(&b, on_circle(0.0, 0.0, 5.0, 4.0))?, 5.0) });
    }
    for (name, r) in [("equal", 3.0), ("less-1e-4", 3.0 - 1e-4), ("less", 2.0)] {
        // upright corners R3 first, then the top outline
        let v = 4000.0 - 4.0 * corner(3.0).0 * 10.0;
        o.add(format!("pocketed-corners-{name}"), "round equal to its neighbour round", format!("block 20 x 20 x 10, upright edges round R3, then the top outline round R{r}"),
            solid(v - 56.0 * corner(r).0 - ring(3.0, r, -1.0)), "straight runs and four quarter rings", move || {
                let b = bx([0.0; 3], [20.0, 20.0, 10.0])?;
                let c = round(&b, edges_where(&b, |p| (p[0] % 20.0).abs() < 1e-9 && (p[1] % 20.0).abs() < 1e-9)?, 3.0)?;
                round(&c, edges_where(&c, level(10.0))?, r)
            });
        o.add(format!("pocket-floor-{name}"), "round equal to its neighbour round", format!("pocket 20 x 20 x 8 with corners R3 in a block 30 x 30 x 12, floor round R{r}"),
            solid(10800.0 - (400.0 - 4.0 * corner(3.0).0) * 8.0 + 56.0 * corner(r).0 + ring(3.0, r, -1.0)), "straight runs and four quarter rings", move || {
                let t = bx([0.0; 3], [20.0, 20.0, 10.0])?;
                let t = round(&t, edges_where(&t, |p| (p[0] % 20.0).abs() < 1e-9 && (p[1] % 20.0).abs() < 1e-9)?, 3.0)?;
                let b = cut(&bx([-5.0, -5.0, -4.0], [30.0, 30.0, 12.0])?, &t)?;
                round(&b, edges_where(&b, level(0.0))?, r)
            });
    }
    for (name, r) in [("over", 3.001), ("over-far", 4.0)] {
        o.add(format!("pocketed-corners-{name}"), "round wider than its neighbour round", format!("block 20 x 20 x 10, upright edges round R3, then the top outline round R{r}"), Want::Sound, "the ball no longer rolls in the corner's round", move || {
            let b = bx([0.0; 3], [20.0, 20.0, 10.0])?;
            let c = round(&b, edges_where(&b, |p| (p[0] % 20.0).abs() < 1e-9 && (p[1] % 20.0).abs() < 1e-9)?, 3.0)?;
            round(&c, edges_where(&c, level(10.0))?, r)
        });
    }
    // a chamfer's narrow face used up by rounds of its two edges
    {
        let c = 1.0f64;
        let t = 22.5f64.to_radians().tan();
        let face = c * 2f64.sqrt();
        let q = 45f64.to_radians();
        let take = move |r: f64| r * r * (t - 0.5 * q) * 10.0;
        for (name, k) in [("exact", 1.0), ("less-1e-4", 1.0 - 1e-4)] {
            let r1 = k * face / t;
            o.add(format!("facet-one-edge-{name}"), "round uses up a neighbour face", format!("cube 10 with one edge chamfer 1, then one of its two edges round R{r1:.9}, whose far line is the chamfer's other edge"),
                solid(1000.0 - 5.0 * c * c - take(r1)).within(1e-7), "wedge at 135 deg", move || { let b = cube(10.0)?; let b = chamfer(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], c)?; round(&b, vec![edge_at(&b, [9.0, 5.0, 10.0])?], r1) });
            let r2 = 0.5 * r1;
            o.add(format!("facet-both-edges-{name}"), "round uses up a neighbour face", format!("cube 10 with one edge chamfer 1, then both its edges round R{r2:.9}, which meet in its middle"),
                solid(1000.0 - 5.0 * c * c - 2.0 * take(r2)).within(1e-7), "two wedges at 135 deg", move || { let b = cube(10.0)?; let b = chamfer(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], c)?; round(&b, vec![edge_at(&b, [9.0, 5.0, 10.0])?, edge_at(&b, [10.0, 5.0, 9.0])?], r2) });
        }
        o.add("facet-swallowed", "round uses up a neighbour face", "cube 10 with one edge chamfer 1, then one of its two edges round R6, past the chamfer's other edge", Want::Sound, "the ball rolls over the chamfer's face", move || { let b = cube(10.0)?; let b = chamfer(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], c)?; round(&b, vec![edge_at(&b, [9.0, 5.0, 10.0])?], 6.0) });
    }

    // ---- a foot round that reaches past the plate's side and is cut there
    for e in [2e-5, 1e-4, 2e-4, 5e-4, 1e-3, 5e-3, 1e-2, 0.2, 0.5] {
        // the round's height over the plate, times the arc of each radius that lies beyond the side
        let a = 6.0 - e;
        let beyond = integral(&|t: f64| {
            let p = a + e * t * t;
            (1.0 - (1.0 - (6.0 - p).powi(2)).max(0.0).sqrt()) * 2.0 * (a / p).min(1.0).acos() * p * 2.0 * e * t
        }, 0.0, 1.0, 1e-12);
        for s in [0.0, 1.0, 37.0, 90.0, 179.0, 180.0] {
            o.add(format!("foot-past-side-{e:e}-s{s}"), "round reaches past a side", format!("post R5 x 8 on a plate 20 x 20 x 10, its wall {} from the plate's side, seam {s}, foot round R1", 1.0 - e),
                solid(4000.0 + PI * 200.0 + ring(5.0, 1.0, 1.0) - beyond).within(1e-7), "Pappus less the part beyond the side (integral over the radius)",
                move || { let b = union(&bx([-(6.0 - e), -10.0, -10.0], [20.0, 20.0, 10.0])?, &cyl([0.0; 3], 5.0, 8.0, s)?)?; round(&b, edges_where(&b, on_circle(0.0, 0.0, 5.0, 0.0))?, 1.0) });
        }
    }

    // ---- a round that just reaches another edge
    for (name, d) in [("touch", 1.0), ("past-1e-4", 1.0 - 1e-4), ("short-1e-4", 1.0 + 1e-4), ("short-2e-5", 1.0 + 2e-5)] {
        for s in SEAMS {
            let base = 400.0 * 10.0 + PI * 25.0 * 8.0;
            // what a round reaching 1e-4 past the side loses there is below 1e-12
            let want = solid(base + ring(5.0, 1.0, 1.0));
            o.add(format!("foot-at-side-{name}-s{s}"), "round just reaches another edge", format!("post R5 x 8 on a plate 20 x 20 x 10, its wall {d} from the plate's side, seam {s}, foot round R1"), want, "Pappus",
                move || { let b = union(&bx([-(5.0 + d), -10.0, -10.0], [20.0, 20.0, 10.0])?, &cyl([0.0; 3], 5.0, 8.0, s)?)?; round(&b, edges_where(&b, on_circle(0.0, 0.0, 5.0, 0.0))?, 1.0) });
            let want = solid(4000.0 - PI * 250.0 - ring(5.0, 1.0, 1.0));
            o.add(format!("hole-at-side-{name}-s{s}"), "round just reaches another edge", format!("through hole R5 in a plate 20 x 20 x 10, its wall {d} from the plate's side, seam {s}, rim round R1"), want, "Pappus",
                move || { let b = cut(&bx([-(5.0 + d), -10.0, 0.0], [20.0, 20.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 5.0, 12.0, s)?)?; round(&b, edges_where(&b, on_circle(0.0, 0.0, 5.0, 10.0))?, 1.0) });
        }
        // two posts whose foot rounds touch between them
        let gap = 2.0 * d;
        // where the two rounds reach 1e-4 over each other they share less than 1e-12
        let want = solid(40.0 * 20.0 * 10.0 + 2.0 * PI * 25.0 * 8.0 + 2.0 * ring(5.0, 1.0, 1.0));
        // rounds that reach over each other cross 5e-9 above the plate, far below the resolution: a refusal is fair
        let want = if d < 2.0 { want.or_refused() } else { want };
        o.add(format!("feet-meet-{name}"), "two rounds just touch", format!("posts R5 x 8, walls {gap} apart, both feet round R1"), want, "Pappus", move || {
            let x = 5.0 + d;
            let b = union(&union(&bx([-20.0, -10.0, -10.0], [40.0, 20.0, 10.0])?, &cyl([-x, 0.0, 0.0], 5.0, 8.0, 0.0)?)?, &cyl([x, 0.0, 0.0], 5.0, 8.0, 180.0)?)?;
            let mut e = edges_where(&b, on_circle(-x, 0.0, 5.0, 0.0))?; e.extend(edges_where(&b, on_circle(x, 0.0, 5.0, 0.0))?);
            round(&b, e, 1.0)
        });
    }

    // the same two posts with their seams at and off the point where the rounds touch
    for (gap, r) in [(2.0, 1.0), (2.0, 0.9999), (4.0, 2.0)] {
        for (s1, s2) in [(0.0, 180.0), (0.0, 0.0), (180.0, 180.0), (37.0, 37.0), (90.0, 90.0), (1.0, 179.0)] {
            o.add(format!("feet-touch-{gap}-r{r}-s{s1}-s{s2}"), "two rounds just touch", format!("posts R5 x 8, walls {gap} apart, seams {s1} (left post) and {s2} (right post), both feet round R{r}"),
                solid(8000.0 + 400.0 * PI + 2.0 * ring(5.0, r, 1.0)), "Pappus", move || {
                    let x = 5.0 + gap / 2.0;
                    let b = union(&union(&bx([-20.0, -10.0, -10.0], [40.0, 20.0, 10.0])?, &cyl([-x, 0.0, 0.0], 5.0, 8.0, s1)?)?, &cyl([x, 0.0, 0.0], 5.0, 8.0, s2)?)?;
                    let mut e = edges_where(&b, on_circle(-x, 0.0, 5.0, 0.0))?; e.extend(edges_where(&b, on_circle(x, 0.0, 5.0, 0.0))?);
                    round(&b, e, r)
                });
        }
    }
    // a tube's end rounded by half its wall, the two walls' seams at several turns
    for (s1, s2) in [(0.0, 0.0), (37.0, 37.0), (0.0, 1.0), (0.0, 90.0), (0.0, 180.0), (90.0, 0.0)] {
        o.add(format!("tube-seams-s{s1}-s{s2}"), "rounds use up a ring", format!("tube R14 / R10 x 10, outer seam {s1}, inner seam {s2}, both rims of one end round R2"),
            solid(PI * 960.0 - ring(14.0, 2.0, -1.0) - ring(10.0, 2.0, 1.0)), "Pappus", move || {
                let b = cut(&cyl([0.0; 3], 14.0, 10.0, s1)?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, s2)?)?; round(&b, edges_where(&b, level(10.0))?, 2.0) });
    }
    // the wall round a slot, just short of half its thickness, and in two steps
    for (r, two) in [(1.9, false), (1.9999, false), (2.0, true)] {
        o.add(format!("stadium-ring-r{r}{}", if two { "-two-steps" } else { "" }), "rounds use up a ring", format!("a wall 4 thick round a slot (stadium 40 x 20 outside, 32 x 12 inside, 12 high), both top outlines round R{r}{}", if two { ", the outer one first" } else { "" }),
            solid((20.0 * 4.0 * 2.0 + PI * (100.0 - 36.0)) * 12.0 - 40.0 * corner(r).0 * 2.0 - ring(10.0, r, -1.0) - ring(6.0, r, 1.0)), "straight runs and Pappus", move || {
                let st = |r: f64, z: f64, h: f64| union(&union(&bx([-10.0, -r, z], [20.0, 2.0 * r, h])?, &cyl([10.0, 0.0, z], r, h, 0.0)?)?, &cyl([-10.0, 0.0, z], r, h, 180.0)?);
                let b = cut(&st(10.0, 0.0, 12.0)?, &st(6.0, -1.0, 14.0)?)?;
                if !two { return round(&b, edges_where(&b, level(12.0))?, r) }
                let out = |p: [f64; 3]| (p[2] - 12.0).abs() < 1e-6 && { let d = (p[0].abs() - 10.0).max(0.0).hypot(p[1]); if p[0].abs() <= 10.0 { p[1].abs() > 8.0 } else { d > 8.0 } };
                let c = round(&b, edges_where(&b, out)?, r)?;
                let inner = |p: [f64; 3]| p[2] > 11.0 && { let d = (p[0].abs() - 10.0).max(0.0).hypot(p[1]); d < 6.0 + 1e-6 };
                round(&c, edges_where(&c, inner)?, r) });
    }

    // ---- outlines with sharp points and cusps, rounded all along
    for d in [6.0, 14.0, 19.0, 19.9] {
        for s in [0.0, 37.0] {
            o.add(format!("lens-{d}-s{s}"), "edges that meet in a sharp point", format!("lens of two posts R10 x 5, axes {d} apart, seams {s}, top outline round R0.05"),
                solid(lens(10.0, 10.0, d) * 5.0 - cap_round(0.05, &|w| lens(10.0 - w, 10.0 - w, d))).within(1e-6), "the outline moved in, over the depth", move || {
                    let b = common(&cyl([0.0; 3], 10.0, 5.0, s)?, &cyl([d, 0.0, 0.0], 10.0, 5.0, s)?)?; round(&b, edges_where(&b, level(5.0))?, 0.05) });
        }
    }
    for (name, d) in [("cusp", 10.0), ("thin-0.1", 9.9), ("thin-0.01", 9.99)] {
        // a hole R5 in a post R15 touching its wall, or almost
        let inset = move |w: f64| PI * (15.0 - w).powi(2) - lens(15.0 - w, 5.0 + w, d);
        o.add(format!("crescent-{name}"), "edges that run out to nothing", format!("post R15 x 5 with a hole R5 whose axis is {d} off, both top rims round R0.5"),
            if d == 10.0 { Want::Sound } else { solid(PI * 1000.0 - cap_round(0.5, &inset)).within(1e-5) }, "the outline moved in, over the depth", move || {
                let b = cut(&cyl([0.0; 3], 15.0, 5.0, 180.0)?, &cyl([d, 0.0, -1.0], 5.0, 7.0, 180.0)?)?; round(&b, edges_where(&b, level(5.0))?, 0.5) });
    }

    // ---- rounds that meet over a top which narrows, up to and past the size that uses it up
    for (d, rs) in [(18.0, [0.5, 0.99, 0.9999, 1.0, 1.0001, 1.5]), (19.9, [0.04, 0.049, 0.0499, 0.05, 0.0501, 0.06])] {
        let half = 10.0 - 0.5 * d;
        for r in rs {
            let v = lens(10.0, 10.0, d) * 5.0 - cap_round(r, &|w| lens(10.0 - w, 10.0 - w, d));
            o.add(format!("lens-top-{d}-r{r}"), "rounds use up a lens", format!("lens of two posts R10 x 5, axes {d} apart, {:.4} thick in the middle, top outline round R{r}", 2.0 * half),
                if r > half + 1e-9 { Want::Sound } else { solid(v).within(1e-6) }, "the outline moved in, over the depth", move || {
                    let b = common(&cyl([0.0; 3], 10.0, 5.0, 0.0)?, &cyl([d, 0.0, 0.0], 10.0, 5.0, 0.0)?)?; round(&b, edges_where(&b, level(5.0))?, r) });
        }
        o.add(format!("lens-top-chamfer-{d}"), "rounds use up a lens", format!("lens of two posts R10 x 5, axes {d} apart, top outline chamfer {half:.3}, half its thickness"),
            solid(lens(10.0, 10.0, d) * 5.0 - integral(&|w: f64| lens(10.0, 10.0, d) - lens(10.0 - w, 10.0 - w, d), 0.0, half, 1e-10)).within(1e-6), "the outline moved in, over the depth", move || {
                let b = common(&cyl([0.0; 3], 10.0, 5.0, 0.0)?, &cyl([d, 0.0, 0.0], 10.0, 5.0, 0.0)?)?; chamfer(&b, edges_where(&b, level(5.0))?, half) });
    }
    for (name, r) in [("4.9", 4.9), ("4.99", 4.99), ("4.9999", 4.9999), ("5", 5.0), ("5.0001", 5.0001)] {
        let big = 10.0f64;
        let v = if r < 5.0 {
            let rc = ((big - r).powi(2) - r * r).max(0.0).sqrt();
            let zf = r * big / (big - r);
            0.5 * ball(big) - integral(&|z: f64| PI * ((big * big - z * z) - (rc + (r * r - (z - r).powi(2)).max(0.0).sqrt()).powi(2)), 0.0, zf, 1e-9)
        } else { ball(5.0) };
        for (k, seam) in [("z", Z), ("x", X)] {
            o.add(format!("half-ball-r{name}-{k}"), "round uses up the flat of a half ball", format!("half ball R10 (axis {k}) over z = 0, rim round R{r}; its flat's radius left is {:.4}", ((big - r).powi(2) - r * r).max(0.0).sqrt()),
                if r > 5.0 { Want::Refusal } else { solid(v).within(1e-5) }, "quadrature of the meridian; a ball at R5", move || {
                    let b = cut(&sphere_in(&frame([0.0; 3], seam, 0.0), big)?, &bx([-20.0, -20.0, -20.0], [40.0, 40.0, 20.0])?)?;
                    round(&b, edges_where(&b, level(0.0))?, r) });
        }
    }
    // a wall round a bore: both rims of its end, up to and past half its thickness
    for (name, r) in [("1.9", 1.9), ("1.999", 1.999), ("1.9999", 1.9999), ("2", 2.0), ("2.0001", 2.0001), ("2.5", 2.5)] {
        for s in [0.0, 37.0] {
            o.add(format!("tube-wall-r{name}-s{s}"), "rounds use up a ring", format!("tube R14 / R10 x 10, seams 0 and {s}, both rims of one end round R{r}"),
                if r > 2.0 { Want::Sound } else { solid(PI * 960.0 - ring(14.0, r, -1.0) - ring(10.0, r, 1.0)) }, "Pappus", move || {
                    let b = cut(&cyl([0.0; 3], 14.0, 10.0, 0.0)?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, s)?)?; round(&b, edges_where(&b, level(10.0))?, r) });
        }
        o.add(format!("tube-wall-two-steps-r{name}"), "rounds use up a ring", format!("tube R14 / R10 x 10, the outer rim round R{r}, then the inner one"),
            if r > 2.0 { Want::Sound } else { solid(PI * 960.0 - ring(14.0, r, -1.0) - ring(10.0, r, 1.0)) }, "Pappus", move || {
                let b = cut(&cyl([0.0; 3], 14.0, 10.0, 0.0)?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 0.0)?)?;
                let c = round(&b, edges_where(&b, on_circle(0.0, 0.0, 14.0, 10.0))?, r)?;
                round(&c, edges_where(&c, |p| p[0].hypot(p[1]) < 10.0 + 1e-6 && p[2] > 9.0)?, r) });
    }
    o.add("tube-wall-chamfer-2", "rounds use up a ring", "tube R14 / R10 x 10, both rims of one end chamfer 2, half its wall",
        solid(PI * 960.0 - 2.0 * PI * (14.0 - 2.0 / 3.0) * 2.0 - 2.0 * PI * (10.0 + 2.0 / 3.0) * 2.0), "Pappus", move || {
            let b = cut(&cyl([0.0; 3], 14.0, 10.0, 0.0)?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 0.0)?)?; chamfer(&b, edges_where(&b, level(10.0))?, 2.0) });
    o.add("stadium-ring-2", "rounds use up a ring", "a wall 4 thick round a slot (stadium 40 x 20 outside, 32 x 12 inside, 12 high), both top outlines round R2",
        solid((20.0 * 4.0 * 2.0 + PI * (100.0 - 36.0)) * 12.0 - 40.0 * corner(2.0).0 * 2.0 - ring(10.0, 2.0, -1.0) - ring(6.0, 2.0, 1.0)), "straight runs and Pappus", move || {
            let st = |r: f64, z: f64, h: f64| union(&union(&bx([-10.0, -r, z], [20.0, 2.0 * r, h])?, &cyl([10.0, 0.0, z], r, h, 0.0)?)?, &cyl([-10.0, 0.0, z], r, h, 180.0)?);
            let b = cut(&st(10.0, 0.0, 12.0)?, &st(6.0, -1.0, 14.0)?)?; round(&b, edges_where(&b, level(12.0))?, 2.0) });
    // two bands that touch in one point of a flat face
    for (name, gap) in [("1.99", 1.99), ("2", 2.0), ("2+1e-5", 2.0 + 1e-5), ("2+2e-5", 2.0 + 2e-5), ("2+1e-4", 2.0 + 1e-4)] {
        let v = 8000.0 - 2.0 * PI * 250.0 - 2.0 * ring(5.0, 1.0, 1.0);
        o.add(format!("mouths-meet-{name}"), "two rounds just touch", format!("block 40 x 20 x 10 with two through holes R5, walls {gap} apart, both top rims round R1"),
            if gap < 2.0 { Want::Sound } else { solid(v) }, "Pappus", move || {
                let x = 5.0 + 0.5 * gap;
                let b = cut(&cut(&bx([-20.0, -10.0, 0.0], [40.0, 20.0, 10.0])?, &cyl([-x, 0.0, -1.0], 5.0, 12.0, 0.0)?)?, &cyl([x, 0.0, -1.0], 5.0, 12.0, 90.0)?)?;
                let mut e = edges_where(&b, on_circle(-x, 0.0, 5.0, 10.0))?; e.extend(edges_where(&b, on_circle(x, 0.0, 5.0, 10.0))?);
                round(&b, e, 1.0) });
        o.add(format!("mouths-meet-two-steps-{name}"), "two rounds just touch", format!("block 40 x 20 x 10 with two through holes R5, walls {gap} apart, one top rim round R1, then the other"),
            if gap < 2.0 { Want::Sound } else { solid(v) }, "Pappus", move || {
                let x = 5.0 + 0.5 * gap;
                let b = cut(&cut(&bx([-20.0, -10.0, 0.0], [40.0, 20.0, 10.0])?, &cyl([-x, 0.0, -1.0], 5.0, 12.0, 0.0)?)?, &cyl([x, 0.0, -1.0], 5.0, 12.0, 90.0)?)?;
                let c = round(&b, edges_where(&b, on_circle(-x, 0.0, 5.0, 10.0))?, 1.0)?;
                round(&c, edges_where(&c, on_circle(x, 0.0, 5.0, 10.0))?, 1.0) });
        o.add(format!("side-and-mouth-{name}"), "two rounds just touch", format!("block 20 x 20 x 10 with a through hole R5, its wall {gap} from a side, that side's top edge and the hole's rim round R1"),
            if gap < 2.0 { Want::Sound } else { solid(4000.0 - PI * 250.0 - ring(5.0, 1.0, 1.0) - corner(1.0).0 * 20.0) }, "Pappus and a strip", move || {
                let b = cut(&bx([-(5.0 + gap), -10.0, 0.0], [20.0, 20.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 5.0, 12.0, 0.0)?)?;
                let mut e = edges_where(&b, on_circle(0.0, 0.0, 5.0, 10.0))?; e.push(edge_at(&b, [-(5.0 + gap), 0.0, 10.0])?);
                round(&b, e, 1.0) });
    }
    // a corner of the rail's circle on the plate's side edge: the seam near and on the touching point
    for s in [179.0, 179.999, 179.99999, 180.0, 180.001] {
        for r in [1.0, 2.0] {
            o.add(format!("foot-touch-r{r}-s{s}"), "round just reaches another edge", format!("post R5 x 8 on a plate 20 x 20 x 10, its wall {r} from the plate's side, seam {s}, foot round R{r}"), solid(4000.0 + PI * 200.0 + ring(5.0, r, 1.0)), "Pappus",
                move || { let b = union(&bx([-(5.0 + r), -10.0, -10.0], [20.0, 20.0, 10.0])?, &cyl([0.0; 3], 5.0, 8.0, s)?)?; round(&b, edges_where(&b, on_circle(0.0, 0.0, 5.0, 0.0))?, r) });
        }
    }

    // ---- corners of several edges, convex and concave
    {
        let (r, l) = (1.0, 10.0);
        let (a, m2) = (corner(r).0, mitre(r));
        o.add("box-top", "corner of two rounds", "cube 10, four top edges round R1", solid(1000.0 - 40.0 * a + 4.0 * m2), "strips less mitres", move || { let b = cube(l)?; round(&b, edges_where(&b, level(10.0))?, r) });
        o.add("box-corner", "corner of three rounds", "cube 10, three edges of one corner round R1", solid(1000.0 - 3.0 * a * 9.0 - (1.0 - PI / 6.0)), "strips and a ball corner", move || { let b = cube(l)?; round(&b, vec![edge_at(&b, [5.0, 10.0, 10.0])?, edge_at(&b, [10.0, 5.0, 10.0])?, edge_at(&b, [10.0, 10.0, 5.0])?], r) });
        o.add("ell-top", "corner of two rounds, one inward", "L prism 20 x 20 with legs 10 wide, 10 high, whole top outline round R1", solid(3000.0 - 80.0 * a + (5.0 - PI / 4.0) * m2), "strips and mitres; the ball turns about the inward edge", move || { let b = ell()?; round(&b, edges_where(&b, level(10.0))?, r) });
        for (n, rs) in [("121", [1.0, 2.0, 1.0]), ("112", [1.0, 1.0, 2.0]), ("211", [2.0, 1.0, 1.0])] {
            o.add(format!("box-corner-{n}"), "corner of three rounds", format!("cube 10, three edges of one corner round R{:?}", rs), Want::Sound, "three sizes", move || { let b = cube(l)?; rounds(&b, vec![(vec![edge_at(&b, [5.0, 10.0, 10.0])?], rs[0]), (vec![edge_at(&b, [10.0, 5.0, 10.0])?], rs[1]), (vec![edge_at(&b, [10.0, 10.0, 5.0])?], rs[2])]) });
        }
        // the L's inner upright edge and the two top edges at it: concave with two convex
        for (n, rin, rtop) in [("equal", 1.0, 1.0), ("wide-in", 2.0, 1.0), ("wide-top", 1.0, 2.0)] {
            let (at, mt) = corner(rtop);
            // the inner corner filled with rin, then the top outline runs round it on radius rin
            let v = 3000.0 + corner(rin).0 * 10.0 - (20.0 - 2.0 * rin) * at - 0.25 * 2.0 * PI * (rin * at + mt);
            o.add(format!("ell-inner-{n}"), "convex and concave edges at one corner", format!("L prism, inner upright edge round R{rin} and the two top edges at it round R{rtop}, one step"), solid(v), "strips and a quarter ring", move || {
                let b = ell()?;
                rounds(&b, vec![(vec![edge_at(&b, [10.0, 10.0, 5.0])?], rin), (vec![edge_at(&b, [15.0, 10.0, 10.0])?, edge_at(&b, [10.0, 15.0, 10.0])?], rtop)])
            });
        }
        // four slant edges of a square pyramid
        for r in [0.5, 2.0] {
            let v = 1000.0 / 3.0 - pyramid_take(10.0, 10.0, r);
            o.add(format!("pyramid-slants-{r}"), "corner of four rounds", format!("square pyramid 10 x 10 x 10, four slant edges round R{r}"), solid(v).within(1e-6), "wedges along the edges and the ball at the tip", move || {
                let b = loft_to_point(polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]), &at([0.0; 3]), [5.0, 5.0, 10.0])?;
                let e = [[2.5, 2.5, 5.0], [7.5, 2.5, 5.0], [7.5, 7.5, 5.0], [2.5, 7.5, 5.0]].into_iter().map(|p| edge_at(&b, p)).collect::<R<Vec<_>>>()?;
                round(&b, e, r)
            });
        }
    }

    // ---- a size that changes, down to nothing
    // sections square to the edge: (1 - pi/4) times the integral of the radius squared
    for (name, values, squares) in [
        ("1-3", vec![1.0, 3.0], 130.0 / 3.0),
        ("0-3", vec![0.0, 3.0], 30.0),
        ("3-0", vec![3.0, 0.0], 30.0),
        ("0-3-0", vec![0.0, 3.0, 0.0], 12.0), // 6 s (1 - s), squared and summed
        ("2-0-2", vec![2.0, -2.0, 2.0], 0.0),
        ("0-0", vec![0.0, 0.0], 0.0),
    ] {
        let want = if squares > 0.0 { solid(1000.0 - (1.0 - PI / 4.0) * squares) } else { Want::Refusal };
        o.add(format!("law-section-{name}"), "a size that changes, down to nothing", format!("cube 10, one edge, radius with control values {values:?} along it, circles square to the edge"), want, "area of the corner, summed along the edge",
            move || { let b = cube(10.0)?; let e = edge_at(&b, [10.0, 5.0, 10.0])?; law(&b, e, LawRound::CrossSection, &values, [10.0, 0.0, 10.0]) });
    }
    o.add("law-ball-0-3", "a size that changes, down to nothing", "cube 10, one edge, radius 0 to 3 along it, envelope of the balls", solid(1000.0 - 6.255305).within(2e-5), "cone of the balls, integrated numerically",
        move || { let b = cube(10.0)?; let e = edge_at(&b, [10.0, 5.0, 10.0])?; law(&b, e, LawRound::RollingBall, &[0.0, 3.0], [10.0, 0.0, 10.0]) });

    // ---- edges that are no corner at all
    for (name, tilt) in [("smooth", 0.0f64), ("0.01deg", 0.01), ("0.5deg", 0.5)] {
        o.add(format!("flat-edge-{name}"), "faces almost in line across the edge", format!("prism whose top has a ridge of {tilt} deg, the ridge round R5"),
            if tilt == 0.0 { Want::Sound } else { let q = (tilt as f64).to_radians(); solid((200.0 + 2.0 * 50.0 * (0.5 * q).tan()) * 10.0 - 25.0 * ((0.5 * q).tan() - 0.5 * q) * 10.0) }, "wedge", move || {
                let up = 10.0 * (0.5 * tilt.to_radians()).tan();
                let f = scx_num::frame::Frame::new(p3([0.0, 0.0, 0.0]), v3([0.0, -1.0, 0.0]), v3([1.0, 0.0, 0.0])).expect("frame");
                let b = extrude(polygon(&[[-10.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0 + up], [-10.0, 10.0]]), vec![], &f, [0.0, 10.0])?;
                round(&b, vec![edge_at(&b, [0.0, -5.0, 10.0 + up])?], 5.0)
            });
    }
    for (name, r) in [("half", 5e-6), ("one", 1e-5), ("two", 2e-5), ("ten", 1e-4), ("hundred", 1e-3)] {
        o.add(format!("tiny-round-{name}"), "size near the resolution", format!("cube 10, one edge round R{r:e}"), if r < 1e-4 { Want::Sound } else { solid(1000.0 - corner(r).0 * 10.0) }, "corner", move || { let b = cube(10.0)?; round(&b, vec![edge_at(&b, [10.0, 5.0, 10.0])?], r) });
    }
    // a long side with a slight bend in its middle
    for deg in [1.0f64, 0.5, 0.1, 0.01, 0.001] {
        let q = deg.to_radians();
        let h = 10.0 * (0.5 * q).tan();
        o.add(format!("bend-{deg}"), "faces almost in line along the chain", format!("plate 20 x 10 x 5, one long side bent {deg} deg in its middle, its top edges round R1"),
            solid((200.0 + 10.0 * h) * 5.0 - 2.0 * (100.0 + h * h).sqrt() * corner(1.0).0).within(1e-6), "two strips cut off square to the side, so without a mitre term", move || {
                let b = extrude(polygon(&[[0.0, 0.0], [10.0, -h], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]), vec![], &at([0.0; 3]), [0.0, 5.0])?;
                round(&b, vec![edge_at(&b, [5.0, -0.5 * h, 5.0])?, edge_at(&b, [15.0, -0.5 * h, 5.0])?], 1.0)
            });
    }
    // a hole's mouth in the way of a round
    for s in SEAMS {
        let hole = move || cyl([5.0, 5.0, -1.0], 0.5, 40.0, s);
        o.add(format!("over-hole-s{s}"), "round runs over a hole's rim", format!("block 7 x 20 x 10, a through hole R0.5 with axis 2 from an upright side, seam {s}, that side's top edge round R3"),
            like(move || { let b = bx([0.0, -5.0, 0.0], [7.0, 20.0, 10.0])?; cut(&round(&b, vec![edge_at(&b, [7.0, 5.0, 10.0])?], 3.0)?, &hole()?) }), "the hole made after the round", move || {
                let b = cut(&bx([0.0, -5.0, 0.0], [7.0, 20.0, 10.0])?, &hole()?)?;
                round(&b, vec![edge_at(&b, [7.0, 5.0, 10.0])?], 3.0)
            });
        // two equal bars crossing: the crossing edge smooths out at two points
        for (n, r2) in [("equal", 5.0f64), ("less", 4.9)] {
            o.add(format!("tee-{n}-s{s}"), "edge that smooths out on the way", format!("bar R5 along x and a branch R{r2} up z, seam {s}, crossing edge round R0.5"), if r2 == 5.0 { Want::Sound } else { like(move || tee(r2, 0.0)) }, "the same at seam 0", move || tee(r2, s));
        }
    }
    o.0
}

/// A bar R5 along x with a branch `r2` up z, the crossing edge round R0.5.
fn tee(r2: f64, s: f64) -> R<Brep> {
    let b = union(&cyl_in(&frame([-20.0, 0.0, 0.0], X, 0.0), 5.0, 40.0)?, &cyl([0.0; 3], r2, 20.0, s)?)?;
    round(&b, edges_where(&b, move |p| (p[0].hypot(p[1]) - r2).abs() < 1e-3 && (p[1].hypot(p[2]) - 5.0).abs() < 1e-3)?, 0.5)
}

fn ell() -> R<Brep> {
    extrude(polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 20.0], [0.0, 20.0]]), vec![], &at([0.0; 3]), [0.0, 10.0])
}
fn groove(s: f64) -> R<Brep> {
    let b = cut(&bx([-30.0, -30.0, -20.0], [60.0, 60.0, 20.0])?, &torus_in(&frame([0.0; 3], Z, s), 15.0, 4.0)?)?;
    round(&b, edges_where(&b, |p| p[2].abs() < 1e-7 && p[0].hypot(p[1]) < 20.0)?, 1.0)
}

/// What rounds of radius `r` along the slant edges of a square pyramid of side `a` and height `h`
/// take off: along each edge the wedge outside the ball's track, from the base to the ball under
/// the tip, and round the tip the space between the ball and the four faces.
fn pyramid_take(a: f64, h: f64, r: f64) -> f64 {
    type V = [f64; 3];
    let sub = |p: V, q: V| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let add = |p: V, q: V, k: f64| [p[0] + k * q[0], p[1] + k * q[1], p[2] + k * q[2]];
    let dot = |p: V, q: V| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: V, q: V| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
    let len = |p: V| dot(p, p).sqrt();
    let unit = |p: V| { let l = len(p); [p[0] / l, p[1] / l, p[2] / l] };
    let tip = [0.0, 0.0, h];
    // outward normal of the face towards +x, and of the one towards +y
    let n1 = unit([h, 0.0, 0.5 * a]);
    let n2 = unit([0.0, h, 0.5 * a]);
    let c = [0.0, 0.0, h - r / n1[2]]; // r from every face
    let e = unit([0.5 * a, 0.5 * a, -h]); // down the edge between them
    let (t1, t2) = (add(c, n1, r), add(c, n2, r));
    let foot = add(tip, e, dot(sub(c, tip), e)); // the edge's point beside the centre
    let tet = |p: V, q: V| dot(sub(p, tip), cross(sub(q, tip), sub(c, tip))).abs() / 6.0;
    let angle = |p: V, q: V, w: V| {
        let (p, q, w) = (unit(sub(p, c)), unit(sub(q, c)), unit(sub(w, c)));
        2.0 * dot(p, cross(q, w)).abs().atan2(1.0 + dot(p, q) + dot(q, w) + dot(w, p))
    };
    let tip_part = 4.0 * (tet(t1, foot) + tet(t2, foot) - r.powi(3) / 3.0 * (angle(tip, t1, foot) + angle(tip, t2, foot)));
    // square to the edge: kite of the edge, both feet and the centre, less the sector
    let q = dot(n1, n2).acos();
    let kite = r * r * (0.5 * q).tan();
    let area = kite - 0.5 * r * r * q;
    // the area's centroid lies on the line from the centre to the edge
    let out = unit(sub(foot, c));
    let reach = r / (0.5 * q).cos();
    let kite_mid = (reach + r * (0.5 * q).cos()) / 3.0;
    let sector_mid = 4.0 * r * (0.5 * q).sin() / (3.0 * q);
    let mid = add(c, out, (kite * kite_mid - 0.5 * r * r * q * sector_mid) / area);
    // along the edge from the centre's section down to the base z = 0
    tip_part + 4.0 * area * (-mid[2] / e[2])
}

fn main() {
    scx_edge_cases::drive::main("a2-edges", cases());
}
