#![allow(warnings, clippy::all)]
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId, EdgeShape, FaceId};
use scx_check::Scope;
use scx_make::*;
use scx_num::{budget::{Budget, Stop}, frame::Frame, units::Length, vector2d::Point2, vector3d::{Point3, Vec3}};
use scx_nurbs::Approach;
use scx_planar::{Region, Segment};
use scx_surfacing::bridge::*;
use scx_testkit::bodies::made::{Span, extrude};
fn doc() -> Document { Document::default() }
fn p(x: f64, y: f64, z: f64) -> Point3 { Point3::new(x, y, z) }
fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x, y, z) }
fn mm(x: f64) -> Length { Length::from_mm(x) }
fn with_cx<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let d = doc();
    let (settings, mut scratch, stop) = (Settings::default(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&d, &settings, &mut scratch, &stop, &NoTrace);
    f(&mut cx)
}
fn prism(f: Frame, c: &[(f64, f64)], h: f64) -> Brep {
    let n = c.len();
    let at = |i: usize| Point2::new(c[i % n].0, c[i % n].1);
    let sides = (0..n).map(|i| Segment::Line { start: at(i), end: at(i + 1) }).collect();
    let r = Region::new(sides, vec![], doc().resolution()).unwrap();
    extrude(&r, &f, Span::new(mm(0.0), mm(h)), &doc()).unwrap().body
}
fn mid(b: &Brep, e: EdgeId) -> Point3 {
    match b.edge(e).unwrap().shape() { EdgeShape::Curve { curve, interval } => curve.point(0.5 * (interval.min() + interval.max())), _ => panic!() }
}
fn angles(ss: &[&scx_nurbs_surface::NurbsSurface<3>], name: &str, t: f64) -> [f64; 2] {
    let mut worst = [0.0f64; 2];
    for s in ss {
        for i in 0..=400 {
            let w = i as f64 / 400.0;
            let j = s.jet::<1>([0.0, w], [Approach::Above, if w < 1.0 { Approach::Above } else { Approach::Below }]).unwrap();
            let g = |i, k| { let q = j.get(i, k).unwrap(); v(q[0], q[1], q[2]) };
            let nn = g(1, 0).cross(g(0, 1)).normalized().unwrap().as_vec();
            let at = g(0, 0);
            if (at.x - 20.0).abs() < 1e-6 { continue; }
            let side = usize::from(at.x > 20.0);
            let nf = if side == 0 { v(0.0, 0.0, 1.0) } else if name == "across" { v(0.0, -t, 1.0) } else { v(-t, 0.0, 1.0) };
            let nf = nf.normalized().unwrap().as_vec();
            worst[side] = worst[side].max(nn.cross(nf).length().asin().to_degrees());
        }
    }
    worst
}
fn main() {
    let t = 5f64.to_radians().tan();
    // across: x along the chain, the top of B rises to the back; along: it rises along the chain
    let a = prism(Frame::new(p(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)).unwrap(), &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], 20.0);
    let across = prism(Frame::new(p(20.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)).unwrap(), &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0 + 10.0 * t), (0.0, 10.0)], 20.0);
    let along = prism(Frame::new(p(0.0, 10.0, 0.0), v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)).unwrap(), &[(20.0, 0.0), (40.0, 0.0), (40.0, 10.0 + 20.0 * t), (20.0, 10.0)], 10.0);
    for (name, b, m2) in [("across", across, p(30.0, 0.0, 10.0)), ("along", along, p(30.0, 0.0, 10.0 + 10.0 * t))] {
        let body = with_cx(|cx| boolean(&a, &b, BooleanOp::Union, cx)).unwrap().body;
        println!("{name}: faces {}", body.faces().count());
        let find = |q: Point3| body.edges().find(|e| matches!(e.shape(), EdgeShape::Curve { .. }) && mid(&body, e.id()).distance(q) < 1e-9).map(|e| e.id());
        let chain = [find(p(10.0, 0.0, 10.0)).unwrap(), find(m2).unwrap()];
        for n in [11usize, 41] {
            for order in [EndOrder::G1, EndOrder::G2] {
                let f = section_frames(&body, &chain, v(0.0, -1.0, 0.0), n, 0.2);
                if n == 11 && order == EndOrder::G1 { println!("  section_frames: {:?}", f.as_ref().map(|f| f.len())); }
                let f = with_cx(|cx| {
                    let mut bu = Budget::unlimited();
                    let l = ChainLine::new(&body, &chain, false, v(0.0, -1.0, 0.0), Leave::Across, 0.2, order, cx.doc.resolution(), &mut bu, &Stop::new())?;
                    println!("  corners {}", l.corners()?.len());
                    l.frames(&l.start()?, &l.end()?, false, n, [None, None])
                });
                let far = point_frames(&[p(0.0, -20.0, 0.0), p(40.0, -20.0, 0.0)], v(0.0, 1.0, 0.0), n).unwrap();
                let f = match f { Ok(f) => f, Err(e) => { println!("  frames {e:?}"); continue; } };
                let out = with_cx(|cx| loft_blend(&[f, far], [order, EndOrder::G1], [0.0; 2], cx));
                match out {
                    Ok(o) => {
                        let worst = angles(&[&o.surface], name, t);
                        let made = o.made.as_ref().map(|m| m.body.faces().count()).map_err(|e| format!("{e:?}"));
                        println!("  {n} {order:?}: one surface, sheet {made:?}, angle to the face beside up to {:.3} and {:.3} deg", worst[0], worst[1]);
                    }
                    Err(e) => println!("  {n} {order:?}: {e:?}"),
                }
            }
        }
        let farb = prism(Frame::new(p(0.0, -20.0, -10.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)).unwrap(), &[(0.0, 0.0), (0.0, 10.0), (-10.0, 10.0), (-10.0, 0.0)], 40.0);
        let fe = farb.edges().find(|e| mid(&farb, e.id()).distance(p(20.0, -20.0, 0.0)) < 1e-9).unwrap().id();
        for order in [EndOrder::G1, EndOrder::G2] {
            let (fc, bc) = ([fe], chain);
            let s1 = ChainSide { body: &body, chain: &bc, order, align: None, seam: None };
            let s2 = ChainSide { body: &farb, chain: &fc, order, align: None, seam: None };
            let r = with_cx(|cx| blend_between(&s1, &s2, [0.0; 2], 41, cx));
            println!("  blend_between {order:?}: {}", match r { Ok(b) => { let ss: Vec<_> = b.faces.iter().map(|f| &f.blend.surface).collect(); format!("{} faces, angle {:?}", b.faces.len(), angles(&ss, name, t)) }, Err(e) => format!("{e:?}") });
        }
    }
}
