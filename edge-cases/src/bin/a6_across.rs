//! Area 6: the same operation on the same shape somewhere else: mirrored, turned, far away, tiny,
//! huge, its operands swapped, its seam elsewhere. The inputs are moved first, then the operation
//! runs, its picks moved alike; the volume must be the plain one's times the scale cubed.

use scx_brep::{Brep, EdgeId, FaceId};
use scx_num::frame::Frame;
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, integral, solid};

#[derive(Clone, Copy)]
struct Place {
    name: &'static str,
    /// The images of the axes, scaled, and of the origin.
    axes: [[f64; 3]; 3],
    at: [f64; 3],
    scale: f64,
    /// The operands of a union or an intersection the other way round.
    swap: bool,
}

impl Place {
    fn p(&self, p: [f64; 3]) -> [f64; 3] {
        let mut q = self.at;
        for (i, a) in self.axes.iter().enumerate() {
            for (j, v) in a.iter().enumerate() { q[j] += p[i] * v; }
        }
        q
    }
    // The bodies are built at their own size, so that a huge or tiny one has the resolution every
    // body has: moving a finished one by a scale would scale its accuracies too.
    fn frame(&self, o: [f64; 3], z: [f64; 3], deg: f64) -> Frame { frame(o.map(|v| v * self.scale), z, deg) }
    fn bx(&self, o: [f64; 3], size: [f64; 3]) -> R<Brep> { bx(o.map(|v| v * self.scale), size.map(|v| v * self.scale)) }
    fn cyl(&self, o: [f64; 3], r: f64, h: f64, seam: f64) -> R<Brep> { cyl(o.map(|v| v * self.scale), self.r(r), self.r(h), seam) }
    fn cyl_in(&self, f: &Frame, r: f64, h: f64) -> R<Brep> { cyl_in(f, self.r(r), self.r(h)) }
    fn cone_in(&self, f: &Frame, r0: f64, r1: f64, h: f64) -> R<Brep> { cone_in(f, self.r(r0), self.r(r1), self.r(h)) }
    fn sphere_in(&self, f: &Frame, r: f64) -> R<Brep> { sphere_in(f, self.r(r)) }
    fn torus_in(&self, f: &Frame, big: f64, small: f64) -> R<Brep> { torus_in(f, self.r(big), self.r(small)) }
    fn prism(&self, pts: &[[f64; 2]], h: f64) -> R<Brep> {
        let pts: Vec<[f64; 2]> = pts.iter().map(|p| p.map(|v| v * self.scale)).collect();
        extrude(polygon(&pts), vec![], &at([0.0; 3]), [0.0, self.r(h)])
    }
    fn put(&self, b: R<Brep>) -> R<Brep> {
        if self.axes.concat() == [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0].map(|v: f64| v * self.scale) && self.at == [0.0; 3] { return b; }
        moved(&b?, &affine(self.at, self.axes[0], self.axes[1], self.axes[2]))
    }
    fn join(&self, a: &Brep, b: &Brep) -> R<Brep> { if self.swap { union(b, a) } else { union(a, b) } }
    fn both(&self, a: &Brep, b: &Brep) -> R<Brep> { if self.swap { common(b, a) } else { common(a, b) } }
    /// The edge through a point given in the plain place.
    fn edge(&self, b: &Brep, p: [f64; 3]) -> R<EdgeId> { edge_near(b, self.p(p), 1e-3 * self.scale.max(1e-2)) }
    fn face(&self, b: &Brep, p: [f64; 3]) -> R<FaceId> { face_near(b, self.p(p), 1e-3 * self.scale.max(1e-2)) }
    fn r(&self, x: f64) -> f64 { x * self.scale }
}

fn places() -> Vec<Place> {
    let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let times = |k: f64| id.map(|a| a.map(|v| v * k));
    // a turn by 0.6 / 0.8 about z, then by 5 / 13 about x
    let turned = [[0.8, 0.6 * 12.0 / 13.0, 0.6 * 5.0 / 13.0], [-0.6, 0.8 * 12.0 / 13.0, 0.8 * 5.0 / 13.0], [0.0, -5.0 / 13.0, 12.0 / 13.0]];
    let far = |d: f64| [d, -0.7 * d, 0.3 * d];
    let one = |name, axes, at, scale, swap| Place { name, axes, at, scale, swap };
    vec![
        one("plain", id, [0.0; 3], 1.0, false),
        one("swapped", id, [0.0; 3], 1.0, true),
        one("mirrored", [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [0.0; 3], 1.0, false),
        one("mirrored-up", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]], [0.0; 3], 1.0, true),
        one("turned", turned, [0.0; 3], 1.0, false),
        one("far-1e3", id, far(1e3), 1.0, false),
        one("far-1e4", id, far(1e4), 1.0, false),
        one("far-1e5", id, far(1e5), 1.0, false),
        one("far-1e6", id, far(1e6), 1.0, false),
        one("turned-far-1e3", turned, far(1e3), 1.0, true),
        one("turned-far-1e4", turned, far(1e4), 1.0, true),
        one("turned-far-1e5", turned, far(1e5), 1.0, true),
        one("turned-far-1e6", turned, far(1e6), 1.0, true),
        one("times-1e-2", times(1e-2), [0.0; 3], 1e-2, false),
        one("times-1e-3", times(1e-3), [0.0; 3], 1e-3, false),
        one("times-1e2", times(1e2), [0.0; 3], 1e2, false),
        one("times-1e3", times(1e3), [0.0; 3], 1e3, false),
        one("times-1e4", times(1e4), [0.0; 3], 1e4, false),
    ]
}

fn ball(r: f64) -> f64 { 4.0 / 3.0 * PI * r.powi(3) }
fn corner(r: f64) -> (f64, f64) { ((1.0 - PI / 4.0) * r * r, r.powi(3) * (5.0 / 6.0 - PI / 4.0)) }
fn ring(big: f64, r: f64, out: f64) -> f64 { let (a, m) = corner(r); 2.0 * PI * (big * a + out * m) }

type Run = fn(&Place, f64) -> R<Brep>;

/// Each shape: its name, its input in words, its volume, whether a seam angle changes it, and how
/// it is made.
fn shapes() -> Vec<(&'static str, &'static str, f64, bool, Run)> {
    const X: [f64; 3] = [1.0, 0.0, 0.0];
    const Z: [f64; 3] = [0.0, 0.0, 1.0];
    let viv = 2.0 * 1000.0 / 3.0 * (PI - 4.0 / 3.0);
    let bar_drum = integral(&|y: f64| 2.0 * (225.0 - y * y).max(0.0).sqrt() * 2.0 * (25.0 - (y - 10.0).powi(2)).max(0.0).sqrt(), 5.0, 15.0, 1e-9);
    vec![
        ("soft-cube", "cube 10, all edges round R1", { let a = 8.0f64; a.powi(3) + 6.0 * a * a + 3.0 * PI * a + ball(1.0) }, false, |t, _| {
            let b = t.put(t.bx([0.0; 3], [10.0; 3]))?; round(&b, edges_where(&b, |_| true)?, t.r(1.0)) }),
        ("boss-foot", "post R5 x 8 on a plate 20 x 20 x 10, foot round R1", 4000.0 + PI * 200.0 + ring(5.0, 1.0, 1.0), true, |t, s| {
            let b = t.join(&t.put(t.bx([-10.0, -10.0, -10.0], [20.0, 20.0, 10.0]))?, &t.put(t.cyl([0.0; 3], 5.0, 8.0, s))?)?; round(&b, vec![t.edge(&b, [0.0, 5.0, 0.0])?], t.r(1.0)) }),
        ("post-dome", "post R5 x 10, top rim round R5", PI * 250.0 - ring(5.0, 5.0, -1.0), true, |t, s| {
            let b = t.put(t.cyl([0.0; 3], 5.0, 10.0, s))?; round(&b, vec![t.edge(&b, [0.0, 5.0, 10.0])?], t.r(5.0)) }),
        ("slotted-rim", "post R10 x 12 with a slot 6 wide and 5 deep, one rim arc chamfered by 1 then the other", {
            let slab = integral(&|x: f64| 2.0 * (100.0 - x * x).sqrt(), -3.0, 3.0, 1e-10);
            let take = integral(&|u: f64| { let rho = 10.0 - u; (2.0 * PI - 4.0 * (3.0 / rho).asin()) * rho * (1.0 - u) }, 0.0, 1.0, 1e-10);
            PI * 1200.0 - slab * 5.0 - take }, true, |t, s| {
            let b = cut(&t.put(t.cyl([0.0; 3], 10.0, 12.0, s))?, &t.put(t.bx([-3.0, -20.0, 7.0], [6.0, 40.0, 10.0]))?)?;
            let b = chamfer(&b, vec![t.edge(&b, [10.0, 0.0, 12.0])?], t.r(1.0))?; chamfer(&b, vec![t.edge(&b, [-10.0, 0.0, 12.0])?], t.r(1.0)) }),
        ("tray", "block 20 x 20 x 10, upright edges round R2, open top, wall 2", { let v = 400.0 - (4.0 - PI) * 4.0; v * 10.0 - 256.0 * 8.0 }, false, |t, _| {
            let b = t.put(t.bx([0.0; 3], [20.0, 20.0, 10.0]))?;
            let e = [[0.0, 0.0, 5.0], [20.0, 0.0, 5.0], [20.0, 20.0, 5.0], [0.0, 20.0, 5.0]].into_iter().map(|p| t.edge(&b, p)).collect::<R<Vec<_>>>()?;
            let b = round(&b, e, t.r(2.0))?; shell(&b, &[t.face(&b, [10.0, 10.0, 10.0])?], t.r(2.0)) }),
        ("cup", "post R5 x 10, open top, wall 1", PI * 106.0, true, |t, s| { let b = t.put(t.cyl([0.0; 3], 5.0, 10.0, s))?; shell(&b, &[t.face(&b, [0.0, 0.0, 10.0])?], t.r(1.0)) }),
        ("cone-hollow", "cone R5 x 12, closed hollow, wall 1", PI * 100.0 * (1.0 - 0.7f64.powi(3)), true, |t, s| shell(&t.put(t.cone_in(&t.frame([0.0; 3], Z, s), 5.0, 0.0, 12.0))?, &[], t.r(1.0))),
        ("bowl", "lower half of a ball R5, flat open, wall 1", 0.5 * (ball(5.0) - ball(4.0)), true, |t, s| {
            let b = cut(&t.put(t.sphere_in(&t.frame([0.0; 3], X, s), 5.0))?, &t.put(t.bx([-9.0, -9.0, 0.0], [18.0, 18.0, 9.0]))?)?; shell(&b, &[t.face(&b, [0.0; 3])?], t.r(1.0)) }),
        ("grown-ell", "L prism 20 x 20, legs 5, inner upright edge round R2, every face moved out by 2", (24.0f64.powi(2) - 225.0) * 14.0, false, |t, _| {
            let b = t.put(t.prism(&[[0.0, 0.0], [20.0, 0.0], [20.0, 5.0], [5.0, 5.0], [5.0, 20.0], [0.0, 20.0]], 10.0))?;
            let b = round(&b, vec![t.edge(&b, [5.0, 5.0, 5.0])?], t.r(2.0))?; offset_all(&b, t.r(2.0)) }),
        ("ball-on-corner", "cube 20 less a ball R5 about one corner", 8000.0 - ball(5.0) / 8.0, true, |t, s| cut(&t.put(t.bx([0.0; 3], [20.0; 3]))?, &t.put(t.sphere_in(&t.frame([20.0; 3], Z, s), 5.0))?)),
        ("steinmetz", "common part of two bars R5 crossing square", 2000.0 / 3.0, true, |t, s| t.both(&t.put(t.cyl([0.0, 0.0, -10.0], 5.0, 20.0, 0.0))?, &t.put(t.cyl_in(&t.frame([-10.0, 0.0, 0.0], X, s), 5.0, 20.0))?)),
        ("steinmetz-join", "two bars R5 x 20 crossing square, joined", PI * 1000.0 - 2000.0 / 3.0, true, |t, s| t.join(&t.put(t.cyl([0.0, 0.0, -10.0], 5.0, 20.0, 0.0))?, &t.put(t.cyl_in(&t.frame([-10.0, 0.0, 0.0], X, s), 5.0, 20.0))?)),
        ("bars-touch", "two bars R5 x 20 side by side, touching along a line, joined", PI * 1000.0, true, |t, s| t.join(&t.put(t.cyl([0.0; 3], 5.0, 20.0, 0.0))?, &t.put(t.cyl([10.0, 0.0, 0.0], 5.0, 20.0, s))?)),
        ("bar-in-drum", "drum R15 x 40 less a bar R5 across it that touches its wall from inside", PI * 9000.0 - bar_drum, true, |t, s| cut(&t.put(t.cyl([0.0, 0.0, -20.0], 15.0, 40.0, 0.0))?, &t.put(t.cyl_in(&t.frame([-20.0, 10.0, 0.0], X, s), 5.0, 40.0))?)),
        ("viviani", "common part of a ball R10 and a cylinder R5 through its centre line", viv, true, |t, s| t.both(&t.put(t.sphere_in(&t.frame([0.0; 3], Z, 0.0), 10.0))?, &t.put(t.cyl([5.0, 0.0, -15.0], 5.0, 30.0, s))?)),
        ("ball-on-face", "cube 20 with a ball R5 resting on it, joined", 8000.0 + ball(5.0), true, |t, s| t.join(&t.put(t.bx([-10.0, -10.0, 0.0], [20.0; 3]))?, &t.put(t.sphere_in(&t.frame([0.0, 0.0, 25.0], X, s), 5.0))?)),
        ("stack", "two cylinders R10 end to end, joined", PI * 2500.0, true, |t, s| t.join(&t.put(t.cyl([0.0; 3], 10.0, 10.0, 0.0))?, &t.put(t.cyl([0.0, 0.0, 10.0], 10.0, 15.0, s))?)),
        ("plate-and-ring", "ring R15 / r5 cut in half by a block", PI * PI * 15.0 * 25.0, true, |t, s| cut(&t.put(t.torus_in(&t.frame([0.0; 3], Z, s), 15.0, 5.0))?, &t.put(t.bx([-30.0, -30.0, 0.0], [60.0, 60.0, 10.0]))?)),
        ("lens-soft", "lens of two posts R10 x 5, axes 14 apart, top outline round R0.5", {
            let lens = |a: f64, d: f64| { let x = 0.5 * d; 2.0 * (a * a * (x / a).acos() - x * (a * a - x * x).sqrt()) };
            lens(10.0, 14.0) * 5.0 - integral(&|q: f64| (lens(10.0, 14.0) - lens(10.0 - 0.5 * (1.0 - q.sin()), 14.0)) * 0.5 * q.sin(), 0.0, 0.5 * PI, 1e-10) }, false, |t, _| {
            let b = t.both(&t.put(t.cyl([0.0; 3], 10.0, 5.0, 0.0))?, &t.put(t.cyl([14.0, 0.0, 0.0], 10.0, 5.0, 0.0))?)?;
            round(&b, vec![t.edge(&b, [10.0, 0.0, 5.0])?, t.edge(&b, [4.0, 0.0, 5.0])?], t.r(0.5)) }),
    ]
}

fn main() {
    let mut out = Vec::new();
    for (name, input, v, seamed, run) in shapes() {
        for t in places() {
            // every place at the plain seam, and the plain, turned and far places at all of them
            let seams: &[f64] = if seamed && matches!(t.name, "plain" | "turned" | "turned-far-1e5") { &[0.0, 37.0, 90.0, 180.0] } else { &[0.0] };
            for &s in seams {
                let want = solid(v * t.scale.powi(3)).any_pieces().touching().within(1e-7 * v * t.scale.powi(3));
                out.push(Case::new(format!("a6-{name}-{}-s{s}", t.name), "the same shape elsewhere", format!("{input}; {}, seam {s}", t.name), want, "the plain closed form times the scale cubed", move || run(&t, s)));
            }
        }
    }
    scx_edge_cases::drive::main("a6-across", out);
}
