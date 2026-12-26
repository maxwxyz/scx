//! Area 3: Booleans at contacts, coincidences, poles and seams. Every volume is a closed form or a
//! quadrature given beside it.

use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, integral, solid};
use scx_brep::Brep;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const SEAMS: [f64; 4] = [0.0, 37.0, 90.0, 180.0];
/// Signed gaps around the default resolution (1e-5 mm).
const NEAR: [f64; 9] = [-1e-3, -1e-4, -2e-5, -5e-6, 0.0, 5e-6, 2e-5, 1e-4, 1e-3];

#[derive(Clone, Copy, PartialEq)]
enum Op { Join, Cut, Common }

impl Op {
    fn name(self) -> &'static str {
        match self { Op::Join => "join", Op::Cut => "cut", Op::Common => "common" }
    }
    fn run(self, a: &Brep, b: &Brep) -> R<Brep> {
        match self { Op::Join => union(a, b), Op::Cut => cut(a, b), Op::Common => common(a, b) }
    }
}

type Make = fn(f64) -> R<Brep>;

/// The three results of a pair from the volumes of A, B and what they share.
fn wants(va: f64, vb: f64, shared: f64) -> [(Op, f64); 3] {
    [(Op::Join, va + vb - shared), (Op::Cut, va - shared), (Op::Common, shared)]
}

struct Out(Vec<Case>);

impl Out {
    /// `a op b` over the seam angles of `b`; a zero volume wants nothing left.
    fn ops(&mut self, id: &str, family: &'static str, input: &str, a: fn() -> R<Brep>, b: Make, v: [f64; 3], fix: impl Fn(Op, Want) -> Want, how: &str) {
        for s in SEAMS {
            for (op, vol) in wants(v[0], v[1], v[2]) {
                let want = if vol.abs() < 1e-12 { Want::Empty } else { fix(op, solid(vol)) };
                self.0.push(Case::new(format!("a3-{id}-{}-s{s}", op.name()), family, format!("{input}; {}, seam of B at {s} deg", op.name()),
                    want, how, move || op.run(&a()?, &b(s)?)));
            }
        }
    }
    fn add(&mut self, id: String, family: &'static str, input: String, want: Want, how: &str, run: impl Fn() -> R<Brep> + Send + Sync + 'static) {
        self.0.push(Case::new(format!("a3-{id}"), family, input, want, how, run));
    }
}

fn ball(r: f64) -> f64 { 4.0 / 3.0 * PI * r.powi(3) }
fn cap(r: f64, h: f64) -> f64 { PI * h * h * (3.0 * r - h) / 3.0 }

fn cases() -> Vec<Case> {
    let mut o = Out(Vec::new());
    let cube = || bx([-10.0, -10.0, 0.0], [20.0, 20.0, 20.0]);
    let vc = 8000.0;

    // ---- a ball and a flat face
    for (axis, ax) in [("pole", Z), ("equator", X), ("tilt", [1.0, 2.0, 3.0])] {
        for s in SEAMS {
            let b = move || sphere_in(&frame([0.0, 0.0, 25.0], ax, s), 5.0);
            o.add(format!("ball-on-face-join-{axis}-s{s}"), "ball touches a face", format!("cube 20, ball R5 resting on its top, ball axis {axis}, seam {s}; join"),
                solid(vc + ball(5.0)).pieces(2).touching(), "sum of both", move || union(&cube()?, &b()?));
            let c = move || sphere_in(&frame([0.0, 0.0, 15.0], ax, s), 5.0);
            o.add(format!("ball-under-face-cut-{axis}-s{s}"), "ball touches a face", format!("cube 20, ball R5 inside touching the top face, ball axis {axis}, seam {s}; cut"),
                solid(vc - ball(5.0)).touching(), "difference", move || cut(&cube()?, &c()?));
            o.add(format!("ball-under-face-common-{axis}-s{s}"), "ball touches a face", format!("as before; intersect, axis {axis}, seam {s}"),
                solid(ball(5.0)), "the ball", move || common(&cube()?, &c()?));
            o.add(format!("ball-under-face-join-{axis}-s{s}"), "ball touches a face", format!("as before; join, axis {axis}, seam {s}"),
                solid(vc).faces(6), "the cube", move || union(&cube()?, &c()?));
        }
    }
    for g in NEAR {
        // the ball sinks by -g into the face, or stands g off it
        let shared = if g < -1e-5 { cap(5.0, -g) } else { 0.0 };
        o.add(format!("ball-near-face-{g:e}"), "ball almost touches a face", format!("cube 20, ball R5 whose lowest point is {g:e} above the top; join"),
            { let w = solid(vc + ball(5.0) - shared).touching(); if g < -1e-5 { w } else if g < 0.0 { w.any_pieces() } else { w.pieces(2) } }, "sum less the cap", move || union(&cube()?, &sphere_in(&at([0.0, 0.0, 25.0 + g]), 5.0)?));
        let left = if g < -1e-5 { cap(5.0, -g) } else { 0.0 };
        o.add(format!("ball-near-face-cut-{g:e}"), "ball almost touches a face", format!("cube 20, ball R5 inside whose highest point is {g:e} below the top; cut"),
            solid(vc - ball(5.0) + left).touching(), "difference, less the cap outside", move || cut(&cube()?, &sphere_in(&at([0.0, 0.0, 15.0 - g]), 5.0)?));
    }

    // ---- a ball about a corner, an edge's middle, a face's middle
    for (axis, ax) in [("z", Z), ("x", X), ("diag", [1.0, 1.0, 1.0])] {
        for (name, c, part) in [("corner", [10.0, 10.0, 20.0], 0.125), ("edge", [10.0, 0.0, 20.0], 0.25), ("face", [0.0, 0.0, 20.0], 0.5)] {
            for (op, vol) in wants(vc, ball(5.0), part * ball(5.0)) {
                o.add(format!("ball-about-{name}-{}-{axis}", op.name()), "ball centred on a corner, edge or face", format!("cube 20, ball R5 centred on a {name}, axis {axis}; {}", op.name()),
                    solid(vol), "that part of the ball", move || op.run(&cube()?, &sphere_in(&frame(c, ax, 0.0), 5.0)?));
            }
        }
    }

    // ---- balls touching or holding a cube's faces, edges, corners
    let half = 10.0f64;
    for (name, r) in [("faces", half), ("edges", half * 2f64.sqrt()), ("corners", half * 3f64.sqrt())] {
        let shared = match name {
            "faces" => ball(r),
            "edges" => ball(r) - 6.0 * cap(r, r - half),
            _ => vc,
        };
        for (axis, ax) in [("z", Z), ("diag", [1.0, 1.0, 1.0]), ("tilt", [1.0, 2.0, 3.0])] {
            for (op, vol) in wants(vc, ball(r), shared) {
                let want = if vol.abs() < 1e-6 { Want::Empty } else { solid(vol).touching() };
                let want = match (name, op) {
                    ("edges", Op::Join) => want.pieces(1),
                    ("edges", Op::Cut) => want.pieces(8),
                    _ => want,
                };
                o.add(format!("cube-ball-{name}-{}-{axis}", op.name()), "ball through or touching all of a cube's faces, edges or corners", format!("cube 20 about the origin's height 10, ball R{r:.9} touching its {name}, axis {axis}; {}", op.name()),
                    want, "ball less six caps", move || op.run(&cube()?, &sphere_in(&frame([0.0, 0.0, 10.0], ax, 0.0), r)?));
            }
            if name == "corners" {
                o.add(format!("ball-less-cube-corners-{axis}"), "ball through or touching all of a cube's faces, edges or corners", format!("ball R{r:.9} less the cube 20 whose corners lie on it, axis {axis}"),
                    solid(ball(r) - vc).touching(), "difference", move || cut(&sphere_in(&frame([0.0, 0.0, 10.0], ax, 0.0), r)?, &cube()?));
            }
        }
    }

    // ---- a round bar lying on a face, inside against it, in a corner
    let vr = PI * 25.0 * 20.0;
    o.ops("bar-on-face", "round bar touches a face along a line", "cube 20, bar R5 x 20 lying on its top along y", cube,
        |s| cyl_in(&frame([0.0, -10.0, 25.0], Y, s), 5.0, 20.0), [vc, vr, 0.0], |op, w| if op == Op::Join { w.pieces(2).touching() } else { w }, "sum");
    o.ops("bar-under-face", "round bar touches a face along a line", "cube 20, bar R5 through it touching the top face from inside", cube,
        |s| cyl_in(&frame([0.0, -15.0, 15.0], Y, s), 5.0, 30.0), [vc, PI * 25.0 * 30.0, vr], |_, w| w.touching(), "difference");
    o.ops("bar-in-corner", "round bar touches two faces", "cube 20, bar R5 through it touching the top and one side from inside", cube,
        |s| cyl_in(&frame([5.0, -15.0, 15.0], Y, s), 5.0, 30.0), [vc, PI * 25.0 * 30.0, vr], |op, w| if op == Op::Cut { w.pieces(2).touching() } else { w.touching() }, "difference; the corner sliver is a piece of its own");
    o.ops("bar-blind-under-face", "round bar touches a face along a line", "cube 20, bar R5 x 10 wholly inside touching the top face", cube,
        |s| cyl_in(&frame([0.0, -5.0, 15.0], Y, s), 5.0, 10.0), [vc, PI * 250.0, PI * 250.0], |_, w| w.touching(), "difference");
    for g in NEAR {
        let seg = |d: f64| { let r = 5.0f64; let h = r - d; r * r * (h / r).acos() - h * (r * r - h * h).sqrt() };
        let left = if g < -1e-5 { seg(-g) * 20.0 } else { 0.0 };
        o.add(format!("bar-near-face-cut-{g:e}"), "round bar almost touches a face", format!("cube 20, bar R5 through along y, its top line {g:e} below the top face; cut"),
            solid(vc - vr + left).touching(), "difference, less the segment outside", move || cut(&cube()?, &cyl_in(&frame([0.0, -15.0, 15.0 - g], Y, 0.0), 5.0, 30.0)?));
        o.add(format!("bar-near-face-join-{g:e}"), "round bar almost touches a face", format!("cube 20, bar R5 x 20 lying {g:e} above the top; join"),
            solid(vc + vr - left).pieces(if g < -1e-5 { 1 } else { 2 }).touching(), "sum less the shared segment", move || union(&cube()?, &cyl_in(&frame([0.0, -10.0, 25.0 + g], Y, 0.0), 5.0, 20.0)?));
    }

    // ---- a round inside or about a square: tangent to four faces, through four edges
    o.ops("square-inscribed", "round touches four faces", "square bar 20 x 20 x 20, cylinder R10 through it", cube,
        |s| cyl([0.0, 0.0, -5.0], 10.0, 30.0, s), [vc, PI * 3000.0, PI * 2000.0], |op, w| match op { Op::Cut => w.pieces(4).touching(), Op::Join => w.touching(), Op::Common => w }, "square less circle");
    o.ops("square-about", "round through four edges", "square bar 20 x 20 x 20, cylinder R 10 sqrt 2 through its upright edges", cube,
        |s| cyl([0.0, 0.0, 0.0], 10.0 * 2f64.sqrt(), 20.0, s), [vc, PI * 4000.0, vc], |_, w| w.touching(), "circle less square");
    for s in SEAMS {
        o.add(format!("round-less-square-s{s}"), "round through four edges", format!("cylinder R 10 sqrt 2 less the square bar 20 whose edges lie on it, seam {s}"),
            solid(PI * 4000.0 - vc).pieces(4).touching(), "circle less square", move || cut(&cyl([0.0; 3], 10.0 * 2f64.sqrt(), 20.0, s)?, &cube()?));
    }

    // ---- parallel cylinders touching outside and inside
    let big = || cyl([0.0; 3], 15.0, 20.0, 0.0);
    let vb = PI * 225.0 * 20.0;
    o.ops("cyl-touch-out", "parallel cylinders touch along a line", "cylinders R15 and R5 x 20, axes 20 apart", big,
        |s| cyl([20.0, 0.0, 0.0], 5.0, 20.0, s), [vb, vr, 0.0], |op, w| if op == Op::Join { w.pieces(2).touching() } else { w }, "sum");
    o.ops("cyl-touch-in", "parallel cylinders touch along a line", "cylinder R15 x 20 and R5 x 30 inside, axes 10 apart", big,
        |s| cyl([10.0, 0.0, -5.0], 5.0, 30.0, s), [vb, PI * 750.0, vr], |_, w| w.touching(), "difference");
    o.ops("cyl-touch-in-level", "parallel cylinders touch along a line", "cylinder R15 x 20 and R5 x 20 inside, level ends, axes 10 apart", big,
        |s| cyl([10.0, 0.0, 0.0], 5.0, 20.0, s), [vb, vr, vr], |op, w| if op == Op::Join { w.faces(3) } else { w.touching() }, "difference");
    o.ops("cyl-touch-in-blind", "parallel cylinders touch along a line", "cylinder R15 x 20 and R5 x 10 sunk from the top, axes 10 apart", big,
        |s| cyl([10.0, 0.0, 10.0], 5.0, 10.0, s), [vb, PI * 250.0, PI * 250.0], |_, w| w.touching(), "difference");
    for g in NEAR {
        // lens of two circles R15 and r5, axes 20 + g apart
        let lens = |d: f64| { let (a, b) = (15.0f64, 5.0f64); let x = (d * d + a * a - b * b) / (2.0 * d); let c = |r: f64, x: f64| r * r * (x / r).min(1.0).acos() - x * (r * r - x * x).max(0.0).sqrt(); c(a, x) + c(b, d - x) };
        let shared = if g < -1e-5 { lens(20.0 + g) * 20.0 } else { 0.0 };
        o.add(format!("cyl-near-out-join-{g:e}"), "parallel cylinders almost touch", format!("cylinders R15 and R5 x 20, walls {g:e} apart; join"),
            solid(vb + vr - shared).pieces(if g < -1e-5 { 1 } else { 2 }).touching(), "sum less the lens", move || union(&big()?, &cyl([20.0 + g, 0.0, 0.0], 5.0, 20.0, 180.0)?));
    }

    // ---- coaxial cylinders of one radius, seams apart; almost one radius
    for s in SEAMS {
        o.add(format!("coaxial-stack-s{s}"), "one wall of two pieces", format!("cylinder R10 z 0 to 10 and z 10 to 25, seams {s} deg apart; join"),
            solid(PI * 2500.0).faces(3), "one cylinder", move || union(&cyl([0.0; 3], 10.0, 10.0, 0.0)?, &cyl([0.0, 0.0, 10.0], 10.0, 15.0, s)?));
        o.add(format!("coaxial-overlap-s{s}"), "one wall of two pieces", format!("cylinder R10 z 0 to 10 and z 5 to 25, seams {s} deg apart; join"),
            solid(PI * 2500.0).faces(3), "one cylinder", move || union(&cyl([0.0; 3], 10.0, 10.0, 0.0)?, &cyl([0.0, 0.0, 5.0], 10.0, 20.0, s)?));
        o.add(format!("coaxial-cut-s{s}"), "one wall of two pieces", format!("cylinder R10 z 0 to 25 less R10 z 5 to 10, seams {s} deg apart"),
            solid(PI * 2000.0).pieces(2), "two cylinders", move || cut(&cyl([0.0; 3], 10.0, 25.0, 0.0)?, &cyl([0.0, 0.0, 5.0], 10.0, 5.0, s)?));
        o.add(format!("bore-refill-s{s}"), "one wall of two pieces", format!("block 40 x 40 x 10 with a bore R10 joined with the pin that fills it, seam {s}"),
            solid(16000.0).faces(6), "the block", move || {
                let b = cut(&bx([-20.0, -20.0, 0.0], [40.0, 40.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 0.0)?)?;
                union(&b, &cyl([0.0; 3], 10.0, 10.0, s)?)
            });
    }
    for g in NEAR {
        let r = 10.0 + g;
        let vol = PI * 1000.0 + PI * r * r * 15.0;
        o.add(format!("coaxial-near-{g:e}"), "almost one radius", format!("cylinder R10 z 0 to 10 and R10 + ({g:e}) z 10 to 25; join"),
            solid(vol).within(if g.abs() < 1e-5 { 2e-2 } else { 0.0 }), "sum; a step under the resolution may close", move || union(&cyl([0.0; 3], 10.0, 10.0, 0.0)?, &cyl([0.0, 0.0, 10.0], r, 15.0, 37.0)?));
        o.add(format!("pin-near-bore-{g:e}"), "almost one radius", format!("block with a bore R10, pin R10 + ({g:e}) in it; join"),
            solid(16000.0 - if g < -1e-5 { (PI * 100.0 - PI * r * r) * 10.0 } else { 0.0 }).pieces(if g < -1e-5 { 2 } else { 1 }).within(if g.abs() < 1e-5 { 1e-2 } else { 0.0 }),
            "block, less the ring gap", move || {
                let b = cut(&bx([-20.0, -20.0, 0.0], [40.0, 40.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 0.0)?)?;
                union(&b, &cyl([0.0; 3], r, 10.0, 90.0)?)
            });
    }

    for g in [1e-3, 1e-2, 0.1, 1.0, 5.0] {
        let r = 10.0 - g;
        o.add(format!("pin-loose-{g:e}"), "almost one radius", format!("block with a bore R10 and a pin {g:e} smaller, nothing touching; join"),
            solid(16000.0 - (PI * 100.0 - PI * r * r) * 10.0).pieces(2), "block, less the ring gap", move || {
                let b = cut(&bx([-20.0, -20.0, 0.0], [40.0, 40.0, 10.0])?, &cyl([0.0, 0.0, -1.0], 10.0, 12.0, 0.0)?)?;
                union(&b, &cyl([0.0; 3], r, 10.0, 90.0)?)
            });
    }

    // ---- crossing cylinders: equal radii, one just touching the other's far side
    let st = 16.0 / 3.0 * 125.0; // two bars R5 crossing square
    o.ops("steinmetz", "equal bars cross square", "bars R5 x 20 along z and x, axes crossing", || cyl([0.0, 0.0, -10.0], 5.0, 20.0, 0.0),
        |s| cyl_in(&frame([-10.0, 0.0, 0.0], X, s), 5.0, 20.0), [PI * 500.0, PI * 500.0, st], |op, w| if op == Op::Cut { w.pieces(2).touching() } else { w }, "16 r^3 / 3");
    for deg in [45.0f64, 10.0, 3.0] {
        let s = (deg as f64).to_radians().sin();
        let l = 2.0 * 5.0 / (0.5 * (deg as f64).to_radians()).sin() + 20.0;
        let shared = 16.0 * 125.0 / 3.0 / s;
        for (op, vol) in wants(PI * 25.0 * l, PI * 25.0 * l, shared) {
            let w = solid(vol);
            o.add(format!("oblique-{deg}-{}", op.name()), "equal bars cross at a flat angle", format!("bars R5 x {l:.3}, axes crossing at {deg} deg at their middles; {}", op.name()),
                if op == Op::Cut { w.pieces(2).touching() } else { w }, "16 r^3 / (3 sin angle)", move || {
                    let (a, b) = (deg.to_radians().sin(), deg.to_radians().cos());
                    op.run(&cyl([0.0, 0.0, -0.5 * l], 5.0, l, 0.0)?, &cyl_in(&frame([-0.5 * l * a, 0.0, -0.5 * l * b], [a, 0.0, b], 0.0), 5.0, l)?)
                });
        }
    }
    {
        // bar R5 across a drum R15, its far side touching the drum's: axis 10 off the drum's
        let shared = integral(&|y: f64| 2.0 * (225.0 - y * y).max(0.0).sqrt() * 2.0 * (25.0 - (y - 10.0).powi(2)).max(0.0).sqrt(), 5.0, 15.0, 1e-9);
        for s in SEAMS {
            o.add(format!("bar-touch-drum-s{s}"), "crossing cylinders touch in a point", format!("drum R15 x 40 cut by a bar R5 along x whose side touches the drum's from inside, seam {s}"),
                solid(PI * 225.0 * 40.0 - shared).within(1e-6).touching(), "quadrature", move || cut(&cyl([0.0, 0.0, -20.0], 15.0, 40.0, 0.0)?, &cyl_in(&frame([-20.0, 10.0, 0.0], X, s), 5.0, 40.0)?));
            o.add(format!("bar-touch-drum-out-s{s}"), "crossing cylinders touch in a point", format!("drum R15 x 40 joined with a bar R5 along x that touches it from outside, seam {s}"),
                solid(PI * 225.0 * 40.0 + PI * 25.0 * 40.0).pieces(2).touching(), "sum", move || union(&cyl([0.0, 0.0, -20.0], 15.0, 40.0, 0.0)?, &cyl_in(&frame([-20.0, 20.0, 0.0], X, s), 5.0, 40.0)?));
        }
    }

    // ---- a ball and a cylinder of half its size through its centre line (Viviani), and caps
    let viv = 2.0 * 1000.0 / 3.0 * (PI - 4.0 / 3.0);
    for (axis, ax) in [("z", Z), ("x", X), ("y", Y), ("diag", [1.0, 1.0, 1.0])] {
        for s in SEAMS {
            for (op, vol) in wants(ball(10.0), PI * 25.0 * 30.0, viv) {
                o.add(format!("viviani-{axis}-{}-s{s}", op.name()), "cylinder touches a ball inside", format!("ball R10 (axis {axis}) and cylinder R5 x 30 along z, axis 5 off its centre, seam {s}; {}", op.name()),
                    if op == Op::Common { solid(vol) } else { solid(vol).touching() }, "2/3 R^3 (pi - 4/3)", move || op.run(&sphere_in(&frame([0.0; 3], ax, 0.0), 10.0)?, &cyl([5.0, 0.0, -15.0], 5.0, 30.0, s)?));
            }
        }
        o.add(format!("capsule-{axis}"), "ball and cylinder of one radius", format!("cylinder R5 x 20 joined with balls R5 (axis {axis}) on both ends"),
            solid(PI * 500.0 + ball(5.0)).faces(3), "cylinder and ball", move || {
                let c = cyl([0.0; 3], 5.0, 20.0, 0.0)?;
                union(&union(&c, &sphere_in(&frame([0.0; 3], ax, 0.0), 5.0)?)?, &sphere_in(&frame([0.0, 0.0, 20.0], ax, 0.0), 5.0)?)
            });
        o.add(format!("ball-in-bore-{axis}"), "ball and cylinder of one radius", format!("block with a bore R5 joined with a ball R5 (axis {axis}) in it"),
            solid(40.0 * 40.0 * 20.0 - PI * 500.0 + ball(5.0)).pieces(2).touching(), "block less bore, plus ball; they share a circle", move || {
                let b = cut(&bx([-20.0, -20.0, 0.0], [40.0, 40.0, 20.0])?, &cyl([0.0, 0.0, -1.0], 5.0, 22.0, 0.0)?)?;
                union(&b, &sphere_in(&frame([0.0, 0.0, 10.0], ax, 37.0), 5.0)?)
            });
    }

    // ---- cone tips
    let vk = PI * 25.0 * 10.0 / 3.0;
    for s in SEAMS {
        for (name, tip, touch) in [("face", [3.0, 2.0, 20.0], 0), ("edge", [10.0, 2.0, 20.0], 0), ("corner", [10.0, 10.0, 20.0], 0)] {
            o.add(format!("tip-on-{name}-s{s}"), "cone tip on a face, edge or corner", format!("cube 20, cone R5 x 10 standing on its tip on a {name}, seam {s}; join"),
                solid(vc + vk).pieces(2 - touch).touching(), "sum", move || union(&cube()?, &cone_in(&frame(tip, Z, s), 0.0, 5.0, 10.0)?));
        }
        o.add(format!("tip-to-far-face-s{s}"), "cone tip on a face, edge or corner", format!("cube 20 less a cone R5 x 20 whose tip lies in the bottom face, seam {s}"),
            solid(vc - PI * 25.0 * 20.0 / 3.0).touching(), "difference", move || cut(&cube()?, &cone_in(&frame([0.0; 3], Z, s), 0.0, 5.0, 20.0)?));
        o.add(format!("tip-inside-s{s}"), "cone tip on a face, edge or corner", format!("cube 20 less a cone R5 x 10 sunk from the top, its tip inside, seam {s}"),
            solid(vc - vk), "difference", move || cut(&cube()?, &cone_in(&frame([0.0, 0.0, 10.0], Z, s), 0.0, 5.0, 10.0)?));
        o.add(format!("tip-to-tip-s{s}"), "cone tip on a cone tip", format!("two cones R5 x 10 tip to tip on one axis, seam {s}; join"),
            solid(2.0 * vk).pieces(2).touching(), "sum", move || union(&cone_in(&at([0.0; 3]), 5.0, 0.0, 10.0)?, &cone_in(&frame([0.0, 0.0, 10.0], Z, s), 0.0, 5.0, 10.0)?));
        // a plane through the tip and the axis halves the cone; a cut beside it touches the tip
        o.add(format!("halved-cone-s{s}"), "plane through a cone's tip", format!("cone R5 x 10 cut by a block whose side holds its axis, seam {s}"),
            solid(0.5 * vk), "half", move || cut(&cone_in(&frame([0.0; 3], Z, s), 5.0, 0.0, 10.0)?, &bx([0.0, -20.0, -5.0], [20.0, 40.0, 30.0])?));
        o.add(format!("cone-tip-in-plane-s{s}"), "plane through a cone's tip", format!("cone R5 x 10 cut by a block whose lower face is level with its tip, seam {s}"),
            solid(vk), "nothing is cut", move || cut(&cone_in(&frame([0.0; 3], Z, s), 5.0, 0.0, 10.0)?, &bx([-10.0, -10.0, 10.0], [20.0, 20.0, 5.0])?));
        // a cone lying with one line of its side in the cube's top
        let l = 125f64.sqrt();
        o.add(format!("cone-lying-s{s}"), "cone touches a face along a line", format!("cube 20, cone R5 x 10 lying on its top along one line of its side, seam {s}; join"),
            solid(vc + vk).pieces(2).touching(), "sum", move || {
                // the axis leans by the half angle, sin = 5 / l
                let (sa, ca) = (5.0 / l, 10.0 / l);
                union(&cube()?, &cone_in(&frame([-5.0, 0.0, 20.0], [ca, 0.0, sa], s), 0.0, 5.0, 10.0)?)
            });
    }

    // ---- torus: a plate on its top circle, a pin filling its hole, a sleeve round it
    let vt = 2.0 * PI * PI * 15.0 * 25.0;
    for s in SEAMS {
        let t = move || torus_in(&frame([0.0; 3], Z, s), 15.0, 5.0);
        o.add(format!("plate-on-ring-s{s}"), "face touches a ring along a circle", format!("ring R15/r5 and a plate 60 x 60 x 5 lying on it, seam {s}; join"),
            solid(vt + 18000.0).pieces(2).touching(), "sum", move || union(&t()?, &bx([-30.0, -30.0, 5.0], [60.0, 60.0, 5.0])?));
        o.add(format!("ring-less-plate-s{s}"), "face touches a ring along a circle", format!("ring R15/r5 less a plate that only touches it, seam {s}"),
            solid(vt), "nothing is cut", move || cut(&t()?, &bx([-30.0, -30.0, 5.0], [60.0, 60.0, 5.0])?));
        o.add(format!("block-less-ring-level-s{s}"), "face touches a ring along a circle", format!("block 60 x 60 x 20 less a ring R15/r5 inside that touches its top along a circle, seam {s}"),
            solid(72000.0 - vt).touching(), "difference", move || cut(&bx([-30.0, -30.0, -15.0], [60.0, 60.0, 20.0])?, &t()?));
        o.add(format!("pin-in-ring-s{s}"), "cylinder touches a ring along a circle", format!("ring R15/r5 and a pin R10 x 20 that fills its hole, seam {s}; join"),
            solid(vt + PI * 2000.0).pieces(2).touching(), "sum", move || union(&t()?, &cyl([0.0, 0.0, -10.0], 10.0, 20.0, 0.0)?));
        o.add(format!("drum-less-ring-s{s}"), "cylinder touches a ring along a circle", format!("drum R20 x 20 less a ring R15/r5 inside that touches its wall along a circle, seam {s}"),
            solid(PI * 8000.0 - vt).touching(), "difference", move || cut(&cyl([0.0, 0.0, -10.0], 20.0, 20.0, 0.0)?, &t()?));
        // the plane x = 10 touches the inner equator: the section is an eight
        let small = integral(&|z: f64| {
            // the part of the ring beyond x = 10, slice by slice: two circles about the axis
            let w = (25.0 - z * z).max(0.0).sqrt();
            let seg = |r: f64| if r <= 10.0 { 0.0 } else { r * r * (10.0 / r).acos() - 10.0 * (r * r - 100.0).sqrt() };
            2.0 * (seg(15.0 + w) - seg(15.0 - w))
        }, 0.0, 5.0, 1e-7);
        o.add(format!("ring-node-s{s}"), "plane touches a ring's inner side", format!("ring R15/r5 less everything beyond x = 10, the plane that touches its inner side, seam {s}"),
            solid(vt - small).within(1e-3).touching(), "quadrature", move || cut(&t()?, &bx([10.0, -30.0, -10.0], [30.0, 60.0, 20.0])?));
    }

    // ---- the same body turned about its own axis
    for s in [37.0, 90.0, 180.0] {
        for (name, vol, make) in [
            ("cylinder", PI * 2000.0, (|s| cyl([0.0; 3], 10.0, 20.0, s)) as Make),
            ("cone", PI * 1000.0 / 3.0, |s| cone_in(&frame([0.0; 3], Z, s), 10.0, 0.0, 10.0)),
            ("frustum", PI * 10.0 / 3.0 * (100.0 + 50.0 + 25.0), |s| cone_in(&frame([0.0; 3], Z, s), 10.0, 5.0, 10.0)),
            ("ball", ball(10.0), |s| sphere_in(&frame([0.0; 3], Z, s), 10.0)),
            ("ring", 2.0 * PI * PI * 15.0 * 25.0, |s| torus_in(&frame([0.0; 3], Z, s), 15.0, 5.0)),
        ] {
            for op in [Op::Join, Op::Cut, Op::Common] {
                o.add(format!("self-{name}-{}-s{s}", op.name()), "a body and itself turned", format!("{name} and the same {name} turned {s} deg about its axis; {}", op.name()),
                    if op == Op::Cut { Want::Empty } else { solid(vol) }, "the body itself", move || op.run(&make(0.0)?, &make(s)?));
            }
        }
    }
    for (name, ax) in [("x", X), ("diag", [1.0, 1.0, 1.0])] {
        for op in [Op::Join, Op::Cut, Op::Common] {
            o.add(format!("self-ball-axis-{name}-{}", op.name()), "a body and itself turned", format!("ball R10 and the same ball with its axis along {name}; {}", op.name()),
                if op == Op::Cut { Want::Empty } else { solid(ball(10.0)) }, "the ball itself", move || op.run(&sphere_in(&at([0.0; 3]), 10.0)?, &sphere_in(&frame([0.0; 3], ax, 0.0), 10.0)?));
        }
    }

    // ---- faces that lie on each other, almost, or at a tiny angle
    for g in NEAR {
        let vol = if g < -1e-5 { 2.0 * vc - 400.0 * -g } else { 2.0 * vc };
        o.add(format!("stack-near-{g:e}"), "faces almost on each other", format!("two cubes 20 stacked with a gap of {g:e}; join"),
            solid(vol).pieces(if g > 1e-5 { 2 } else { 1 }).within(5e-3), "sum", move || union(&cube()?, &bx([-10.0, -10.0, 20.0 + g], [20.0, 20.0, 20.0])?));
let wall = if g < -1e-5 { 200.0 * -g } else { 0.0 };
        o.add(format!("side-near-{g:e}"), "faces almost on each other", format!("cube 20 less a slab over its upper half whose side stands {g:e} past the cube's side"),
            solid(4000.0 + wall).within(if g.abs() < 1e-5 { 2.1e-3 } else { 0.0 }), "half the cube, plus the thin wall left where the slab stops short", move || cut(&cube()?, &bx([-10.0 - g, -15.0, 10.0], [25.0, 30.0, 15.0])?));
    }
    for a in [1e-8f64, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3] {
        // the upper cube turned by `a` about the shared bottom edge x = -10: a wedge gap opens towards +x
        o.add(format!("stack-tilt-{a:e}"), "faces at a tiny angle", format!("two cubes 20 stacked, the upper one turned {a:e} rad about one shared edge into the lower one; join"),
            solid(2.0 * vc - 0.5 * 400.0 * a.tan() * 20.0).within(if a < 2e-6 { 8e-3 } else { 1e-6 }), "sum less the wedge", move || {
                let f = scx_num::frame::Frame::new(p3([-10.0, -10.0, 20.0]), v3([a.sin(), 0.0, a.cos()]), v3([a.cos(), 0.0, -a.sin()])).expect("frame");
                union(&cube()?, &block_in(&f, [20.0, 20.0, 20.0])?)
            });
    }

    // the same pair at larger angles, all three results, both orders, and other places of the hinge
    for a in [1e-6f64, 1e-5, 1e-4, 1e-3, 1e-2, 0.1, 0.5] {
        let past = 20.0 / a.cos() - 20.0;
        let shared = (200.0 * a.tan() - 0.5 * past * past / a.tan()) * 20.0;
        for (op, vol) in wants(vc, vc, shared) {
            for swap in [false, true] {
                let name = if swap { "swapped" } else { "plain" };
                o.add(format!("hinge-{a:e}-{}-{name}", op.name()), "faces at a tiny angle", format!("cube 20 and a cube 20 on it turned {a:e} rad into it about the shared edge; {}{}", op.name(), if swap { ", the turned cube first" } else { "" }),
                    if a < 2e-6 { Want::Sound } else { solid(vol).any_pieces().touching().within(1e-6) }, "sum less the wedge", move || {
                        let f = scx_num::frame::Frame::new(p3([-10.0, -10.0, 20.0]), v3([a.sin(), 0.0, a.cos()]), v3([a.cos(), 0.0, -a.sin()])).expect("frame");
                        let (p, q) = (cube()?, block_in(&f, [20.0, 20.0, 20.0])?);
                        if swap { op.run(&q, &p) } else { op.run(&p, &q) }
                    });
            }
        }
        // the hinge moved off the edges: the turned cube narrower, shifted inward, or hinged past the side
        for (name, x0, y0, wx, wy) in [("inside", -5.0, -5.0, 10.0, 10.0), ("one-side", -10.0, -5.0, 10.0, 10.0), ("wider", -10.0, -15.0, 30.0, 30.0)] {
            let reach = 10.0f64.min(x0 + wx) - x0; // how far the wedge runs over the lower cube
            let depth = 20.0f64.min(wy);
            let end = if x0 + wx > 10.0 { reach } else { wx / a.cos() };
            let vol = 2.0 * depth * 0.0 + vc + wx * wy * 20.0 - 0.5 * end * end * a.tan() * depth + if x0 + wx > 10.0 { 0.0 } else { 0.5 * (end * end * a.tan() - wx * wx * a.tan()) * depth * 0.0 };
            o.add(format!("hinge-{name}-{a:e}"), "faces at a tiny angle", format!("cube 20 and a block {wx} x {wy} x 20 from ({x0}, {y0}) on its top, turned {a:e} rad into it about its near bottom edge; join"),
                if a < 2e-6 { Want::Sound } else { solid(vol - if name == "wider" || a.cos() == 1.0 { 0.0 } else {
                    // the wedge's far side leans: triangle hinge, far corner, side at the top level
                    0.5 * wx * wx * a.sin() / a.cos() * depth - 0.5 * end * end * a.tan() * depth
                }).any_pieces().touching().within(if name == "wider" { 1e-6 } else { 0.0 } + 0.51 * wx * wx * depth * a.powi(3) + 1e-6) }, "sum less the wedge", move || {
                    let f = scx_num::frame::Frame::new(p3([x0, y0, 20.0]), v3([a.sin(), 0.0, a.cos()]), v3([a.cos(), 0.0, -a.sin()])).expect("frame");
                    union(&cube()?, &block_in(&f, [wx, wy, 20.0])?)
                });
        }
    }

    // ---- contacts in an edge or a corner only, and nothing in common
    for (name, by, pieces) in [("edge", [20.0, 20.0, 0.0], 2), ("corner", [20.0, 20.0, 20.0], 2), ("edge-shifted", [20.0, 20.0, 7.0], 2), ("face-part", [20.0, 5.0, 5.0], 1)] {
        o.add(format!("cubes-{name}-join"), "bodies share only an edge or a corner", format!("cube 20 and a cube 20 moved by {by:?}; join"),
            solid(2.0 * vc).pieces(pieces).touching(), "sum", move || union(&cube()?, &bx([by[0] - 10.0, by[1] - 10.0, by[2]], [20.0; 3])?));
        o.add(format!("cubes-{name}-common"), "nothing in common", format!("cube 20 and a cube 20 moved by {by:?}; intersect"),
            Want::Empty, "they only touch", move || common(&cube()?, &bx([by[0] - 10.0, by[1] - 10.0, by[2]], [20.0; 3])?));
        o.add(format!("cubes-{name}-cut"), "bodies share only an edge or a corner", format!("cube 20 less a cube 20 moved by {by:?}"),
            solid(vc).faces(6), "nothing is cut", move || cut(&cube()?, &bx([by[0] - 10.0, by[1] - 10.0, by[2]], [20.0; 3])?));
    }
    o.add("apart-common".into(), "nothing in common", "two cubes 5 apart; intersect".into(), Want::Empty, "apart", move || common(&cube()?, &bx([15.0, 0.0, 0.0], [5.0; 3])?));
    o.add("swallowed-cut".into(), "nothing in common", "ball R3 less the cube 20 around it".into(), Want::Empty, "inside", move || cut(&sphere_in(&at([0.0, 0.0, 10.0]), 3.0)?, &cube()?));
    o.add("void".into(), "nothing in common", "cube 20 less a ball R3 inside it".into(), solid(vc - ball(3.0)).faces(7), "a closed void", move || cut(&cube()?, &sphere_in(&at([0.0, 0.0, 10.0]), 3.0)?));

    // ---- a cut through corners and edges
    o.add("cut-diagonal".into(), "cut through corners", "cube 20 less the half beyond the plane through two opposite edges".into(), solid(4000.0).faces(5), "half", move || {
        let q = 0.5f64.sqrt();
        cut(&cube()?, &block_in(&scx_num::frame::Frame::new(p3([-30.0, -30.0, -20.0]), v3([0.0, 0.0, 1.0]), v3([q, q, 0.0])).expect("frame"), [90.0, 60.0, 60.0])?)
    });
    o.add("cut-three-corners".into(), "cut through corners", "cube 20 less the corner beyond the plane through three corners".into(), solid(vc - 8000.0 / 6.0).faces(7), "a sixth of the cube gone", move || {
        let f = frame([10.0, 10.0, 0.0], [1.0, 1.0, 1.0], 0.0);
        // the plane through (10,-10,20), (-10,10,20), (10,10,0)
        let b = scx_num::frame::Frame::new(f.to_world(p3([-60.0, -60.0, 0.0])), f.z().as_vec(), f.x().as_vec()).expect("frame");
        cut(&cube()?, &block_in(&b, [120.0, 120.0, 60.0])?)
    });
    for w in [1e-2, 1e-3, 1e-4, 4e-5, 1.5e-5] {
        o.add(format!("thin-wall-{w:e}"), "very thin wall left", format!("cube 20 less a slot that leaves a wall {w:e} thick"), solid(vc - (15.0 - w) * 20.0 * 15.0).within(1e-6), "cube less slot", move || {
            cut(&cube()?, &bx([-10.0 + w, -15.0, 5.0], [15.0 - w, 30.0, 20.0])?)
        });
        o.add(format!("tiny-step-{w:e}"), "very short edge", format!("cube 20 less a corner bar {w:e} x {w:e}"), solid(vc - w * w * 20.0).within(1e-6), "cube less bar", move || {
            cut(&cube()?, &bx([10.0 - w, -15.0, 20.0 - w], [5.0, 30.0, 5.0])?)
        });
    }
    webs(&mut o);
    o.0
}

/// The web between two posts R15 at (0, 0) and (40, 0): its four sides are arcs, two on the posts'
/// walls and two of a ball R10 that touches both walls. It stands over z `z0` to `z1`.
fn web(z0: f64, z1: f64) -> R<Brep> {
    let side = |c, a, b| arc(c, a, b, false);
    extrude(vec![
        side([20.0, -15.0], [12.0, -9.0], [28.0, -9.0]),
        side([40.0, 0.0], [28.0, -9.0], [28.0, 9.0]),
        side([20.0, 15.0], [28.0, 9.0], [12.0, 9.0]),
        side([0.0; 2], [12.0, 9.0], [12.0, -9.0]),
    ], vec![], &at([0.0; 3]), [z0, z1])
}

/// A web as thin as `h` joined to the upper end of one post, to the lower end of the other, to
/// both, and to both when they hang together elsewhere already.
fn webs(o: &mut Out) {
    // the triangle of the three centres less the sectors of both posts and of the ball, twice
    let f = 0.75f64.atan();
    let area = 40.0 * 15.0 - 2.0 * 225.0 * f - 100.0 * (PI - 2.0 * f);
    let post = PI * 2250.0;
    for h in [1.0, 0.1, 0.01, 3e-3, 1e-3, 3e-4, 1e-4, 5e-5] {
        let (a, b) = (move || cyl([0.0; 3], 15.0, 10.0, 0.0), move || cyl([40.0, 0.0, 10.0 - h], 15.0, 10.0, 0.0));
        let w = move || web(10.0 - h, 10.0);
        let from = "posts and the web's area (triangle of centres less three sectors) times its height";
        o.add(format!("web-{h:e}-alone"), "thin web", format!("web of four arcs, {h:e} thick"), solid(area * h).within(1e-9), from, w);
        o.add(format!("web-{h:e}-lower"), "thin web", format!("post R15 x 10 and a web {h:e} thick level with its top; join"), solid(post + area * h).within(1e-7), from, move || union(&a()?, &w()?));
        o.add(format!("web-{h:e}-upper"), "thin web", format!("post R15 x 10 and a web {h:e} thick level with its bottom; join"), solid(post + area * h).within(1e-7), from, move || union(&b()?, &w()?));
        o.add(format!("web-{h:e}-both"), "thin web", format!("a post from below and one from above, {h:e} of height in common, and the web there; join"), solid(2.0 * post + area * h).within(1e-7), from, move || union(&union(&a()?, &w()?)?, &b()?));
        o.add(format!("web-{h:e}-both-swapped"), "thin web", format!("the web {h:e} thick first, then the posts; join"), solid(2.0 * post + area * h).within(1e-7), from, move || union(&b()?, &union(&w()?, &a()?)?));
        // a bridge behind the posts: from (-5, -40) to (45, -40), legs to both axes
        let bridge = 50.0 * 10.0 * 20.0 + 2.0 * 10.0 * 20.0 * 30.0;
        // each leg 10 wide runs from the axis to y = -30: what lies in the post is its half strip
        let half = 5.0 * 200.0f64.sqrt() + 225.0 * (1.0f64 / 3.0).asin();
        o.add(format!("web-{h:e}-ring"), "thin web", format!("two posts, {h:e} of height in common, joined behind by a bridge 20 high, and the web between them; join"),
            solid(2.0 * post + bridge - 2.0 * half * 10.0 + area * h).within(1e-7), "posts, bridge, less the bridge inside the posts, and the web", move || {
            let y = union(&union(&bx([-5.0, -40.0, 0.0], [50.0, 10.0, 20.0])?, &bx([-5.0, -30.0, 0.0], [10.0, 30.0, 20.0])?)?, &bx([35.0, -30.0, 0.0], [10.0, 30.0, 20.0])?)?;
            union(&union(&union(&y, &a()?)?, &b()?)?, &w()?)
        });
    }
}

fn main() {
    scx_edge_cases::drive::main("a3-boolean", cases());
}
