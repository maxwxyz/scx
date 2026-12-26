//! Cases other people have already written up as issues, run with their own numbers: to say
//! where one builds by now. They are kept apart from the areas, which hold new cases only.

use scx_brep::Brep;
use scx_edge_cases::shapes::*;
use scx_edge_cases::{Case, R, Want, solid};

struct Out(Vec<Case>);
impl Out {
    fn add(&mut self, id: impl AsRef<str>, family: &'static str, input: impl Into<String>, want: Want, how: &str, run: impl Fn() -> R<Brep> + Send + Sync + 'static) {
        self.0.push(Case::new(format!("known-{}", id.as_ref()), family, input, want, how, run));
    }
}

fn cases() -> Vec<Case> {
    let mut o = Out(Vec::new());
    let quarter = 1.0 - PI / 4.0;

    // 10: the cusp between two equal posts, joined on one side by a block
    let base = 20.0 * (2.0 * PI * 20.25 + 40.5 - 0.5 * PI * 20.25);
    for r in [0.01, 1.0] {
        let big: f64 = 4.5;
        let d = (r * r + 2.0 * r * big).sqrt();
        let t = (d / big).atan();
        let add = 20.0 * (big * d - big * big * t - r * r * (0.5 * PI - t));
        o.add(format!("10-r{r}"), "issue 10", format!("posts R4.5 at (0, 0) and (9, 0), block x 0..9, y 0..4.5, all 20 high; the edge where the posts touch, round r {r}"), solid(base + add).or_refused(), "the issue's own formula", move || {
            let posts = union(&cyl([0.0; 3], 4.5, 20.0, 37.0)?, &bx([0.0; 3], [9.0, 4.5, 20.0])?)?;
            let b = union(&posts, &cyl([9.0, 0.0, 0.0], 4.5, 20.0, 37.0)?)?;
            let e = edge_near(&b, [4.5, 0.0, 10.0], 1e-3)?;
            round(&b, vec![e], r)
        });
    }
    // 38: the foot of a post that touches the rim of its disc from inside
    for d in [4.0, 4.9, 4.99, 5.0] {
        let plain = PI * 1100.0 + PI * 75.0;
        let want = if d == 4.0 { solid(plain + 2.0 * PI * (5.0 * quarter + 5.0 / 6.0 - PI / 4.0)) } else { Want::Sound };
        o.add(format!("38-{d}"), "issue 38", format!("post R5 x 3 on a disc R10 x 11, its axis {d} off, the foot round r 1"), want, "Pappus; where the round runs over the rim there is no formula", move || {
            let b = union(&cyl([0.0; 3], 10.0, 11.0, 37.0)?, &cyl([d, 0.0, 11.0], 5.0, 3.0, 37.0)?)?;
            let e = edge_near(&b, [d - 5.0, 0.0, 11.0], 1e-3)?;
            round(&b, vec![e], 1.0)
        });
    }
    // 50: Viviani's window far from the origin
    for (n, at0) in [("origin", [0.0; 3]), ("far", [1e5, -2e5, 5e4])] {
        o.add(format!("50-{n}"), "issue 50", format!("ball R0.1 at {at0:?}, post R0.05 x 0.3 through its centre line"), solid((2.0 * PI / 3.0 - 8.0 / 9.0) * 1e-3).within(1e-9), "Viviani", move || {
            let [x, y, z] = at0;
            common(&sphere_in(&at(at0), 0.1)?, &cyl([x + 0.05, y, z - 0.15], 0.05, 0.3, 0.0)?)
        });
    }
    // 318: an L prism grown by more than its inside round
    for r in [0.8, 1.0, 1.2] {
        let left: f64 = if r > 1.0 { r - 1.0 } else { 0.0 };
        o.add(format!("318-r{r}"), "issue 318", format!("block 20 x 20 x 20 with a wall 10 x 20 up to z 25, inside edge round r {r}, all faces out by 1"), solid(14608.0 + quarter * left * left * 22.0), "the planes meet", move || {
            let b = union(&bx([-10.0; 3], [20.0; 3])?, &bx([-10.0, -10.0, 10.0], [10.0, 20.0, 15.0])?)?;
            let e = edge_near(&b, [0.0, 0.0, 10.0], 1e-3)?;
            offset_all(&round(&b, vec![e], r)?, 1.0)
        });
    }
    // 60: a sweep whose two legs touch along a face
    let bent = || {
        let f = scx_num::frame::Frame::new(p3([-20.0, -10.0, 50.0]), v3([0.0, 0.0, -1.0]), v3([1.0, 0.0, 0.0])).expect("frame");
        sweep(polygon(&[[0.0, -10.0], [8.0, -10.0], [8.0, 10.0], [0.0, 10.0]]), &f, &[
            pl([-20.0, -10.0, 50.0], [-20.0, -10.0, 30.0]), pa([-20.0, 0.0, 30.0], [1.0, 0.0, 0.0], [-20.0, -10.0, 30.0], 180.0), pl([-20.0, 10.0, 30.0], [-20.0, 10.0, 50.0])])
    };
    let tool = 6400.0 + 1600.0 * PI;
    let big = || bx([-50.0, -50.0, 0.0], [100.0, 100.0, 60.0]);
    o.add("60-sweep", "issue 60", "rectangle 8 x 20 down 20, round half a turn of R10 and up 20, its side on the bend's axis", solid(tool), "area times length", bent);
    o.add("60-cut", "issue 60", "box 100 x 100 x 60 less that sweep", solid(6e5 - tool), "box less tool", move || cut(&big()?, &bent()?));
    o.add("60-common", "issue 60", "that sweep and the box in common", solid(tool), "the tool lies inside", move || common(&big()?, &bent()?));
    // 75: the wedge between two squares that share an edge
    o.add("75", "issue 75", "loft between two squares 10 at 90 deg that share an edge", solid(500.0), "half a cube", || {
        let f = |z: [f64; 3], x: [f64; 3]| scx_num::frame::Frame::new(p3([0.0; 3]), v3(z), v3(x)).expect("frame");
        let q = || polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        lofted(vec![(f([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]), q()), (f([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), q())])
    });
    // 309: two cubes with one chamfer and a round each, the round nearly as wide as what the chamfer leaves
    let base = || { let b = bx([0.0; 3], [10.0; 3])?; let e = edge_near(&b, [0.0, 5.0, 0.0], 1e-3)?; chamfer(&b, vec![e], 3.9999) };
    let a = move || { let b = base()?; let e = edge_near(&b, [0.0, 0.0, 7.0], 1e-3)?; round(&b, vec![e], 2.0) };
    let b2 = move || { let b = base()?; let e = edge_near(&b, [7.0, 0.0, 0.0], 1e-3)?; round(&b, vec![e], 2.0) };
    let (one, whole) = (914.469989, 1000.0 - 5.0 * 3.9999 * 3.9999);
    o.add("309-a", "issue 309", "cube 10, edge x = 0, z = 0 chamfered 3.9999, upright edge x = 0, y = 0 round r 2", solid(one).within(2e-6), "the issue's value", a);
    o.add("309-join", "issue 309", "that and the same cube with the bottom edge y = 0, z = 0 round; join", solid(whole).within(4e-6), "the chamfered cube", move || union(&a()?, &b2()?));
    o.add("309-common", "issue 309", "the same two in common", solid(2.0 * one - whole).within(4e-6), "both rounds", move || common(&a()?, &b2()?));
    // 41: the feet of two posts whose rounds cross; at r 1.5 they just touch
    for (r, want) in [(1.4999, None), (1.5, Some(5379.224205)), (2.0, Some(5400.841734))] {
        o.add(format!("41-r{r}"), "issue 41", format!("plate 40 x 30 x 4, posts R4 x 5.5 with 3 between their walls, both feet round r {r}"), want.map_or(Want::Sound, |v: f64| solid(v).within(2e-6)), "the issue's values", move || {
            let plate = bx([-20.0, -15.0, 0.0], [40.0, 30.0, 4.0])?;
            let b = union(&union(&plate, &cyl([-5.5, 0.0, 4.0], 4.0, 5.5, 37.0)?)?, &cyl([5.5, 0.0, 4.0], 4.0, 5.5, 37.0)?)?;
            let e = [edge_near(&b, [-9.5, 0.0, 4.0], 1e-3)?, edge_near(&b, [9.5, 0.0, 4.0], 1e-3)?];
            round(&b, e.to_vec(), r)
        });
    }
    // 100: a cross hole's opening on a pin, for two seams of the pin
    for (r, v) in [(0.08, 16549.5620), (0.1, 16549.5454), (0.15, 16549.4810), (0.18, 16549.4226), (0.2, 16549.3725)] {
        for seam in [0.0, 90.0] {
            o.add(format!("100-r{r}-s{seam}"), "issue 100", format!("pin R3 with a cross hole R1 off its axis by 1.5, the opening round r {r}, the pin's seam at {seam}"), solid(v).within(1e-4), "the issue's values from the other kernel, no closed form", move || {
                let b = union(&bx([0.0; 3], [40.0, 40.0, 10.0])?, &cyl_in(&frame([20.0, 0.0, 5.0], [0.0, -1.0, 0.0], seam), 3.0, 20.0)?)?;
                let b = cut(&b, &cyl([21.5, -10.0, -5.0], 1.0, 20.0, 0.0)?)?;
                let e = edges_where(&b, |p| ((p[0] - 21.5).hypot(p[1] + 10.0) - 1.0).abs() < 1e-3 && p[2] > 5.0 && ((p[0] - 20.0).hypot(p[2] - 5.0) - 3.0).abs() < 1e-3)?;
                round(&b, e, r)
            });
        }
    }
    o.0
}

fn main() { scx_edge_cases::drive::main("known", cases()); }
