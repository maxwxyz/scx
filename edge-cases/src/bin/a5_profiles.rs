//! Area 5: extrusions, revolutions, sweeps and lofts whose profile, axis or path meets itself.

use scx_brep::Brep;
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, integral, solid};
use scx_num::frame::Frame;
use scx_planar::Segment;

const SEAMS: [f64; 4] = [0.0, 37.0, 90.0, 180.0];

struct Out(Vec<Case>);
impl Out {
    fn add(&mut self, id: impl AsRef<str>, family: &'static str, input: impl Into<String>, want: Want, how: &str, run: impl Fn() -> R<Brep> + Send + Sync + 'static) {
        self.0.push(Case::new(format!("a5-{}", id.as_ref()), family, input, want, how, run));
    }
}
fn ball(r: f64) -> f64 { 4.0 / 3.0 * PI * r.powi(3) }
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Segment> { polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]]) }
fn stadium(l: f64, r: f64) -> Vec<Segment> {
    let h = 0.5 * l;
    vec![line([-h, -r], [h, -r]), arc([h, 0.0], [h, -r], [h, r], true), line([h, r], [-h, r]), arc([-h, 0.0], [-h, r], [-h, -r], true)]
}
/// A frame at `o` with normal `z` and its x axis `x`.
fn plane(o: [f64; 3], z: [f64; 3], x: [f64; 3]) -> Frame { Frame::new(p3(o), v3(z), v3(x)).expect("frame") }

/// The loft of two squares of side 10, the upper one's middle `z` up and its plane tilted by 45
/// deg about the y axis: 10 times the area of the quadrilateral of the two middle lines.
fn tilted(z: f64) -> f64 {
    let h = 5.0 * 0.5f64.sqrt();
    let q = [[-5.0, 0.0], [5.0, 0.0], [h, z - h], [-h, z + h]];
    let twice: f64 = (0..4).map(|i| q[i][0] * q[(i + 1) % 4][1] - q[(i + 1) % 4][0] * q[i][1]).sum();
    5.0 * twice.abs()
}

fn cases() -> Vec<Case> {
    let mut o = Out(Vec::new());

    // ---- extrusions of profiles that touch themselves or nearly
    let holed = |c: f64, r: f64| move || extrude(vec![circle([0.0, 0.0], 5.0)], vec![vec![circle([c, 0.0], r)]], &at([0.0; 3]), [0.0, 10.0]);
    for (n, c, want) in [
        ("touch", 3.0, solid(PI * 210.0).or_refused()),
        ("almost-1e-4", 3.0 - 1e-4, solid(PI * 210.0)),
        ("almost-2e-5", 3.0 - 2e-5, solid(PI * 210.0).or_refused()),
        ("past", 3.001, Want::Refusal),
    ] {
        o.add(format!("hole-in-disc-{n}"), "loops of a profile touch", format!("disc R5 with a hole R2 whose centre is {c} off, 10 high"), want, "disc less hole", holed(c, 2.0));
    }
    for (n, d, want) in [
        ("touch", 5.0, solid((400.0 - 2.0 * PI * 6.25) * 10.0).or_refused()),
        ("almost-1e-4", 5.0 + 1e-4, solid((400.0 - 2.0 * PI * 6.25) * 10.0)),
        ("cross", 4.9, Want::Refusal),
    ] {
        o.add(format!("two-holes-{n}"), "loops of a profile touch", format!("square 20 with two holes R2.5, centres {d} apart, 10 high"), want, "square less holes", move || extrude(rect(-10.0, -10.0, 10.0, 10.0), vec![vec![circle([-0.5 * d, 0.0], 2.5)], vec![circle([0.5 * d, 0.0], 2.5)]], &at([0.0; 3]), [0.0, 10.0]));
        let e = d - 5.0;
        o.add(format!("hole-at-side-{n}"), "loops of a profile touch", format!("square 20 with a hole R2.5, {e:.4} from a side, 10 high"), if e < 0.0 { Want::Refusal } else if e == 0.0 { solid((400.0 - PI * 6.25) * 10.0).or_refused() } else { solid((400.0 - PI * 6.25) * 10.0) }, "square less hole", move || extrude(rect(-10.0, -10.0, 10.0, 10.0), vec![vec![circle([7.5 - e, 0.0], 2.5)]], &at([0.0; 3]), [0.0, 10.0]));
    }
    for (n, l) in [("1e-3", 1e-3), ("1e-4", 1e-4), ("2e-5", 2e-5), ("5e-6", 5e-6)] {
        o.add(format!("clipped-corner-{n}"), "a very short profile edge", format!("square 10 with one corner clipped {l:e} back on both sides, 10 high"), if l < 1.5e-5 { solid(1000.0).within(1e-6).or_refused() } else { solid(1000.0 - 5.0 * l * l) }, "square less corner", move || extrude(polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0 - l], [10.0 - l, 10.0], [0.0, 10.0]]), vec![], &at([0.0; 3]), [0.0, 10.0]));
        o.add(format!("thin-plate-{n}"), "a very short profile edge", format!("square 10 extruded {l:e} high"), if l < 1.5e-5 { solid(100.0 * l).or_refused() } else { solid(100.0 * l) }, "area times height", move || extrude(rect(0.0, 0.0, 10.0, 10.0), vec![], &at([0.0; 3]), [0.0, l]));
    }

    // ---- walls that lean together
    for (n, h) in [("low", 2.0f64), ("just-under", 5.0 - 1e-4), ("closing", 5.0), ("past", 5.001)] {
        let past = h > 5.0;
        let top = |v: f64| if past { Want::Sound } else { solid(v).within(1e-7) };
        o.add(format!("lean-square-{n}"), "leaning walls close the top", format!("square 10 extruded {h} high, walls 45 deg inward"), top(integral(&|z: f64| (10.0 - 2.0 * z).powi(2), 0.0, h.min(5.0), 1e-10)), "sections", move || tapered(rect(-5.0, -5.0, 5.0, 5.0), vec![], h, 45.0));
        o.add(format!("lean-oblong-{n}"), "leaning walls close the top", format!("rectangle 16 x 10 extruded {h} high, walls 45 deg inward"), top(integral(&|z: f64| (10.0 - 2.0 * z) * (16.0 - 2.0 * z), 0.0, h.min(5.0), 1e-10)), "sections", move || tapered(rect(-8.0, -5.0, 8.0, 5.0), vec![], h, 45.0));
        o.add(format!("lean-ell-{n}"), "leaning walls close the top", format!("L 20 x 20 with legs 10 extruded {h} high, walls 45 deg inward"), top(integral(&|z: f64| (20.0 - 2.0 * z).powi(2) - 100.0, 0.0, h.min(5.0), 1e-10)), "sections", move || tapered(polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 20.0], [0.0, 20.0]]), vec![], h, 45.0));
        o.add(format!("lean-stadium-{n}"), "leaning walls close the top", format!("stadium 30 x 10 extruded {h} high, walls 45 deg inward"), top(integral(&|z: f64| 40.0 * (5.0 - z) + PI * (5.0 - z).powi(2), 0.0, h.min(5.0), 1e-10)), "sections", move || tapered(stadium(20.0, 5.0), vec![], h, 45.0));
        for s in SEAMS {
            o.add(format!("lean-disc-{n}-s{s}"), "leaning walls close the top", format!("disc R5, start at {s} deg, extruded {h} high, wall 45 deg inward"), top(integral(&|z: f64| PI * (5.0 - z).powi(2), 0.0, h.min(5.0), 1e-10)), "sections", move || tapered(vec![circle_at([0.0, 0.0], 5.0, s)], vec![], h, 45.0));
        }
        // unequal legs: one arm closes before the other
        o.add(format!("lean-uneven-{n}"), "leaning walls close the top", format!("L 20 x 20 with legs 10 and 4 extruded {h} high, walls 45 deg inward; the thin leg closes at 2"),
            if h > 2.0 { Want::Sound } else { solid(integral(&|z: f64| (20.0 - 2.0 * z).powi(2) - 160.0, 0.0, h, 1e-10)).within(1e-7) }, "sections", move || tapered(polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 4.0], [10.0, 4.0], [10.0, 20.0], [0.0, 20.0]]), vec![], h, 45.0));
    }

    // ---- revolutions whose profile touches the axis
    for s in SEAMS {
        o.add(format!("rev-side-on-axis-s{s}"), "profile side on the axis", format!("rectangle 5 x 10 with one side on the axis, a whole turn from {s} deg"), solid(PI * 250.0).faces(3), "cylinder", move || revolve(rect(0.0, 0.0, 5.0, 10.0), vec![], s, 360.0));
        o.add(format!("rev-half-side-s{s}"), "profile side on the axis", format!("step profile, half its inner side on the axis, a whole turn from {s} deg"), solid(PI * (125.0 + 5.0 * 21.0)), "cylinder and ring", move || revolve(polygon(&[[0.0, 0.0], [5.0, 0.0], [5.0, 10.0], [2.0, 10.0], [2.0, 5.0], [0.0, 5.0]]), vec![], s, 360.0));
        o.add(format!("rev-half-disc-s{s}"), "profile side on the axis", format!("half disc R5 with its diameter on the axis, a whole turn from {s} deg"), solid(ball(5.0)).faces(1), "ball", move || revolve(vec![arc([0.0, 0.0], [0.0, -5.0], [0.0, 5.0], true), line([0.0, 5.0], [0.0, -5.0])], vec![], s, 360.0));
        o.add(format!("rev-cone-s{s}"), "profile corner on the axis", format!("triangle (0, 0), (5, 0), (0, 10), a whole turn from {s} deg"), solid(PI * 250.0 / 3.0).faces(2), "cone", move || revolve(polygon(&[[0.0, 0.0], [5.0, 0.0], [0.0, 10.0]]), vec![], s, 360.0));
        o.add(format!("rev-corner-s{s}"), "profile corner on the axis", format!("triangle (0, 0), (5, -2), (5, 2), a whole turn from {s} deg; it meets the axis in one corner"), solid(2.0 * PI * 10.0 / 3.0 * 10.0).or_refused(), "Pappus", move || revolve(polygon(&[[0.0, 0.0], [5.0, -2.0], [5.0, 2.0]]), vec![], s, 360.0));
        // an apple and a lemon: discs whose centre is off the axis, cut at it
        let q = |c: f64| 2.0 * PI * integral(&|x: f64| x * 2.0 * (25.0 - (x - c).powi(2)).max(0.0).sqrt(), 0.0, 5.0 + c, 1e-9);
        o.add(format!("rev-apple-s{s}"), "profile arc runs to the axis", format!("disc R5 centred 3 off the axis, cut at it, a whole turn from {s} deg"), solid(q(3.0)).within(1e-5), "quadrature", move || revolve(vec![arc([3.0, 0.0], [0.0, -4.0], [0.0, 4.0], true), line([0.0, 4.0], [0.0, -4.0])], vec![], s, 360.0));
        o.add(format!("rev-lemon-s{s}"), "profile arc runs to the axis", format!("disc R5 centred 3 past the axis, cut at it, a whole turn from {s} deg"), solid(q(-3.0)).within(1e-5), "quadrature", move || revolve(vec![arc([-3.0, 0.0], [0.0, -4.0], [0.0, 4.0], true), line([0.0, 4.0], [0.0, -4.0])], vec![], s, 360.0));
        o.add(format!("rev-horn-s{s}"), "profile touches the axis", format!("disc R5 touching the axis, a whole turn from {s} deg"), solid(2.0 * PI * PI * 125.0).or_refused(), "Pappus", move || revolve(vec![circle([5.0, 0.0], 5.0)], vec![], s, 360.0));
    }
    for (n, c) in [("past-1e-3", 5.0 - 1e-3), ("past-2e-5", 5.0 - 2e-5), ("off-5e-6", 5.0 + 5e-6), ("off-2e-5", 5.0 + 2e-5), ("off-1e-4", 5.0 + 1e-4), ("off-1e-2", 5.01)] {
        o.add(format!("rev-disc-{n}"), "profile almost on the axis", format!("disc R5 whose nearest point is {:.0e} off the axis, a whole turn", c - 5.0), if c < 5.0 { Want::Refusal } else if c - 5.0 < 3e-5 { solid(2.0 * PI * PI * 25.0 * c).within(3e-3).or_refused() } else { solid(2.0 * PI * PI * 25.0 * c) }, "Pappus", move || revolve(vec![circle([c, 0.0], 5.0)], vec![], 0.0, 360.0));
    }
    for (n, e) in [("1e-6", 1e-6), ("5e-6", 5e-6), ("2e-5", 2e-5), ("1e-4", 1e-4), ("1e-3", 1e-3)] {
        o.add(format!("rev-side-off-{n}"), "profile almost on the axis", format!("rectangle whose inner side is {n} off the axis, outer 5, 10 high, a whole turn"), if e < 3e-5 { solid(PI * 250.0).or_refused() } else { solid(PI * (25.0 - e * e) * 10.0) }, "tube", move || revolve(rect(e, 0.0, 5.0, 10.0), vec![], 0.0, 360.0));
        o.add(format!("rev-leaning-{n}"), "profile almost on the axis", format!("quadrilateral whose inner side runs from the axis to {n} off it, outer 5, 10 high, a whole turn"), if e < 3e-5 { solid(PI * 250.0).or_refused() } else { solid(PI * (250.0 - e * e * 10.0 / 3.0)) }, "cylinder less a needle", move || revolve(polygon(&[[0.0, 0.0], [5.0, 0.0], [5.0, 10.0], [e, 10.0]]), vec![], 0.0, 360.0));
        o.add(format!("rev-needle-{n}"), "profile almost on the axis", format!("triangle (0, 0), ({n}, 0), (0, 10), a whole turn"), if e < 3e-5 { solid(PI * e * e * 10.0 / 3.0).or_refused() } else { solid(PI * e * e * 10.0 / 3.0) }, "needle cone", move || revolve(polygon(&[[0.0, 0.0], [e, 0.0], [0.0, 10.0]]), vec![], 0.0, 360.0));
    }
    for (n, a) in [("180", 180.0), ("359", 359.0), ("359.99", 359.99), ("359.9999", 359.9999), ("359.99999999", 359.99999999), ("0.01", 0.01), ("0.0001", 0.0001)] {
        o.add(format!("rev-by-{n}"), "almost a whole turn, or none", format!("rectangle 5 x 10 with one side on the axis, turned {n} deg"), { let w = solid(PI * 250.0 * a / 360.0); if (360.0f64 - a).min(a) < 3e-4 { w.or_refused() } else { w } }, "share of the cylinder", move || revolve(rect(0.0, 0.0, 5.0, 10.0), vec![], 37.0, a));
        o.add(format!("rev-ring-by-{n}"), "almost a whole turn, or none", format!("disc R2 centred 10 off the axis, turned {n} deg"), { let w = solid(2.0 * PI * PI * 40.0 * a / 360.0); if (360.0f64 - a).min(a) < 3e-4 { w.or_refused() } else { w } }, "share of the ring", move || revolve(vec![circle([10.0, 0.0], 2.0)], vec![], 37.0, a));
    }
    o.add("rev-cross", "profile across the axis", "rectangle from -1 to 5, a whole turn", Want::Refusal, "it crosses the axis", || revolve(rect(-1.0, 0.0, 5.0, 10.0), vec![], 0.0, 360.0));

    // ---- sweeps
    let up = |o: [f64; 3]| plane(o, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let disc = |r: f64, s: f64| vec![circle_at([0.0, 0.0], r, s)];
    for (n, big) in [("wide", 5.0), ("just-over", 2.001), ("equal", 2.0), ("just-under", 1.999), ("tight", 1.0)] {
        for s in SEAMS {
            // along x, a quarter turn towards +y, on along y
            let v = PI * 4.0 * (20.0 + 0.5 * PI * big);
            o.add(format!("bend-{n}-s{s}"), "bend as tight as the profile", format!("disc R2 (start {s} deg) along 10, a quarter bend of radius {big}, and 10"), if big > 2.0 { solid(v) } else if big == 2.0 { solid(v).or_refused() } else { Want::Sound }, "area times length", move || sweep(disc(2.0, s), &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pa([10.0, big, 0.0], [0.0, 0.0, 1.0], [10.0, 0.0, 0.0], 90.0), pl([10.0 + big, big, 0.0], [10.0 + big, big + 10.0, 0.0])]));
        }
        let v = 16.0 * (20.0 + 0.5 * PI * big);
        o.add(format!("bend-square-{n}"), "bend as tight as the profile", format!("square 4 along 10, a quarter bend of radius {big}, and 10"), if big > 2.0 { solid(v) } else if big == 2.0 { solid(v).or_refused() } else { Want::Sound }, "area times length", move || sweep(rect(-2.0, -2.0, 2.0, 2.0), &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pa([10.0, big, 0.0], [0.0, 0.0, 1.0], [10.0, 0.0, 0.0], 90.0), pl([10.0 + big, big, 0.0], [10.0 + big, big + 10.0, 0.0])]));
    }
    for deg in [0.001f64, 0.1, 1.0, 45.0, 90.0, 120.0, 150.0, 157.0, 158.0, 170.0, 180.0] {
        // the mitre reaches r tan(half the turn) along the inner side: 10 at 157.38 deg for r 2
        let reach = 2.0 * (0.5 * deg.to_radians()).tan();
        let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
        for (k, area) in [("disc", PI * 4.0), ("square", 16.0)] {
            o.add(format!("kink-{deg}-{k}"), "sharp corner in the path", format!("{k} {} along 10, a sharp turn of {deg} deg, and 10; the mitre reaches {reach:.3}", if k == "disc" { "R2" } else { "4" }), if reach < 10.0 { solid(area * 20.0) } else { Want::Sound }, "area times length", move || sweep(if k == "disc" { disc(2.0, 0.0) } else { rect(-2.0, -2.0, 2.0, 2.0) }, &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pl([10.0, 0.0, 0.0], [10.0 + 10.0 * c, 10.0 * s, 0.0])]));
        }
    }
    for (n, l) in [("longer", 2.001), ("equal", 2.0), ("shorter", 1.9)] {
        o.add(format!("short-leg-{n}"), "sharp corner in the path", format!("disc R2 along 10, a right angle, and {l}"), if l > 2.0 { solid(PI * 4.0 * (10.0 + l)) } else if l == 2.0 { solid(PI * 48.0).or_refused() } else { Want::Sound }, "area times length", move || sweep(disc(2.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pl([10.0, 0.0, 0.0], [10.0, l, 0.0])]));
        // three legs, the middle one as long as both mitres on it
        o.add(format!("step-{n}"), "sharp corner in the path", format!("disc R2 along 10, up {}, and on 10: a step whose riser is the length of its two mitres", 2.0 * l), if l < 2.0 { Want::Sound } else { solid(PI * 4.0 * (20.0 + 2.0 * l)) }, "area times length", move || sweep(disc(2.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pl([10.0, 0.0, 0.0], [10.0, 2.0 * l, 0.0]), pl([10.0, 2.0 * l, 0.0], [20.0, 2.0 * l, 0.0])]));
    }
    for s in SEAMS {
        let ring = |r: f64, big: f64| 2.0 * PI * PI * big * r * r;
        for (n, big) in [("wide", 10.0), ("just-over", 2.001), ("equal", 2.0), ("under", 1.9)] {
            o.add(format!("ring-{n}-s{s}"), "closed path", format!("disc R2 (start {s} deg) round a whole circle of radius {big}"), if big > 2.0 { solid(ring(2.0, big)) } else if big == 2.0 { solid(ring(2.0, big)).or_refused() } else { Want::Sound }, "Pappus", move || sweep(disc(2.0, s), &plane([big, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]), &[pa([0.0; 3], [0.0, 0.0, 1.0], [big, 0.0, 0.0], 360.0)]));
        }
        o.add(format!("track-s{s}"), "closed path", format!("disc R2 (start {s} deg) round a stadium path 40 x 20"), solid(PI * 4.0 * (40.0 + 20.0 * PI)), "area times length", move || sweep(disc(2.0, s), &plane([0.0, -10.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), &[
            pl([0.0, -10.0, 0.0], [10.0, -10.0, 0.0]), pa([10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [10.0, -10.0, 0.0], 180.0), pl([10.0, 10.0, 0.0], [-10.0, 10.0, 0.0]), pa([-10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-10.0, 10.0, 0.0], 180.0), pl([-10.0, -10.0, 0.0], [0.0, -10.0, 0.0])]));
        o.add(format!("frame-disc-s{s}"), "closed path", format!("disc R2 (start {s} deg) round a square path 20 x 20 from the middle of a side"), solid(PI * 4.0 * 80.0), "area times length", move || sweep(disc(2.0, s), &plane([0.0, -10.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), &square_path()));
    }
    o.add("frame-oblong", "closed path", "rectangle 2 x 3 round a square path 20 x 20 from the middle of a side", solid(480.0), "area times length", || sweep(rect(-1.0, -1.5, 1.0, 1.5), &plane([0.0, -10.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), &square_path()));
    o.add("frame-from-corner", "closed path", "rectangle 2 x 3 round a square path 20 x 20 from a corner, the profile square to the first side", solid(480.0).or_refused(), "area times length", || sweep(rect(-1.0, -1.5, 1.0, 1.5), &plane([-10.0, -10.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), &[
        pl([-10.0, -10.0, 0.0], [10.0, -10.0, 0.0]), pl([10.0, -10.0, 0.0], [10.0, 10.0, 0.0]), pl([10.0, 10.0, 0.0], [-10.0, 10.0, 0.0]), pl([-10.0, 10.0, 0.0], [-10.0, -10.0, 0.0])]));
    for (k, area) in [("disc", PI), ("oblong", 6.0)] {
        o.add(format!("space-polygon-{k}"), "closed path", format!("{k} along the closed path (10, 0, 0), (20, 0, 0), (20, 20, 0), (5, 10, 15), (0, 0, 0): it comes back turned by 15.27 deg"),
            if k == "disc" { solid(area * 82.160366).within(1e-4).or_refused() } else { solid(area * 82.160366).within(1e-3).or_refused() }, "area times length", move || sweep(if k == "disc" { disc(1.0, 0.0) } else { rect(-1.0, -1.5, 1.0, 1.5) }, &up([10.0, 0.0, 0.0]), &[
                pl([10.0, 0.0, 0.0], [20.0, 0.0, 0.0]), pl([20.0, 0.0, 0.0], [20.0, 20.0, 0.0]), pl([20.0, 20.0, 0.0], [5.0, 10.0, 15.0]), pl([5.0, 10.0, 15.0], [0.0; 3]), pl([0.0; 3], [10.0, 0.0, 0.0])]));
    }
    o.add("space-polygon-disc-points", "closed path", "the same disc and closed path through the points of `scx_paths::sweep_point_path`", solid(PI * 82.160366).within(1e-3), "area times length", move || {
        sweep_points(disc(1.0, 0.0), &up([10.0, 0.0, 0.0]), &[[10.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 20.0, 0.0], [5.0, 10.0, 15.0], [0.0; 3], [10.0, 0.0, 0.0]])
    });
    o.add("path-crosses-points", "path meets itself", "disc R1 along a path that crosses itself square, through `scx_paths::sweep_point_path`", Want::Sound, "two legs run through each other", move || {
        sweep_points(disc(1.0, 0.0), &up([0.0; 3]), &[[0.0; 3], [20.0, 0.0, 0.0], [20.0, 10.0, 0.0], [10.0, 10.0, 0.0], [10.0, -10.0, 0.0]])
    });
    o.add("path-crosses", "path meets itself", "disc R1 along a path that crosses itself square", Want::Sound, "two legs run through each other", move || sweep(disc(1.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [20.0, 0.0, 0.0]), pl([20.0, 0.0, 0.0], [20.0, 10.0, 0.0]), pl([20.0, 10.0, 0.0], [10.0, 10.0, 0.0]), pl([10.0, 10.0, 0.0], [10.0, -10.0, 0.0])]));
    for (n, d) in [("touch", 2.0), ("apart", 2.001), ("into", 1.9)] {
        o.add(format!("path-returns-{n}"), "path meets itself", format!("disc R1 along 20, across {d}, and back 20: the legs' walls are {:.3} apart", d - 2.0), if d > 2.0 { solid(PI * (40.0 + d)) } else if d == 2.0 { solid(PI * 42.0).or_refused() } else { Want::Sound }, "area times length", move || sweep(disc(1.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [20.0, 0.0, 0.0]), pl([20.0, 0.0, 0.0], [20.0, d, 0.0]), pl([20.0, d, 0.0], [0.0, d, 0.0])]));
    }
    o.add("path-in-plane", "path along the profile's plane", "disc R1 along a line in its own plane", Want::Refusal, "it sweeps no room", move || sweep(disc(1.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [0.0, 10.0, 0.0])]));
    for l in [1e-3, 1e-4, 2e-5] {
        o.add(format!("short-piece-{l:e}"), "a very short piece of path", format!("disc R2 along 10, {l:e} and 10 on one line"), solid(PI * 4.0 * (20.0 + l)), "area times length", move || sweep(disc(2.0, 0.0), &up([0.0; 3]), &[pl([0.0; 3], [10.0, 0.0, 0.0]), pl([10.0, 0.0, 0.0], [10.0 + l, 0.0, 0.0]), pl([10.0 + l, 0.0, 0.0], [20.0 + l, 0.0, 0.0])]));
    }

    // ---- lofts
    for s in [0.0, 1.0, 37.0, 90.0, 179.0, 180.0] {
        o.add(format!("loft-discs-s{s}"), "profiles start at other places", format!("loft of two circles R5, 10 apart, the upper one starting at {s} deg"), solid(PI * 250.0), "cylinder", move || lofted(vec![(at([0.0; 3]), disc(5.0, 0.0)), (at([0.0, 0.0, 10.0]), disc(5.0, s))]));
        o.add(format!("loft-frustum-s{s}"), "profiles start at other places", format!("loft of circles R5 and R3, 10 apart, the upper one starting at {s} deg"), solid(PI * 490.0 / 3.0), "frustum", move || lofted(vec![(at([0.0; 3]), disc(5.0, 0.0)), (at([0.0, 0.0, 10.0]), disc(3.0, s))]));
        o.add(format!("loft-three-discs-s{s}"), "profiles start at other places", format!("loft of three circles R5 at 0, 10 and 20, the middle one starting at {s} deg"), solid(PI * 500.0), "cylinder", move || lofted(vec![(at([0.0; 3]), disc(5.0, 0.0)), (at([0.0, 0.0, 10.0]), disc(5.0, s)), (at([0.0, 0.0, 20.0]), disc(5.0, 0.0))]));
        o.add(format!("cone-loft-s{s}"), "profile shrinks to a point", format!("circle R5, start {s} deg, to a point 10 above its centre"), solid(PI * 250.0 / 3.0), "cone", move || loft_to_point(disc(5.0, s), &at([0.0; 3]), [0.0, 0.0, 10.0]));
    }
    for k in 0..4 {
        // the square's corners named from another one
        let c = [[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
        let turned: Vec<[f64; 2]> = (0..4).map(|i| c[(i + k) % 4]).collect();
        let t2 = turned.clone();
        o.add(format!("loft-squares-from-{k}"), "profiles start at other places", format!("loft of two squares 10, 10 apart, the upper one's corners named from corner {k}"), solid(1000.0), "cube", move || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (at([0.0, 0.0, 10.0]), polygon(&t2))]));
        o.add(format!("loft-square-reversed-{k}"), "profiles start at other places", format!("loft of two squares 10, 10 apart, the upper one drawn the other way from corner {k}"), solid(1000.0), "cube", move || { let mut r = turned.clone(); r.reverse(); lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (at([0.0, 0.0, 10.0]), polygon(&r))]) });
    }
    for (n, tip) in [("centre", [5.0, 5.0, 10.0]), ("over-corner", [0.0, 0.0, 10.0]), ("over-side", [5.0, 0.0, 10.0]), ("outside", [20.0, 5.0, 10.0]), ("low", [5.0, 5.0, 1e-4])] {
        o.add(format!("pyramid-{n}"), "profile shrinks to a point", format!("square 10 to the point {tip:?}"), solid(100.0 * tip[2] / 3.0), "a third of the box", move || loft_to_point(rect(0.0, 0.0, 10.0, 10.0), &at([0.0; 3]), tip));
        let t = [tip[0] - 5.0, tip[1] - 5.0, tip[2]];
        o.add(format!("oblique-cone-{n}"), "profile shrinks to a point", format!("circle R5 to the point {t:?}"), solid(PI * 25.0 * tip[2] / 3.0).within(1e-4), "a third of the cylinder", move || loft_to_point(disc(5.0, 0.0), &at([0.0; 3]), t));
    }
    o.add("point-in-plane", "profile shrinks to a point", "square 10 to a point in its own plane", Want::Refusal, "no height", || loft_to_point(rect(0.0, 0.0, 10.0, 10.0), &at([0.0; 3]), [5.0, 5.0, 0.0]));
    o.add("loft-same-plane", "profiles in one plane", "two squares 10 and 5 in one plane", Want::Refusal, "no height", || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (at([0.0; 3]), rect(-2.5, -2.5, 2.5, 2.5))]));
    o.add("loft-twice", "profiles in one plane", "one square twice", Want::Refusal, "no height", || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0))]));
    o.add("loft-there-and-back", "profiles in one plane", "squares at 0, 10 and 5: the last one between the others", Want::Refusal, "the body folds back into itself", || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (at([0.0, 0.0, 10.0]), rect(-4.0, -4.0, 4.0, 4.0)), (at([0.0, 0.0, 5.0]), rect(-5.0, -5.0, 5.0, 5.0))]));
    o.add("loft-crossing-planes", "profiles in one plane", "two squares whose planes cross inside both", Want::Refusal, "the walls run through each other", || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (plane([0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]), rect(-5.0, -5.0, 5.0, 5.0))]));
    for (n, half) in [("narrower", 4.0), ("hair-narrower", 5.0 - 1e-4), ("hair-wider", 5.0 + 1e-4), ("wider", 6.0)] {
        o.add(format!("loft-crossing-planes-{n}"), "profiles in one plane", format!("square 10 and a rectangle 10 x {} in a plane that cuts through it", 2.0 * half), Want::Refusal, "the walls run through each other", move || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (plane([0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]), rect(-half, -5.0, half, 5.0))]));
    }
    for (n, z) in [("0", 0.0), ("0.5", 0.5), ("2", 2.0), ("3", 3.0), ("3.4", 3.4), ("5", 5.0), ("just-under", 5.0 * 0.5f64.sqrt() - 1e-3), ("equal", 5.0 * 0.5f64.sqrt()), ("just-over", 5.0 * 0.5f64.sqrt() + 1e-3)] {
        let sound = z >= 5.0 * 0.5f64.sqrt();
        o.add(format!("loft-tilted-{n}"), "profiles in one plane", format!("two squares 10, the upper one's plane tilted 45 deg and its middle {z:.4} up"), if sound { solid(tilted(z)).or_refused() } else { Want::Refusal }, "the slab between the two planes", move || lofted(vec![(at([0.0; 3]), rect(-5.0, -5.0, 5.0, 5.0)), (plane([0.0, 0.0, z], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]), rect(-5.0, -5.0, 5.0, 5.0))]));
    }
    o.add("loft-crossing-discs", "profiles in one plane", "two circles R5 whose planes cross inside both", Want::Refusal, "the walls run through each other", || lofted(vec![(at([0.0; 3]), vec![circle([0.0, 0.0], 5.0)]), (plane([0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]), vec![circle([0.0, 0.0], 5.0)])]));
    o.0
}

/// Round a square 20 x 20 from the middle of its side at y = -10.
fn square_path() -> Vec<scx_surface::frames::Piece> {
    vec![pl([0.0, -10.0, 0.0], [10.0, -10.0, 0.0]), pl([10.0, -10.0, 0.0], [10.0, 10.0, 0.0]), pl([10.0, 10.0, 0.0], [-10.0, 10.0, 0.0]), pl([-10.0, 10.0, 0.0], [-10.0, -10.0, 0.0]), pl([-10.0, -10.0, 0.0], [0.0, -10.0, 0.0])]
}

fn main() {
    scx_edge_cases::drive::main("a5-profiles", cases());
}
