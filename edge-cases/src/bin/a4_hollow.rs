//! Area 4: shells, offsets and drafts at the size where a face, a round or the whole hollow goes.

use scx_brep::{Brep, FaceId};
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, integral, solid};
use scx_offset::Join;
use scx_surface::Surface;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const SEAMS: [f64; 4] = [0.0, 37.0, 90.0, 180.0];

struct Out(Vec<Case>);
impl Out {
    fn add(&mut self, id: impl AsRef<str>, family: &'static str, input: impl Into<String>, want: Want, how: &str, run: impl Fn() -> R<Brep> + Send + Sync + 'static) {
        self.0.push(Case::new(format!("a4-{}", id.as_ref()), family, input, want, how, run));
    }
}

fn ball(r: f64) -> f64 { 4.0 / 3.0 * PI * r.powi(3) }
fn cone(r: f64, h: f64) -> f64 { PI * r * r * h / 3.0 }
fn flat_at(b: &Brep, p: [f64; 3]) -> R<Vec<FaceId>> { Ok(vec![face_at(b, p)?]) }
/// Every face whose surface is no plane square to z.
fn sides(b: &Brep) -> Vec<FaceId> {
    faces_where(b, |s| !matches!(s, Surface::Plane(p) if p.frame().z().z.abs() > 0.999_999))
}
fn curved(b: &Brep) -> Vec<FaceId> { faces_where(b, |s| !matches!(s, Surface::Plane(_))) }
fn upright(b: &Brep, h: f64) -> R<Vec<scx_brep::EdgeId>> {
    let _ = h;
    let v: Vec<_> = b.edges().filter(|e| !is_seam(e)).filter(|e| {
        let p = points_on(e, 2);
        p.len() == 3 && (p[0][0] - p[2][0]).abs() + (p[0][1] - p[2][1]).abs() < 1e-9
    }).map(|e| e.id()).collect();
    Ok(v)
}
/// A block `a` x `b` x `h` with upright edges round `r`.
fn rounded_block(a: f64, b: f64, h: f64, r: f64) -> R<Brep> {
    let k = bx([0.0; 3], [a, b, h])?;
    let e = upright(&k, h)?;
    round(&k, e, r)
}
/// Its outline's area moved in by `w`, sharp once the round is gone.
fn rounded_area(a: f64, b: f64, r: f64, w: f64) -> f64 {
    (a - 2.0 * w) * (b - 2.0 * w) - (4.0 - PI) * (r - w).max(0.0).powi(2)
}
/// A block with all edges round `r`.
fn rounded_volume([a, b, c]: [f64; 3], r: f64) -> f64 {
    let (a, b, c) = (a - 2.0 * r, b - 2.0 * r, c - 2.0 * r);
    a * b * c + 2.0 * r * (a * b + b * c + c * a) + PI * r * r * (a + b + c) + ball(r)
}
fn ell(leg: f64, h: f64) -> R<Brep> {
    extrude(polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, leg], [leg, leg], [leg, 20.0], [0.0, 20.0]]), vec![], &at([0.0; 3]), [0.0, h])
}
fn stadium(r: f64, h: f64, s: f64) -> R<Brep> {
    union(&union(&bx([-10.0, -r, 0.0], [20.0, 2.0 * r, h])?, &cyl([10.0, 0.0, 0.0], r, h, s)?)?, &cyl([-10.0, 0.0, 0.0], r, h, s)?)
}
/// The solid under `area(z)` between `0` and `h`.
fn stack(h: f64, area: impl Fn(f64) -> f64) -> f64 { integral(&area, 0.0, h, 1e-9) }
/// Lens of two discs.
fn lens(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b { return 0.0; }
    let x = (d * d + a * a - b * b) / (2.0 * d);
    let cap = |r: f64, x: f64| r * r * (x / r).clamp(-1.0, 1.0).acos() - x * (r * r - x * x).max(0.0).sqrt();
    cap(a, x) + cap(b, d - x)
}

fn cases() -> Vec<Case> {
    let mut o = Out(Vec::new());

    // ---- shells: a seam that runs into the open edge
    for s in SEAMS {
        let post = move || cyl([0.0; 3], 5.0, 10.0, s);
        o.add(format!("cup-s{s}"), "seam on the open edge", format!("post R5 x 10, seam {s}, open top, wall 1"), solid(PI * 106.0).faces(5), "cylinders", move || { let b = post()?; shell(&b, &flat_at(&b, [0.0, 0.0, 10.0])?, 1.0) });
        o.add(format!("tube-s{s}"), "seam on the open edge", format!("post R5 x 10, seam {s}, both ends open, wall 1"), solid(PI * 90.0).faces(4), "cylinders", move || { let b = post()?; shell(&b, &[face_at(&b, [0.0, 0.0, 10.0])?, face_at(&b, [0.0; 3])?], 1.0) });
        o.add(format!("cup-out-s{s}"), "seam on the open edge", format!("post R5 x 10, seam {s}, open top, wall 1 outside"), solid(PI * (36.0 * 11.0 - 250.0)).faces(5), "cylinders", move || { let b = post()?; shell(&b, &flat_at(&b, [0.0, 0.0, 10.0])?, -1.0) });
        o.add(format!("cone-cup-s{s}"), "seam on the open edge", format!("cone R5 x 12, seam {s}, open base, wall 1"), solid(cone(5.0, 12.0) - cone(47.0 / 12.0, 9.4)), "cones", move || { let b = cone_in(&frame([0.0; 3], Z, s), 5.0, 0.0, 12.0)?; shell(&b, &flat_at(&b, [0.0; 3])?, 1.0) });
        o.add(format!("cone-closed-s{s}"), "tip of a cone", format!("cone R5 x 12, seam {s}, closed hollow, wall 1"), solid(cone(5.0, 12.0) * (1.0 - 0.7f64.powi(3))), "the inset cone is the cone times 0.7", move || shell(&cone_in(&frame([0.0; 3], Z, s), 5.0, 0.0, 12.0)?, &[], 1.0));
        for (k, ax) in [("z", Z), ("x", X), ("diag", [1.0, 1.0, 1.0])] {
            let half = move || cut(&sphere_in(&frame([0.0; 3], ax, s), 5.0)?, &bx([-9.0, -9.0, 0.0], [18.0, 18.0, 9.0])?);
            o.add(format!("bowl-{k}-s{s}"), "pole and seam on the open edge", format!("lower half of a ball R5 (axis {k}, seam {s}), flat open, wall 1"), solid(0.5 * (ball(5.0) - ball(4.0))).faces(3), "half balls", move || { let b = half()?; shell(&b, &flat_at(&b, [0.0; 3])?, 1.0) });
            let ringed = move || cut(&torus_in(&frame([0.0; 3], ax, s), 10.0, 3.0)?, &bx([-20.0, -20.0, 0.0], [40.0, 40.0, 20.0])?);
            if k != "diag" {
                o.add(format!("half-ring-{k}-s{s}"), "pole and seam on the open edge", format!("lower half of a ring R10 / r3 (axis {k}, seam {s}), flats open, wall 1"), solid(PI * PI * 10.0 * 5.0), "half of Pappus' ring", move || {
                    let b = ringed()?;
                    let open = faces_where(&b, |s| matches!(s, Surface::Plane(_)));
                    shell(&b, &open, 1.0)
                });
            }
        }
        o.add(format!("side-open-s{s}"), "only the side is open", format!("post R5 x 10, seam {s}, only its wall open, wall 1"), Want::Sound, "two loose discs, or a refusal", move || { let b = post()?; let f = curved(&b); shell(&b, &f, 1.0) });
        // a neighbour that runs on smoothly past the open edge
        for w in [1.0, 2.0, 3.0] {
            o.add(format!("open-rounded-top-w{w}-s{s}"), "open face runs on smoothly", format!("post R5 x 10, seam {s}, top rim round R2, the flat top open, wall {w}"), Want::Sound, "the wall's end at a smooth edge is the kernel's to choose", move || {
                let b = post()?; let b = round(&b, edges_where(&b, |p| p[2] > 10.0 - 1e-7)?, 2.0)?; shell(&b, &flat_at(&b, [0.0, 0.0, 10.0])?, w) });
        }
    }

    // ---- shells: a wall as thick as the body allows
    for (name, w) in [("small", 1.0f64), ("just-under-1e-4", 5.0 - 1e-4), ("just-under-2e-5", 5.0 - 2e-5), ("all", 5.0), ("more", 5.1)] {
        let gone = w >= 5.0;
        let want = |v: f64| if gone { Want::Sound } else { solid(v) };
        o.add(format!("ball-wall-{name}"), "wall as thick as the body allows", format!("ball R5, closed hollow, wall {w}"), want(ball(5.0) - ball(5.0 - w)), "balls", move || shell(&sphere_in(&at([0.0; 3]), 5.0)?, &[], w));
        o.add(format!("cube-wall-{name}"), "wall as thick as the body allows", format!("cube 10, closed hollow, wall {w}"), want(1000.0 - (10.0 - 2.0 * w).powi(3)), "cubes", move || shell(&bx([0.0; 3], [10.0; 3])?, &[], w));
        o.add(format!("post-wall-{name}"), "wall as thick as the body allows", format!("post R5 x 20, closed hollow, wall {w}"), want(PI * 500.0 - PI * (5.0 - w).powi(2) * (20.0 - 2.0 * w)), "cylinders", move || shell(&cyl([0.0; 3], 5.0, 20.0, 37.0)?, &[], w));
        o.add(format!("ell-wall-{name}"), "wall as thick as the body allows", format!("L prism 20 x 20, legs 10, height 30, open top, wall {w}"), want(9000.0 - ((20.0 - 2.0 * w).powi(2) - 100.0) * (30.0 - w)), "the outline moved in", move || { let b = ell(10.0, 30.0)?; shell(&b, &flat_at(&b, [5.0, 5.0, 30.0])?, w) });
    }
    for (name, w) in [("small", 1.0f64), ("just-under", 10.0 / 3.0 - 1e-4), ("all", 10.0 / 3.0)] {
        let k = 1.0 - w / (10.0 / 3.0);
        o.add(format!("cone-wall-{name}"), "wall as thick as the body allows", format!("cone R5 x 12, closed hollow, wall {w:.6}"), if k < 1e-9 { Want::Sound } else { solid(cone(5.0, 12.0) * (1.0 - k.powi(3))) }, "the cone scaled about its inscribed ball's centre", move || shell(&cone_in(&at([0.0; 3]), 5.0, 0.0, 12.0)?, &[], w));
    }
    for (name, w) in [("small", 1.0f64), ("just-under", 3.0 - 1e-4), ("all", 3.0)] {
        o.add(format!("ring-wall-{name}"), "wall as thick as the body allows", format!("ring R10 / r3, closed hollow, wall {w}"), if w >= 3.0 { Want::Sound } else { solid(2.0 * PI * PI * 10.0 * (9.0 - (3.0 - w).powi(2))) }, "Pappus", move || shell(&torus_in(&at([0.0; 3]), 10.0, 3.0)?, &[], w));
    }

    // ---- shells: a wall as thick as a round's radius, or a step's height
    for (name, w) in [("less", 1.0), ("just-under", 2.0 - 1e-4), ("equal", 2.0), ("just-over", 2.0 + 1e-4), ("more", 2.5)] {
        o.add(format!("tray-round-{name}"), "wall equal to a round's radius", format!("block 20 x 20 x 10, upright edges round R2, open top, wall {w}"), solid(rounded_area(20.0, 20.0, 2.0, 0.0) * 10.0 - rounded_area(20.0, 20.0, 2.0, w) * (10.0 - w)), "the outline moved in; sharp once the round is gone", move || { let b = rounded_block(20.0, 20.0, 10.0, 2.0)?; shell(&b, &flat_at(&b, [10.0, 10.0, 10.0])?, w) });
        o.add(format!("soft-box-{name}"), "wall equal to a round's radius", format!("block 20 x 16 x 12, all edges round R2, closed hollow, wall {w}"),
            solid(rounded_volume([20.0, 16.0, 12.0], 2.0) - rounded_volume([20.0 - 2.0 * w, 16.0 - 2.0 * w, 12.0 - 2.0 * w], (2.0 - w).max(0.0))), "rounded blocks", move || { let b = bx([0.0; 3], [20.0, 16.0, 12.0])?; let b = round(&b, edges_where(&b, |_| true)?, 2.0)?; shell(&b, &[], w) });
        let pad = move || union(&bx([0.0; 3], [20.0, 20.0, 10.0])?, &bx([0.0, 0.0, 10.0], [10.0, 20.0, 2.0])?);
        let inner = move |w: f64| {
            // the low part, and the pad's part over it
            (20.0 - 2.0 * w).powi(2) * (10.0 - 2.0 * w) + (10.0 - 2.0 * w) * (20.0 - 2.0 * w) * 2.0
        };
        o.add(format!("stepped-{name}"), "wall equal to a step", format!("block 20 x 20 x 10 with a pad 10 x 20 x 2 on half its top, closed hollow, wall {w}"), solid(4400.0 - inner(w)), "two blocks", move || shell(&pad()?, &[], w));
        o.add(format!("stepped-below-{name}"), "wall equal to a step", format!("the same block with its pad, bottom open, wall {w}"), solid(4400.0 - (20.0 - 2.0 * w).powi(2) * (10.0 - w) - (10.0 - 2.0 * w) * (20.0 - 2.0 * w) * 2.0), "two blocks", move || { let b = pad()?; shell(&b, &flat_at(&b, [15.0, 10.0, 0.0])?, w) });
        // a bore whose wall comes to 2 from the block's side: the two walls meet at 1
        let v = 0.5 * w;
        let hole = move || cut(&bx([0.0; 3], [20.0, 20.0, 10.0])?, &cyl([5.0, 10.0, -1.0], 3.0, 12.0, 180.0)?);
        let cavity = {
            let r = 3.0 + v; // the bore grown, and what of it lies in the inset outline
            let past = (r - (5.0 - v)).max(0.0);
            let x = r - past;
            let seg = r * r * (x / r).clamp(-1.0, 1.0).acos() - x * (r * r - x * x).max(0.0).sqrt();
            ((20.0 - 2.0 * v).powi(2) - PI * r * r + seg) * (10.0 - 2.0 * v)
        };
        o.add(format!("bore-near-side-{name}"), "two walls meet", format!("block 20 x 20 x 10 with a through bore R3, 2 from a side, closed hollow, wall {v}"),
            if v == 1.0 { Want::Sound } else { solid(4000.0 - PI * 90.0 - cavity).within(1e-6) }, "the inset outline less the grown bore", move || shell(&hole()?, &[], v));
    }

    // ---- shells: corners where curved faces meet, and more than three planes
    o.add("two-bars", "corner of several curved faces", "common part of two bars R5 at right angles, closed hollow, wall 1", solid(16.0 / 3.0 * (125.0 - 64.0)), "Steinmetz", || shell(&common(&cyl_in(&frame([0.0, 0.0, -10.0], Z, 0.0), 5.0, 20.0)?, &cyl_in(&frame([-10.0, 0.0, 0.0], X, 0.0), 5.0, 20.0)?)?, &[], 1.0));
    o.add("three-bars", "corner of several curved faces", "common part of three bars R5 at right angles, closed hollow, wall 1", solid(8.0 * (2.0 - 2f64.sqrt()) * 61.0), "Steinmetz", || {
        let two = common(&cyl_in(&frame([0.0, 0.0, -10.0], Z, 0.0), 5.0, 20.0)?, &cyl_in(&frame([-10.0, 0.0, 0.0], X, 0.0), 5.0, 20.0)?)?;
        shell(&common(&two, &cyl_in(&frame([0.0, -10.0, 0.0], [0.0, 1.0, 0.0], 0.0), 5.0, 20.0)?)?, &[], 1.0)
    });
    let pyr = |a: f64, b: f64| move || loft_to_point(polygon(&[[0.0, 0.0], [a, 0.0], [a, b], [0.0, b]]), &at([0.0; 3]), [0.5 * a, 0.5 * b, 10.0]);
    // every face moved in by one: the four slopes and the base
    let inset = |a: f64, b: f64, w: f64| {
        let dx = |z: f64| 0.5 * a * (1.0 - z / 10.0) - w * (1.0f64 + (0.05 * a).powi(2)).sqrt();
        let dy = |z: f64| 0.5 * b * (1.0 - z / 10.0) - w * (1.0f64 + (0.05 * b).powi(2)).sqrt();
        let top = (10.0 * (1.0 - w * (1.0f64 + (0.05 * a).powi(2)).sqrt() / (0.5 * a))).min(10.0 * (1.0 - w * (1.0f64 + (0.05 * b).powi(2)).sqrt() / (0.5 * b)));
        integral(&|z: f64| 4.0 * dx(z) * dy(z), w, top, 1e-10)
    };
    o.add("pyramid-square-hollow", "tip of four faces", "pyramid 10 x 10 x 10, closed hollow, wall 1", solid(1000.0 / 3.0 - inset(10.0, 10.0, 1.0)), "sections of the inset planes", move || shell(&pyr(10.0, 10.0)()?, &[], 1.0));
    o.add("pyramid-oblong-hollow", "tip of four faces", "pyramid 10 x 6 x 10, closed hollow, wall 1: the inset tip is a ridge", solid(200.0 - inset(10.0, 6.0, 1.0)), "sections of the inset planes", move || shell(&pyr(10.0, 6.0)()?, &[], 1.0));
    o.add("pyramid-oblong-open", "tip of four faces", "pyramid 10 x 6 x 10, base open, wall 1", solid(200.0 - {
        let q = |a: f64| 1.0 * (1.0f64 + (0.05 * a).powi(2)).sqrt();
        let top = 10.0 * (1.0 - q(6.0) / 3.0);
        integral(&|z: f64| 4.0 * (5.0 * (1.0 - z / 10.0) - q(10.0)) * (3.0 * (1.0 - z / 10.0) - q(6.0)), 0.0, top, 1e-10)
    }), "sections of the inset planes", move || { let b = pyr(10.0, 6.0)()?; shell(&b, &flat_at(&b, [5.0, 3.0, 0.0])?, 1.0) });
    o.add("pyramid-oblong-grown", "tip of four faces", "pyramid 10 x 6 x 10, every face moved out by 1", Want::Sound, "the grown tip is a ridge", move || offset_all(&pyr(10.0, 6.0)()?, 1.0));

    // ---- offsets at the least radius
    for (name, d) in [("in-just-under", -(2.0 - 1e-4)), ("in-all", -2.0), ("out", 2.0), ("out-just-under", 3.0 - 1e-4), ("out-to-the-axis", 3.0), ("out-past", 3.001)] {
        let r: f64 = 2.0 + d;
        o.add(format!("ring-by-{name}"), "offset equal to the least radius", format!("ring R5 / r2, every face moved by {d}"), if d == -2.0 { Want::Refusal } else if r >= 5.0 { Want::Sound } else { solid(2.0 * PI * PI * 5.0 * r * r) }, "Pappus", move || offset_all(&torus_in(&at([0.0; 3]), 5.0, 2.0)?, d));
    }
    for (name, d) in [("less", 1.0f64), ("just-under", 2.0 - 1e-4), ("equal", 2.0), ("just-over", 2.0 + 1e-4), ("more", 2.5)] {
        o.add(format!("inner-round-{name}"), "offset equal to the least radius", format!("L prism 20 x 20, legs 5, height 10, its inner upright edge round R2, every face moved out by {d}"),
            solid(((20.0 + 2.0 * d).powi(2) - 225.0 + (1.0 - PI / 4.0) * (2.0 - d).max(0.0).powi(2)) * (10.0 + 2.0 * d)), "the outline moved out; sharp once the round is gone", move || { let b = ell(5.0, 10.0)?; offset_all(&round(&b, vec![edge_at(&b, [5.0, 5.0, 5.0])?], 2.0)?, d) });
        o.add(format!("hole-closes-{name}"), "a hole or slot closes", format!("plate 20 x 20 x 10 with a through hole R2, every face moved out by {d}"),
            solid(((20.0 + 2.0 * d).powi(2) - PI * (2.0 - d).max(0.0).powi(2)) * (10.0 + 2.0 * d)), "block less bore", move || offset_all(&cut(&bx([0.0; 3], [20.0, 20.0, 10.0])?, &cyl([10.0, 10.0, -1.0], 2.0, 12.0, 37.0)?)?, d));
        o.add(format!("slot-closes-{name}"), "a hole or slot closes", format!("block 20 x 20 x 10 with a slot 4 wide and 5 deep across its top, every face moved out by {d}"),
            solid((20.0 + 2.0 * d).powi(2) * (10.0 + 2.0 * d) - (4.0 - 2.0 * d).max(0.0) * 5.0 * (20.0 + 2.0 * d)), "block less slot", move || offset_all(&cut(&bx([0.0; 3], [20.0, 20.0, 10.0])?, &bx([8.0, -1.0, 5.0], [4.0, 22.0, 9.0])?)?, d));
        o.add(format!("soft-block-in-{name}"), "offset equal to the least radius", format!("block 20 x 16 x 12, all edges round R2, every face moved in by {d}"),
            solid(rounded_volume([20.0 - 2.0 * d, 16.0 - 2.0 * d, 12.0 - 2.0 * d], (2.0 - d).max(0.0))), "rounded blocks", move || { let b = bx([0.0; 3], [20.0, 16.0, 12.0])?; offset_all(&round(&b, edges_where(&b, |_| true)?, 2.0)?, -d) });
        // one face only
        o.add(format!("bore-grows-to-side-{name}"), "a moved face reaches another", format!("block 20 x 20 x 10 with a through bore R3, 2 from a side, its wall moved out by {d}"),
            if d == 2.0 { Want::Sound } else { solid(4000.0 - 10.0 * { let r = 3.0 + d; let x = r.min(5.0); PI * r * r - (r * r * (x / r).acos() - x * (r * r - x * x).max(0.0).sqrt()) }) }, "block less the part of the bore inside it", move || {
                let b = cut(&bx([0.0; 3], [20.0, 20.0, 10.0])?, &cyl([5.0, 10.0, -1.0], 3.0, 12.0, 180.0)?)?; let f = curved(&b); offset(&b, &f, -d) });
        o.add(format!("boss-top-down-{name}"), "a moved face reaches another", format!("plate 20 x 20 x 10 with a boss R4 x 2, the boss's top moved down by {d}"),
            if d > 2.0 { Want::Sound } else { solid(4000.0 + PI * 16.0 * (2.0 - d)) }, "plate and boss", move || {
                let b = union(&bx([-10.0, -10.0, -10.0], [20.0, 20.0, 10.0])?, &cyl([0.0; 3], 4.0, 2.0, 37.0)?)?; let f = flat_at(&b, [0.0, 0.0, 2.0])?; offset(&b, &f, -d) });
        o.add(format!("boss-wall-in-{name}"), "a moved face reaches another", format!("plate 20 x 20 x 10 with a boss R2 x 5, the boss's wall moved in by {d}"),
            if d > 2.0 { Want::Sound } else { solid(4000.0 + PI * (2.0 - d).powi(2) * 5.0) }, "plate and boss", move || {
                let b = union(&bx([-10.0, -10.0, -10.0], [20.0, 20.0, 10.0])?, &cyl([0.0; 3], 2.0, 5.0, 37.0)?)?; let f = curved(&b); offset(&b, &f, -d) });
    }
    for s in SEAMS {
        for (name, d) in [("out", 1.0f64), ("in", -1.0), ("in-most", -(10.0 - 1e-3))] {
            o.add(format!("stadium-by-{name}-s{s}"), "seam where a flat runs into a round", format!("stadium 40 x 20 x 30, seams {s}, every face moved by {d}"),
                solid((40.0 * (10.0 + d) + PI * (10.0 + d).powi(2)) * (30.0 + 2.0 * d)), "the outline moved", move || offset_all(&stadium(10.0, 30.0, s)?, d));
        }
        o.add(format!("stadium-tray-s{s}"), "seam where a flat runs into a round", format!("stadium 40 x 20 x 30, seams {s}, open top, wall 1"), solid((400.0 + PI * 100.0) * 30.0 - (360.0 + PI * 81.0) * 29.0), "the outline moved in", move || { let b = stadium(10.0, 30.0, s)?; shell(&b, &flat_at(&b, [0.0, 0.0, 30.0])?, 1.0) });
        o.add(format!("stadium-flat-out-s{s}"), "a face moved past its smooth neighbours", format!("stadium 40 x 20 x 30, seams {s}, one flat side moved out by 1"), Want::Sound, "the round ends no longer meet it smoothly", move || { let b = stadium(10.0, 30.0, s)?; let f = flat_at(&b, [0.0, 10.0, 15.0])?; offset(&b, &f, 1.0) });
        o.add(format!("stadium-flat-in-s{s}"), "a face moved past its smooth neighbours", format!("stadium 40 x 20 x 30, seams {s}, one flat side moved in by 1"),
            solid((400.0 + PI * 100.0) * 30.0 - 30.0 * (20.0 + { let c: f64 = 9.0; 100.0 * (c / 10.0).acos() - c * (100.0 - c * c).sqrt() })), "a slab and two half caps", move || { let b = stadium(10.0, 30.0, s)?; let f = flat_at(&b, [0.0, 10.0, 15.0])?; offset(&b, &f, -1.0) });
    }
    // rounded outer join
    o.add("ell-round-join", "corner join", "L prism 20 x 20, legs 10, height 30, open top, wall 1 inside, round join", solid(9000.0 - (324.0 - 100.0 + (1.0 - PI / 4.0)) * 29.0), "the hollow goes round the inward corner on an arc", || { let b = ell(10.0, 30.0)?; shell_join(&b, &flat_at(&b, [5.0, 5.0, 30.0])?, 1.0, Join::Round) });

    // ---- draft up to the angle that closes the top
    for (name, t) in [("small", 5f64.to_radians().tan()), ("just-under", 0.5 - 1e-5), ("closing", 0.5), ("past", 0.51)] {
        let deg = t.atan().to_degrees();
        let height = (5.0 / t).min(10.0);
        let want = |v: f64| if t > 0.5 { Want::Sound } else { solid(v) };
        o.add(format!("draft-cube-{name}"), "draft closes the top", format!("cube 10, four sides drafted {deg:.6} deg about the bottom"), want(stack(height, |z| (10.0 - 2.0 * t * z).powi(2))), "sections", move || { let b = bx([0.0; 3], [10.0; 3])?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
        o.add(format!("draft-oblong-{name}"), "draft closes the top", format!("block 16 x 10 x 10, four sides drafted {deg:.6} deg about the bottom"), want(stack(height, |z| (10.0 - 2.0 * t * z) * (16.0 - 2.0 * t * z))), "sections", move || { let b = bx([0.0; 3], [16.0, 10.0, 10.0])?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
        for s in SEAMS {
            o.add(format!("draft-post-{name}-s{s}"), "draft closes the top", format!("post R5 x 10, seam {s}, wall drafted {deg:.6} deg about the bottom"), want(stack(height, |z| PI * (5.0 - t * z).powi(2))), "sections", move || { let b = cyl([0.0; 3], 5.0, 10.0, s)?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
            o.add(format!("draft-stadium-{name}-s{s}"), "draft closes the top", format!("stadium 30 x 10 x 10, seams {s}, all sides drafted {deg:.6} deg about the bottom"), want(stack(height, |z| { let r = 5.0 - t * z; 40.0 * r + PI * r * r })), "sections", move || { let b = stadium(5.0, 10.0, s)?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
        }
        // rounds that run out on the way up
        let tr = 0.4 * t; // 0.2 at the closing angle: the round R2 is used up at the top
        let deg = tr.atan().to_degrees();
        o.add(format!("draft-rounded-{name}"), "draft uses up a round", format!("block 20 x 20 x 10, upright edges round R2, all sides drafted {deg:.6} deg: the round's radius at the top is {:.6}", 2.0 - 10.0 * tr),
            if tr > 0.2 { Want::Sound } else { solid(stack(10.0, |z| rounded_area(20.0, 20.0, 2.0, tr * z))) }, "sections", move || { let b = rounded_block(20.0, 20.0, 10.0, 2.0)?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
        o.add(format!("draft-hole-{name}"), "draft closes a hole", format!("block 20 x 20 x 10 with a through hole R2, its wall drafted {deg:.6} deg about the top: radius at the bottom {:.6}", 2.0 - 10.0 * tr),
            if tr > 0.2 { Want::Sound } else { solid(4000.0 - stack(10.0, |z| PI * (2.0 - tr * z).powi(2))) }, "block less a cone", move || {
                let b = cut(&bx([-10.0, -10.0, 0.0], [20.0, 20.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 2.0, 12.0, 37.0)?)?; let f = curved(&b); draft(&b, &f, 10.0, deg) });
    }
    o.add("draft-mid", "draft closes the top", "cube 10, four sides drafted 5 deg about the middle", solid(stack(10.0, |z| (10.0 - 2.0 * 5f64.to_radians().tan() * (z - 5.0)).powi(2))), "sections", || { let b = bx([0.0; 3], [10.0; 3])?; let f = sides(&b); draft(&b, &f, 5.0, 5.0) });
    for (name, deg) in [("89.9", 89.9f64), ("90", 90.0)] {
        o.add(format!("draft-by-{name}"), "draft by an angle with no result", format!("cube 10, four sides drafted {deg} deg"), if deg < 90.0 { solid(500.0 / 3.0 * (90.0 - deg).to_radians().tan()) } else { Want::Refusal }, "a flat pyramid; at 90 deg nothing", move || { let b = bx([0.0; 3], [10.0; 3])?; let f = sides(&b); draft(&b, &f, 0.0, deg) });
    }
    o.add("draft-top", "draft by an angle with no result", "cube 10, its top drafted 5 deg, pull square to it", Want::Refusal, "the top has no hinge", || { let b = bx([0.0; 3], [10.0; 3])?; let f = flat_at(&b, [5.0, 5.0, 10.0])?; draft(&b, &f, 0.0, 5.0) });
    for s in SEAMS {
        // the body less what the leaning plane cuts off: over the flat, and half a segment of each round beside it
        let lean = |deg: f64, flat: f64, r: f64, rounds: f64, below: f64| {
            let t = deg.to_radians().tan();
            integral(&|z: f64| { let d = (z + below) * t; flat * d + 0.5 * rounds * (r * r * (1.0 - d / r).acos() - (r - d) * (2.0 * r * d - d * d).sqrt()) }, 0.0, 10.0, 1e-9)
        };
        for deg in [0.5, 5.0] {
            o.add(format!("draft-one-flat-{deg}-s{s}"), "one of several smooth neighbours drafted", format!("stadium 30 x 10 x 10, seams {s}, one flat side drafted {deg} deg about the bottom"),
                solid((200.0 + PI * 25.0) * 10.0 - lean(deg, 20.0, 5.0, 2.0, 0.0)).within(1e-6), "the body less the space over the leaning plane (circle segments, integral over the height)",
                move || { let b = stadium(5.0, 10.0, s)?; let f = flat_at(&b, [0.0, 5.0, 5.0])?; draft(&b, &f, 0.0, deg) });
        }
        if s == 0.0 {
            for deg in [0.5, 2.0, 5.0] {
                let cut_off = lean(deg, 18.0, 2.0, 1.0, 0.0);
                let block = || { let b = bx([0.0; 3], [20.0, 20.0, 10.0])?; let e = edges_where(&b, |p| (p[0] - 20.0).abs() < 1e-9 && (p[1] - 20.0).abs() < 1e-9)?; round(&b, e, 2.0) };
                let want = 4000.0 - 40.0 * (1.0 - 0.25 * PI) - cut_off;
                o.add(format!("draft-beside-round-{deg}"), "one of several smooth neighbours drafted", format!("block 20 x 20 x 10, one upright edge round R2, a side beside that round drafted {deg} deg about the bottom"),
                    solid(want).within(1e-6).faces(7), "the body less the space over the leaning plane", move || { let b = block()?; let f = flat_at(&b, [8.0, 20.0, 5.0])?; draft(&b, &f, 0.0, deg) });
                for below in [1e-3, 0.1, 2.0] {
                    o.add(format!("draft-beside-round-{deg}-hinge-{below}-below"), "one of several smooth neighbours drafted", format!("the same block, that side drafted {deg} deg about a plane {below} below the bottom"),
                        solid(4000.0 - 40.0 * (1.0 - 0.25 * PI) - lean(deg, 18.0, 2.0, 1.0, below)).within(1e-6).faces(7), "the body less the space over the leaning plane", move || { let b = block()?; let f = flat_at(&b, [8.0, 20.0, 5.0])?; draft(&b, &f, -below, deg) });
                }
                o.add(format!("draft-beside-round-{deg}-as-cut"), "one of several smooth neighbours drafted", format!("the same block cut by the plane that leans {deg} deg about the bottom edge of that side"),
                    solid(want).within(1e-6).faces(7), "the body less the space over the leaning plane", move || {
                        let t = deg.to_radians().tan();
                        let over = block_in(&scx_num::frame::Frame::new(p3([-50.0, 20.0 - 50.0 * t, 50.0]), v3([0.0, 1.0, t]), v3([1.0, 0.0, 0.0])).expect("frame"), [100.0, 100.0, 50.0])?;
                        cut(&block()?, &over)
                    });
            }
        }
    }

    // ---- a shell of a body with a cusp: the area between two touching circles and their tangent
    {
        let profile = |c: f64| {
            // two circles R5 about (-5, 5) and (5, 5), the line y = 0; the area under both, moved in by c
            let r = 5.0 + c;
            let top = 5.0 - (r * r - 25.0f64).max(0.0).sqrt();
            integral(&|x: f64| 2.0 * (5.0 - (r * r - (5.0 - x).powi(2)).max(0.0).sqrt() - c).max(0.0), 0.0, 5.0, 1e-10) * f64::from(u8::from(top > c))
        };
        for (n, c) in [("0.5", 0.5), ("1", 1.0)] {
            o.add(format!("cusps-hollow-{n}"), "faces that run out to nothing", format!("prism of height 10 on the area between two touching circles R5 and their common tangent line, closed hollow, wall {c}"),
                solid(profile(0.0) * 10.0 - profile(c) * (10.0 - 2.0 * c)).within(1e-6), "quadrature of the outline moved in", move || {
                    let g = vec![line([-5.0, 0.0], [5.0, 0.0]), arc([5.0, 5.0], [5.0, 0.0], [0.0, 5.0], false), arc([-5.0, 5.0], [0.0, 5.0], [-5.0, 0.0], false)];
                    shell(&extrude(g, vec![], &at([0.0; 3]), [0.0, 10.0])?, &[], c)
                });
        }
    }
    let _ = lens;
    o.0
}

fn main() {
    scx_edge_cases::drive::main("a4-hollow", cases());
}
