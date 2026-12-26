//! Area 1: a round between two faces that share no edge (issue 610), mostly without a plate.
//! Without the feature `between` scx has no function for it and every such case is a gap; the
//! cases where the two walls touch or cross run on the ordinary round and need no feature.

use scx_brep::{Brep, FaceId};
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, integral, solid};
use scx_surface::Surface;

/// Two walls side by side: their radii, the distance of their axes, and the ball.
#[derive(Clone, Copy)]
struct Gap {
    a: f64,
    b: f64,
    d: f64,
    r: f64,
}

impl Gap {
    /// The ball's centre in front, wall A's axis at the origin and wall B's at (d, 0).
    fn centre(&self) -> [f64; 2] {
        let (p, q) = (self.a + self.r, self.b + self.r);
        let x = (p * p - q * q + self.d * self.d) / (2.0 * self.d);
        [x, (p * p - x * x).sqrt()]
    }
    /// The filled area in front of the line through both axes: the triangle of the three centres
    /// less the sectors of both walls and of the ball, plus the half lens the walls share.
    fn half(&self) -> f64 {
        let [x, y] = self.centre();
        let (fa, fb) = (y.atan2(x), y.atan2(self.d - x));
        let fr = PI - fa - fb;
        0.5 * (self.d * y - self.a * self.a * fa - self.b * self.b * fb - self.r * self.r * fr) + 0.5 * self.lens()
    }
    fn area(&self) -> f64 {
        2.0 * self.half()
    }
    fn lens(&self) -> f64 {
        let (a, b, d) = (self.a, self.b, self.d);
        if d >= a + b { return 0.0; }
        let x = (d * d + a * a - b * b) / (2.0 * d);
        let cap = |r: f64, x: f64| r * r * (x / r).acos() - x * (r * r - x * x).sqrt();
        cap(a, x) + cap(b, d - x)
    }
    fn say(&self) -> String {
        format!("walls R{} and R{}, axes {} apart, ball {}", self.a, self.b, self.d, self.r)
    }
}

const STD: Gap = Gap { a: 15.0, b: 15.0, d: 40.0, r: 10.0 };

/// The cylinder faces of radius `r` about the vertical line through `(x, y)`.
fn walls(b: &Brep, [x, y]: [f64; 2], r: f64) -> Vec<FaceId> {
    faces_where(b, |s| {
        let Surface::Cylinder(c) = s else { return false };
        let f = c.frame();
        (c.radius().mm() - r).abs() < 1e-9 * r && (f.origin().x - x).hypot(f.origin().y - y) < 1e-6 * (1.0 + x.abs())
    })
}

#[cfg(feature = "between")]
fn between(b: &Brep, sides: [Vec<FaceId>; 2], r: f64) -> R<Brep> {
    use scx_blend::{BetweenAsk, Size, blend_between};
    let ask = BetweenAsk { sides, size: Size::Radius(mm(r)), section: scx_surface::blend::Section::Circle, near: None };
    with(|cx| blend_between(b, &[ask], cx)).map(|d| d.done.body).map_err(|e| fail("blend between", e.kind(), e))
}
#[cfg(not(feature = "between"))]
fn between(_: &Brep, _: [Vec<FaceId>; 2], _: f64) -> R<Brep> {
    scx_edge_cases::gap("a round is asked for by edges only; see issue 610")
}

fn fill(b: &Brep, g: Gap) -> R<Brep> {
    between(b, [walls(b, [0.0, 0.0], g.a), walls(b, [g.d, 0.0], g.b)], g.r)
}

/// The area of the disc of radius `r` within `h` of a line through its centre, one side of it.
fn strip(r: f64, h: f64) -> f64 {
    h * (r * r - h * h).sqrt() + r * r * (h / r).asin()
}

/// A yoke round the back: an arm from each axis outward, 10 wide, and a bar behind joining them,
/// all from `z0` to `z1`. Nothing of it stands between the walls.
fn yoke(g: Gap, z0: f64, z1: f64) -> R<(Brep, f64)> {
    let (l, m, back) = (-g.a - 20.0, g.d + g.b + 20.0, -g.a - 30.0);
    let h = z1 - z0;
    let left = bx([l, -5.0, z0], [-l, 10.0, h])?;
    let right = bx([g.d, -5.0, z0], [m - g.d, 10.0, h])?;
    let legs = [bx([l, back, z0], [10.0, 5.0 - back, h])?, bx([m - 10.0, back, z0], [10.0, 5.0 - back, h])?];
    let bar = bx([l, back, z0], [m - l, 10.0, h])?;
    let y = union(&union(&bar, &legs[0])?, &legs[1])?;
    let y = union(&union(&y, &left)?, &right)?;
    // bar + legs outside the bar + arms outside the legs
    let area = (m - l) * 10.0
        + 2.0 * 10.0 * (5.0 - back - 10.0)
        + 10.0 * (-l - 10.0) + 10.0 * (m - g.d - 10.0);
    Ok((y, area * h))
}

/// How wide the yoke's arm is at side B: narrower than a thin wall, since a round's foot may lie past that
/// wall's axis.
fn thin(g: Gap, w: f64) -> f64 { if g.b < 0.5 * w { 0.8 * g.b } else { w } }

/// `b`, whose walls stand at `(o, 0)` and `(o + d, 0)`, joined at the far sides by a yoke over `yz`
/// that is `s` times as wide as [`yoke`]'s.
fn join_far(b: &Brep, g: Gap, yz: [f64; 2], o: f64, s: f64) -> R<Brep> {
    let (l, m, back, w, h) = (-g.a - 20.0 * s, g.d + g.b + 20.0 * s, -g.a - 30.0 * s, 10.0 * s, yz[1] - yz[0]);
    let part = |x: f64, y: f64, dx: f64, dy: f64| bx([o + x, y, yz[0]], [dx, dy, h]);
    let mut y = part(l, back, m - l, w)?;
    for p in [part(l, back, w, 0.5 * w - back)?, part(m - w, back, w, 0.5 * w - back)?, part(l, -0.5 * w, -l, w)?, part(g.d, -0.5 * thin(g, w), m - g.d, thin(g, w))?] { y = union(&y, &p)?; }
    union(&y, b)
}
/// What that yoke adds to two upright walls that stand all along `yz`.
fn far_volume(g: Gap, yz: [f64; 2], s: f64) -> f64 {
    let (l, m, back, w) = (-g.a - 20.0 * s, g.d + g.b + 20.0 * s, -g.a - 30.0 * s, 10.0 * s);
    let area = (m - l) * w + 2.0 * w * (0.5 * w - back - w) + w * (-l - w) + thin(g, w) * (m - g.d - w);
    (area - strip(g.a, 0.5 * w) - strip(g.b, 0.5 * thin(g, w))) * (yz[1] - yz[0])
}

/// The two walls over their own heights, joined at the far sides by a yoke over `yz`.
fn yoked(g: Gap, za: [f64; 2], zb: [f64; 2], yz: [f64; 2], seam: f64) -> R<Brep> {
    let a = cyl([0.0, 0.0, za[0]], g.a, za[1] - za[0], seam)?;
    let b = cyl([g.d, 0.0, zb[0]], g.b, zb[1] - zb[0], 180.0 - seam)?;
    let (y, _) = yoke(g, yz[0], yz[1])?;
    union(&union(&y, &a)?, &b)
}
fn yoked_volume(g: Gap, za: [f64; 2], zb: [f64; 2], yz: [f64; 2]) -> f64 {
    let (_, y) = yoke(g, yz[0], yz[1]).expect("yoke");
    // each arm runs from the axis outward: the half strip of it inside the wall counts once
    let shared = |z: [f64; 2]| (z[1].min(yz[1]) - z[0].max(yz[0])).max(0.0);
    PI * (g.a * g.a * (za[1] - za[0]) + g.b * g.b * (zb[1] - zb[0])) + y - strip(g.a, 5.0) * shared(za) - strip(g.b, 5.0) * shared(zb)
}

fn cases() -> Vec<Case> {
    let mut v = Vec::new();
    let sector = "circle sectors of the triangle of centres";

    // ---- with a plate: the figures of the issue, to tie the formula down
    for g in [STD, Gap { b: 10.0, d: 35.0, ..STD }] {
        let vol = 120.0 * 80.0 * 10.0 + PI * (g.a * g.a + g.b * g.b) * 30.0 + g.area() * 30.0;
        v.push(Case::new(format!("a1-plate-{}-{}", g.b, g.d), "plate", format!("{}, 30 high on a 120 x 80 x 10 plate", g.say()),
            solid(vol), sector, move || {
                let p = bx([-40.0, -40.0, -10.0], [120.0, 80.0, 10.0])?;
                let b = union(&union(&p, &cyl([0.0; 3], g.a, 30.0, 0.0)?)?, &cyl([g.d, 0.0, 0.0], g.b, 30.0, 0.0)?)?;
                fill(&b, g)
            }));
    }

    // ---- no plate, joined at the far sides
    let z = [0.0f64, 30.0];
    for (name, za, zb, yz) in [
        ("same", z, z, z),
        ("yoke-low", z, z, [0.0, 8.0]),
        ("yoke-mid", z, z, [10.0, 20.0]),
        ("shifted", z, [10.0, 40.0], [12.0, 28.0]),
        ("inside", [0.0, 50.0], [15.0, 25.0], [16.0, 24.0]),
        ("ends-level-below", z, [0.0, 50.0], [0.0, 10.0]),
        ("overlap-0.001", [0.0, 10.0], [9.999, 20.0], [0.0, 20.0]),
        ("overlap-0.0001", [0.0, 10.0], [9.9999, 20.0], [0.0, 20.0]),
    ] {
        let g = STD;
        let h = za[1].min(zb[1]) - za[0].max(zb[0]);
        v.push(Case::new(format!("a1-far-{name}"), "joined at the far sides",
            format!("{}, A over z {za:?}, B over z {zb:?}, yoke over z {yz:?}, no plate", g.say()),
            solid(yoked_volume(g, za, zb, yz) + g.area() * h), format!("{sector}, times the common height {h:.3}"),
            move || fill(&yoked(g, za, zb, yz, 0.0)?, g)));
    }
    for (name, zb) in [("end-to-end", [10.0, 20.0]), ("apart", [12.0, 20.0])] {
        v.push(Case::new(format!("a1-far-{name}"), "no common height", format!("{}, A over z [0, 10], B over z {zb:?}", STD.say()),
            Want::Refusal, "the walls stand over no common height", move || fill(&yoked(STD, [0.0, 10.0], zb, [0.0, 20.0], 0.0)?, STD)));
    }

    // ---- free ends: two bodies that touch nothing
    v.push(Case::new("a1-two-solids", "two separate solids", format!("{}, both z 0 to 30, nothing joins them", STD.say()),
        solid((2.0 * PI * 225.0 + STD.area()) * 30.0).faces(8), format!("{sector}; the filling joins them"), || {
            fill(&union(&cyl([0.0; 3], 15.0, 30.0, 0.0)?, &cyl([40.0, 0.0, 0.0], 15.0, 30.0, 0.0)?)?, STD)
        }));

    // ---- the seam on, beside and away from the line where the round meets the wall (36.87 deg)
    let foot = STD.centre()[1].atan2(STD.centre()[0]).to_degrees();
    for s in [0.0, 37.0, 90.0, 180.0, foot, foot + 1e-5, foot + 1e-3] {
        v.push(Case::new(format!("a1-seam-{s:.5}"), "seam", format!("{}, seams at {s:.5} and {:.5} deg, yoked", STD.say(), 180.0 - s),
            solid(yoked_volume(STD, z, z, z) + STD.area() * 30.0), sector, move || fill(&yoked(STD, z, z, z, s)?, STD)));
    }

    // ---- the ball's size: too small to reach, through the gap, just past it, very large
    let bridge = (400.0 - 225.0) / 30.0;
    for (name, r, ok) in [("reach", 5.0, false), ("through", 5.5, false), ("bridge", bridge, false),
        ("bridge+1e-3", bridge + 1e-3, true), ("bridge+1e-4", bridge + 1e-4, true), ("r100", 100.0, true), ("r10000", 1e4, true)] {
        let g = Gap { r, ..STD };
        let want = if ok { solid((2.0 * PI * 225.0 + g.area()) * 30.0) } else { Want::Refusal };
        v.push(Case::new(format!("a1-ball-{name}"), "ball size", format!("{}, two free posts 30 high", g.say()), want,
            if ok { sector.to_owned() } else { format!("no material stays between the rounds up to {bridge:.6}") }, move || {
                fill(&union(&cyl([0.0; 3], 15.0, 30.0, 0.0)?, &cyl([40.0, 0.0, 0.0], 15.0, 30.0, 0.0)?)?, g)
            }));
    }
    for g in [Gap { a: 15.0, b: 0.5, d: 20.0, r: 10.0 }, Gap { a: 200.0, b: 2.0, d: 206.0, r: 5.0 }] {
        v.push(Case::new(format!("a1-unequal-{}-{}", g.a, g.b), "unequal radii", format!("{}, free posts 30 high", g.say()),
            solid((PI * (g.a * g.a + g.b * g.b) + g.area()) * 30.0), sector, move || {
                fill(&union(&cyl([0.0; 3], g.a, 30.0, 0.0)?, &cyl([g.d, 0.0, 0.0], g.b, 30.0, 0.0)?)?, g)
            }));
    }

    // ---- ends on a tilted or curved face
    for (name, tilt) in [("across", [0.0, 0.2]), ("along", [0.2, 0.0])] {
        // both tops cut by z = 30 + tx (x - 20) + ty y: over figures symmetric about (20, 0) the mean height is 30
        v.push(Case::new(format!("a1-tilted-{name}"), "ends on a tilted face",
            format!("{}, posts z 0 to 60 cut by the plane z = 30 + {} (x - 20) + {} y", STD.say(), tilt[0], tilt[1]),
            solid((2.0 * PI * 225.0 + STD.area()) * 30.0), format!("{sector}; mean height 30 by symmetry"), move || {
                let b = union(&cyl([0.0; 3], 15.0, 60.0, 0.0)?, &cyl([40.0, 0.0, 0.0], 15.0, 60.0, 0.0)?)?;
                let n = [-tilt[0], -tilt[1], 1.0];
                let f = frame([20.0, 0.0, 30.0], n, 0.0);
                let block = block_in(&scx_num::frame::Frame::new(f.to_world(p3([-100.0, -100.0, 0.0])), f.z().as_vec(), f.x().as_vec()).expect("frame"), [200.0, 200.0, 100.0])?;
                fill(&cut(&b, &block)?, STD)
            }));
    }
    let domed_volume = {
        // both tops on the ball of radius 60 about (20, 0, -10)
        let top = |x: f64, y: f64| (3600.0 - (x - 20.0).powi(2) - y * y).sqrt() - 10.0;
        let posts = 2.0 * integral(&|x: f64| { let w = (225.0 - x * x).max(0.0).sqrt(); integral(&|y| top(x, y), -w, w, 1e-7) }, -15.0, 15.0, 1e-5);
        let g = STD;
        let web = integral(&|y: f64| {
            // from wall to wall where the walls stand, from the ball past their feet
            let c = g.centre();
            let foot_y = c[1] * 15.0 / 25.0;
            let x0 = if y.abs() <= foot_y { (225.0 - y * y).sqrt() } else { f64::NAN };
            if x0.is_nan() { return 0.0; }
            integral(&|x| top(x, y), x0, 40.0 - x0, 1e-7)
        }, -9.0, 9.0, 1e-5);
        // the part beyond the feet, up to the ball
        let c = g.centre();
        let beyond = 2.0 * integral(&|x: f64| {
            let yb = c[1] - (100.0 - (x - c[0]).powi(2)).max(0.0).sqrt();
            integral(&|y| top(x, y), 9.0, yb.max(9.0), 1e-8) - if yb < 9.0 { integral(&|y| top(x, y), yb, 9.0, 1e-8) } else { 0.0 }
        }, 12.0, 28.0, 1e-5);
        v.push(Case::new("a1-domed", "ends on a curved face", format!("{}, both tops on the ball R60 about (20, 0, -10)", STD.say()),
            solid(posts + web + beyond).within(2e-3), "double integral of the ball's height over the section", || {
                let b = union(&cyl([0.0; 3], 15.0, 60.0, 0.0)?, &cyl([40.0, 0.0, 0.0], 15.0, 60.0, 0.0)?)?;
                fill(&common(&b, &sphere_in(&at([20.0, 0.0, -10.0]), 60.0)?)?, STD)
            }));
        posts + web + beyond
    };
    // ---- rims rounded first: the walls end at a tangent edge, 2 below the top
    let rims_volume = {
        // a post with both rims rounded: less two rings of the corner area by Pappus
        let ring = 2.0 * PI * ((4.0 - PI) * (15.0 - 2.0) + 4.0 * (0.5 * 2.0) - PI * (4.0 * 2.0 / (3.0 * PI)));
        2.0 * (PI * 225.0 * 30.0 - 2.0 * ring) + STD.area() * 26.0
    };
    v.push(Case::new("a1-rounded-rims", "walls end at a round", format!("{}, free posts 30 high, all four rims rounded R2 first", STD.say()),
        solid(rims_volume), format!("{sector} over z 2 to 28; Pappus for the rims"), || {
            let b = union(&cyl([0.0; 3], 15.0, 30.0, 0.0)?, &cyl([40.0, 0.0, 0.0], 15.0, 30.0, 0.0)?)?;
            let rims = edges_where(&b, |p| p[2].abs() < 1e-9 || (p[2] - 30.0).abs() < 1e-9)?;
            fill(&round(&b, rims, 2.0)?, STD)
        }));

    // ---- slanted axes and tapered walls
    v.push(Case::new("a1-leaning-together", "slanted axes", "two free round bars R15, axes 40 apart, both leaning 10 deg along y, cut flat at z 0 and 30, ball 10",
        solid({
            // square to the axes the section is the standard one; a cut by a slanting plane keeps volume = area / cos * height
            (2.0 * PI * 225.0 + STD.area()) * 30.0 / 10f64.to_radians().cos()
        }), format!("{sector}, over the slant length 30 / cos 10"), || {
            let (s, k) = 10f64.to_radians().sin_cos();
            let dir = [0.0, s, k];
            let bar = |x: f64| cyl_in(&frame([x, -40.0 * s, -40.0 * k], dir, 0.0), 15.0, 120.0);
            let b = common(&union(&bar(0.0)?, &bar(40.0)?)?, &bx([-50.0, -100.0, 0.0], [150.0, 200.0, 30.0])?)?;
            let sides = [0.0, 40.0].map(|x| faces_where(&b, |s| matches!(s, Surface::Cylinder(c) if {
                let f = c.frame(); (f.origin().x - x).abs() < 1e-6 })));
            between(&b, sides, 10.0)
        }));
    {
        // tapered walls: numeric, slice by slice; the ball's track y0(z)^2 = (R(z)+r/cos a)^2 - c^2 and the
        // envelope section solved in the slice
        let vol = tapered_web(25.0, 0.5, 30.0, 30.0, 14.0);
        let frustum = PI * 30.0 / 3.0 * (25.0 * 25.0 + 25.0 * 10.0 + 100.0);
        v.push(Case::new("a1-tapered", "tapered walls", "cones R25 at z 0 to R10 at z 30, axes 60 apart, ball 14, on a plate 140 x 80 x 10",
            solid(140.0 * 80.0 * 10.0 + 2.0 * frustum + vol).within(0.05), format!("slices of the ball's envelope, web {vol:.3}"), || {
                let p = bx([-40.0, -40.0, -10.0], [140.0, 80.0, 10.0])?;
                let b = union(&union(&p, &cone_in(&at([0.0; 3]), 25.0, 10.0, 30.0)?)?, &cone_in(&at([60.0, 0.0, 0.0]), 25.0, 10.0, 30.0)?)?;
                let side = |x: f64| faces_where(&b, |s| matches!(s, Surface::Cone(c) if (c.frame().origin().x - x).abs() < 1.0));
                between(&b, [side(0.0), side(60.0)], 14.0)
            }));
    }

    // ---- a round wall beside a flat one, and flat walls
    {
        // axis 25 from the flat wall, R15, ball 10
        let (big, d, r) = (15.0, 25.0, 10.0f64);
        let y = ((big + r) * (big + r) - (d - r) * (d - r)).sqrt();
        let f = y.atan2(d - r);
        let half = 0.5 * (d + r) * y - 0.5 * big * big * f - 0.5 * r * r * (PI - f);
        v.push(Case::new("a1-post-and-wall", "round and flat wall", "a post R15 and a block with a flat side 25 from its axis, both z 0 to 30, ball 10",
            solid((PI * 225.0 + 20.0 * 100.0 + 2.0 * half) * 30.0), "trapezoid less the two sectors", || {
                let b = union(&cyl([0.0; 3], 15.0, 30.0, 0.0)?, &bx([25.0, -50.0, 0.0], [20.0, 100.0, 30.0])?)?;
                let wall = face_at(&b, [25.0, 30.0, 15.0])?;
                between(&b, [walls(&b, [0.0, 0.0], 15.0), vec![wall]], 10.0)
            }));
        // a groove with a flat floor 4 wide and walls 30 deg off upright: the ball swallows the floor
        let (w, a, r) = (4.0, 30f64.to_radians(), 10.0f64);
        let tip = 0.5 * w / a.tan(); // how far below the floor the walls would meet
        let c = r / a.sin(); // the ball's centre above that tip
        let kite = r * r / a.tan();
        let web = kite - r * r * (0.5 * PI - a) - 0.5 * w * tip;
        v.push(Case::new("a1-groove-floor", "a face between is swallowed", "block 60 x 30 x 30, groove with a floor 4 wide at z 10 and walls 30 deg off upright, ball 10 on both walls",
            solid({
                let top = 0.5 * w + 20.0 * a.tan();
                60.0 * 30.0 * 30.0 - (0.5 * w + top) * 20.0 * 30.0 + web * 30.0
            }), format!("kite less sector less the tip under the floor; the ball's centre {:.3} above the floor", c - tip), move || {
                let top = 0.5 * w + 20.0 * a.tan();
                let f = scx_num::frame::Frame::new(p3([0.0, 0.0, 0.0]), v3([0.0, -1.0, 0.0]), v3([1.0, 0.0, 0.0])).expect("frame");
                let b = extrude(polygon(&[[-30.0, 0.0], [30.0, 0.0], [30.0, 30.0], [top, 30.0], [0.5 * w, 10.0], [-0.5 * w, 10.0], [-top, 30.0], [-30.0, 30.0]]), vec![], &f, [0.0, 30.0])?;
                let mid = 0.5 * (top + 0.5 * w);
                let l = face_at(&b, [-mid, -15.0, 20.0])?;
                let m = face_at(&b, [mid, -15.0, 20.0])?;
                between(&b, [vec![l], vec![m]], 10.0)
            }));
        v.push(Case::new("a1-parallel-flats", "flat walls that never close", "two flat walls 10 apart on a plate, ball 5",
            Want::Refusal, "a ball of half the gap touches both everywhere, any other nowhere", || {
                let b = extrude(polygon(&[[0.0, 0.0], [50.0, 0.0], [50.0, 30.0], [30.0, 30.0], [30.0, 10.0], [20.0, 10.0], [20.0, 30.0], [0.0, 30.0]]), vec![], &at([0.0; 3]), [0.0, 20.0])?;
                let l = face_at(&b, [20.0, 20.0, 10.0])?;
                let m = face_at(&b, [30.0, 20.0, 10.0])?;
                between(&b, [vec![l], vec![m]], 5.0)
            }));
    }

    // ---- walls that touch or cross: the ordinary round takes over (no feature needed)
    for (d, name) in [(30.0, "touch"), (30.0 - 1e-4, "cross-1e-4"), (30.0 - 1e-3, "cross-1e-3"), (29.0, "cross-1"), (20.0, "cross-10"), (30.0 + 1e-4, "part-1e-4"), (30.0 + 1e-3, "part-1e-3")] {
        for plate in [false, true] {
            let g = Gap { d, r: 4.0, ..STD };
            let base = if plate { 120.0 * 80.0 * 10.0 } else { 0.0 };
            let vol = base + (2.0 * PI * 225.0 - g.lens() + g.area()) * 30.0;
            let run = move || {
                let (a, b) = (cyl([0.0; 3], 15.0, 30.0, 180.0)?, cyl([d, 0.0, 0.0], 15.0, 30.0, 0.0)?);
                let both = if plate {
                    union(&union(&bx([-40.0, -40.0, -10.0], [120.0, 80.0, 10.0])?, &a)?, &b)?
                } else {
                    union(&a, &b)?
                };
                match edges_where(&both, |p| (p[0] - 0.5 * d).abs() < 1e-3 && p[1].abs() < 6.0 + 1e-6 + (225.0 - 0.25 * d * d).max(0.0).sqrt()) {
                    Ok(e) => round(&both, e, 4.0),
                    Err(_) => fill(&both, g),
                }
            };
            v.push(Case::new(format!("a1-{name}{}", if plate { "-plate" } else { "" }), "walls that touch or cross",
                format!("{}, 30 high{}", g.say(), if plate { ", on a plate" } else { ", no plate" }), solid(vol),
                format!("{sector}, the shared lens counted once"), run));
        }
    }

    // ---- the free posts of the families above once more, joined at the far sides, so that they are one
    // solid (two solids that touch nowhere may be refused as such)
    let posts = |g: Gap, h: f64, o: f64| union(&cyl([o, 0.0, 0.0], g.a, h, 0.0)?, &cyl([o + g.d, 0.0, 0.0], g.b, h, 0.0)?);
    let low = [0.0, 8.0];
    for (name, r, ok) in [("reach", 5.0, false), ("through", 5.5, false), ("bridge", bridge, false),
        ("bridge+1e-3", bridge + 1e-3, true), ("bridge+1e-4", bridge + 1e-4, true), ("r100", 100.0, true), ("r10000", 1e4, true)] {
        let g = Gap { r, ..STD };
        let want = if ok { solid((2.0 * PI * 225.0 + g.area()) * 30.0 + far_volume(g, low, 1.0)) } else { Want::Refusal };
        v.push(Case::new(format!("a1-yoked-ball-{name}"), "ball size", format!("{}, 30 high, joined at the far sides over z 0 to 8", g.say()), want,
            if ok { sector.to_owned() } else { format!("no material stays between the rounds up to {bridge:.6}") }, move || fill(&join_far(&posts(g, 30.0, 0.0)?, g, low, 0.0, 1.0)?, g)));
    }
    for g in [Gap { a: 15.0, b: 0.5, d: 20.0, r: 10.0 }, Gap { a: 200.0, b: 2.0, d: 206.0, r: 5.0 }] {
        v.push(Case::new(format!("a1-yoked-unequal-{}-{}", g.a, g.b), "unequal radii", format!("{}, 30 high, joined at the far sides over z 0 to 8", g.say()),
            solid((PI * (g.a * g.a + g.b * g.b) + g.area()) * 30.0 + far_volume(g, low, 1.0)), sector, move || fill(&join_far(&posts(g, 30.0, 0.0)?, g, low, 0.0, 1.0)?, g)));
    }
    for (name, tilt) in [("across", [0.0, 0.2]), ("along", [0.2, 0.0]), ("slightly", [0.0, 1e-6])] {
        v.push(Case::new(format!("a1-yoked-tilted-{name}"), "ends on a tilted face",
            format!("{}, posts z 0 to 60 cut by the plane z = 30 + {} (x - 20) + {} y, joined at the far sides over z 0 to 8", STD.say(), tilt[0], tilt[1]),
            solid((2.0 * PI * 225.0 + STD.area()) * 30.0 + far_volume(STD, low, 1.0)), format!("{sector}; mean height 30 by symmetry"), move || {
                let f = frame([20.0, 0.0, 30.0], [-tilt[0], -tilt[1], 1.0], 0.0);
                let block = block_in(&scx_num::frame::Frame::new(f.to_world(p3([-100.0, -100.0, 0.0])), f.z().as_vec(), f.x().as_vec()).expect("frame"), [200.0, 200.0, 100.0])?;
                fill(&join_far(&cut(&posts(STD, 60.0, 0.0)?, &block)?, STD, low, 0.0, 1.0)?, STD)
            }));
    }
    v.push(Case::new("a1-yoked-domed", "ends on a curved face", format!("{}, both tops on the ball R60 about (20, 0, -10), joined at the far sides over z 0 to 8", STD.say()),
        solid(domed_volume + far_volume(STD, low, 1.0)).within(2e-3), "double integral of the ball's height over the section", move || {
            fill(&join_far(&common(&posts(STD, 60.0, 0.0)?, &sphere_in(&at([20.0, 0.0, -10.0]), 60.0)?)?, STD, low, 0.0, 1.0)?, STD)
        }));
    v.push(Case::new("a1-yoked-rounded-rims", "walls end at a round", format!("{}, 30 high, all four rims rounded R2 first, joined at the far sides over z 10 to 20", STD.say()),
        solid(rims_volume + far_volume(STD, [10.0, 20.0], 1.0)), format!("{sector} over z 2 to 28; Pappus for the rims"), move || {
            let b = posts(STD, 30.0, 0.0)?;
            let rims = edges_where(&b, |p| p[2].abs() < 1e-9 || (p[2] - 30.0).abs() < 1e-9)?;
            fill(&join_far(&round(&b, rims, 2.0)?, STD, [10.0, 20.0], 0.0, 1.0)?, STD)
        }));
    {
        let (s, k) = 10f64.to_radians().sin_cos();
        // an arm inside its slanted bar: half the bar's section over the arm's width, slice by slice
        let inside = 2.0 * integral(&|z: f64| integral(&|y: f64| (225.0 - ((y - z * s / k) * k).powi(2)).sqrt(), -5.0, 5.0, 1e-9), 0.0, 8.0, 1e-7);
        let arms = far_volume(STD, low, 1.0) + 2.0 * strip(15.0, 5.0) * 8.0 - inside;
        v.push(Case::new("a1-yoked-leaning-together", "slanted axes", "two round bars R15, axes 40 apart, both leaning 10 deg along y, cut flat at z 0 and 30, joined at the far sides over z 0 to 8, ball 10",
            solid((2.0 * PI * 225.0 + STD.area()) * 30.0 / k + arms).within(1e-5), format!("{sector}, over the slant length 30 / cos 10"), move || {
                let bar = |x: f64| cyl_in(&frame([x, -40.0 * s, -40.0 * k], [0.0, s, k], 0.0), 15.0, 120.0);
                let b = common(&union(&bar(0.0)?, &bar(40.0)?)?, &bx([-50.0, -100.0, 0.0], [150.0, 200.0, 30.0])?)?;
                let b = join_far(&b, STD, low, 0.0, 1.0)?;
                let sides = [0.0, 40.0].map(|x| faces_where(&b, |f| matches!(f, Surface::Cylinder(c) if (c.frame().origin().x - x).abs() < 1e-6)));
                between(&b, sides, 10.0)
            }));
    }
    for gap in [1e-4, 1e-3] {
        let g = Gap { d: 30.0 + gap, r: 4.0, ..STD };
        v.push(Case::new(format!("a1-yoked-part-{gap:e}"), "walls that touch or cross", format!("{}, 30 high, joined at the far sides over z 0 to 8", g.say()),
            solid((2.0 * PI * 225.0 + g.area()) * 30.0 + far_volume(g, low, 1.0)), sector, move || fill(&join_far(&posts(g, 30.0, 0.0)?, g, low, 0.0, 1.0)?, g)));
    }
    for (name, o, s) in [("far-1e5", 1e5, 1.0), ("tiny-0.01", 0.0, 0.01), ("huge-100", 0.0, 100.0)] {
        let g = Gap { a: 15.0 * s, b: 15.0 * s, d: 40.0 * s, r: 10.0 * s };
        v.push(Case::new(format!("a1-yoked-{name}"), "place and scale", format!("{}, {} high, at x = {o}, joined at the far sides", g.say(), 30.0 * s),
            solid((2.0 * PI * g.a * g.a + g.area()) * 30.0 * s + far_volume(g, [0.0, 8.0 * s], s)), sector, move || {
                let b = join_far(&posts(g, 30.0 * s, o)?, g, [0.0, 8.0 * s], o, s)?;
                between(&b, [walls(&b, [o, 0.0], g.a), walls(&b, [o + g.d, 0.0], g.b)], g.r)
            }));
    }

    // walls that touch in a line, asked by their faces and not by the line
    for (name, base, yz) in [("free", 0.0, None), ("plate", 96_000.0, None), ("yoked", 0.0, Some(low))] {
        let g = Gap { d: 30.0, r: 4.0, ..STD };
        let more = yz.map_or(base, |yz| far_volume(g, yz, 1.0));
        v.push(Case::new(format!("a1-touch-by-faces-{name}"), "walls that touch or cross",
            format!("{}, 30 high, {}, asked by the two walls", g.say(), match name { "free" => "no plate", "plate" => "on a 120 x 80 x 10 plate", _ => "joined at the far sides over z 0 to 8" }),
            solid((2.0 * PI * 225.0 + g.area()) * 30.0 + more), sector, move || {
                let b = union(&cyl([0.0; 3], 15.0, 30.0, 180.0)?, &cyl([30.0, 0.0, 0.0], 15.0, 30.0, 0.0)?)?;
                let b = if name == "plate" { union(&bx([-40.0, -40.0, -10.0], [120.0, 80.0, 10.0])?, &b)? } else { b };
                fill(&match yz { Some(yz) => join_far(&b, g, yz, 0.0, 1.0)?, None => b }, g)
            }));
    }

    // ---- the same gap far off, tiny, huge, mirrored, sides swapped
    for (name, o, s) in [("far-1e5", 1e5, 1.0), ("tiny-0.01", 0.0, 0.01), ("huge-100", 0.0, 100.0)] {
        let g = Gap { a: 15.0 * s, b: 15.0 * s, d: 40.0 * s, r: 10.0 * s };
        v.push(Case::new(format!("a1-{name}"), "place and scale", format!("{}, free posts {} high, at x = {o}", g.say(), 30.0 * s),
            solid((2.0 * PI * g.a * g.a + g.area()) * 30.0 * s), sector, move || {
                let b = union(&cyl([o, 0.0, 0.0], g.a, 30.0 * s, 0.0)?, &cyl([o + g.d, 0.0, 0.0], g.b, 30.0 * s, 0.0)?)?;
                between(&b, [walls(&b, [o, 0.0], g.a), walls(&b, [o + g.d, 0.0], g.b)], g.r)
            }));
    }
    // two free posts are two solids: the issue leaves open whether they are joined or refused
    for c in &mut v {
        let free = ["two-solids", "ball-", "unequal-", "tilted-", "domed", "rounded-rims", "leaning-together", "part-1e-", "far-1e5", "tiny-", "huge-"];
        if c.id.strip_prefix("a1-").is_some_and(|n| !n.ends_with("-plate") && free.iter().any(|f| n.starts_with(f))) {
            if let Want::Solid { refusable, .. } = &mut c.want { *refusable = true; }
        }
    }
    v
}

/// The volume a ball of radius `r` fills between two equal cones `R(z) = r0 - t z` over `0..h`,
/// their axes `2 c` apart: in each slice the area between the walls and the ball's envelope.
fn tapered_web(r0: f64, t: f64, h: f64, c: f64, r: f64) -> f64 {
    let ca = 1.0 / (1.0 + t * t).sqrt();
    let y0 = |z: f64| { let q = r0 - t * z + r / ca; (q * q - c * c).max(0.0).sqrt() };
    // the ball's swept solid: a point of the middle plane's neighbourhood is filled unless a ball covers it;
    // in slice z at depth x from the middle plane the front of the filling is min over centres of y0 - sqrt(r2 - x2 - dz2)
    let front = |x: f64, z: f64| -> f64 {
        let w = (r * r - x * x).max(0.0).sqrt();
        let f = |s: f64| { let zc = z + w * s.sin(); y0(zc) - w * s.cos() };
        let (mut lo, mut hi) = (-0.5 * PI, 0.5 * PI);
        for _ in 0..90 {
            let (a, b) = (lo + 0.381_966 * (hi - lo), hi - 0.381_966 * (hi - lo));
            if f(a) < f(b) { hi = b } else { lo = a }
        }
        f(0.5 * (lo + hi))
    };
    let slice = |z: f64| -> f64 {
        let rz = r0 - t * z;
        // from the middle plane to where the front meets the wall
        let gap = |x: f64| -> f64 {
            let wall = { let u = c - x; if u >= rz { 0.0 } else { (rz * rz - u * u).sqrt() } };
            (front(x, z) - wall).max(0.0)
        };
        4.0 * integral(&gap, 0.0, r.min(c), 1e-7)
    };
    integral(&slice, 0.0, h, 1e-4)
}

fn main() {
    scx_edge_cases::drive::main("a1-between", cases());
}
