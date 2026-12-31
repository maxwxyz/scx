use scx_blend::{BlendAsk, Chamfer, Size, blend};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId, EdgeShape};
use scx_check::Scope;
use scx_curve::Curve;
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::blend::Section;
fn mm(x: f64) -> Length { Length::from_mm(x) }
fn cyl(x: f64, y: f64, r: f64, z: f64, h: f64, seam: f64) -> Brep {
    let (s, c) = seam.to_radians().sin_cos();
    let f = Frame::new(Point3::new(x, y, z), Vec3::Z, Vec3::new(c, s, 0.0)).unwrap();
    scx_make::cylinder(&f, mm(r), mm(h), &mut PlainCx::new().cx(&Document::default())).unwrap().body
}
fn op(a: &Brep, b: &Brep, o: BooleanOp) -> Brep { boolean(a, b, o, &mut PlainCx::new().cx(&Document::default())).unwrap().body }
fn rim(b: &Brep, x: f64, r: f64, z: f64) -> EdgeId {
    b.edges().find(|e| match e.shape() {
        EdgeShape::Curve { curve: Curve::Circle(c), .. } => c.frame().origin().distance(Point3::new(x, 0.0, z)) < 1e-9 && (c.radius().mm() - r).abs() < 1e-9,
        _ => false }).unwrap().id()
}
fn ask(edges: Vec<EdgeId>, d: f64, round: bool) -> BlendAsk {
    BlendAsk { edges, size: if round { Size::Radius(mm(d)) } else { Size::Chamfer(Chamfer::Equal(mm(d))) }, section: if round { Section::Circle } else { Section::Chord } }
}

fn go(tag: &str, b: &Brep, asks: &[BlendAsk], promote: bool) {
    if let Ok(k) = std::env::var("KIND") { if !k.split(',').all(|k| tag.contains(k)) { return; } }
    for proofs in [Proofs::Prove, Proofs::Sample] {
        if std::env::var_os("PROVE").is_some() && proofs == Proofs::Sample { continue; }
        let doc = Document::default();
        let settings = Settings::new().with_proofs(proofs);
        let settings = settings.with_geometry_promotion_disabled(!promote);
        let (mut scratch, stop) = (Scratch::new(), Stop::new());
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let at = std::time::Instant::now();
        let opts = scx_blend::BlendOptions { wall_foot: if std::env::var_os("CUT").is_some() { scx_blend::WallFoot::CutUnder } else { scx_blend::WallFoot::Stop }, ..scx_blend::BlendOptions::default() };
        let r = scx_blend::blend_with(b, asks, &opts, &mut cx);
        let ms = at.elapsed().as_millis();
        match r {
            Ok(o) => {
                let owed = format!("{:?}", o.done.report);
                let out = o.done.body;
                let rep = scx_check::check(&out, &mut cx, Scope::Full).unwrap();
                let v = volume(&out, RelAccuracy::new(1e-10).unwrap(), &mut Scratch::new(), &mut Budget::unlimited(), &Stop::new()).map(|v| v.value).unwrap();
                if !rep.list.is_empty() { println!("   findings {:?}", rep.list); }
                println!("{tag} {proofs:?} | {v:.6} {:?}{} faces {} ms {ms} {}", rep.class, rep.list.len(), out.faces().count(), owed.chars().take(120).collect::<String>());
            }
            Err(e) => println!("{tag} {proofs:?} | {} ms {ms}", format!("{e:?}").chars().take(330).collect::<String>()),
        }
    }
}
fn at_rim(b: &Brep, x: f64, r: f64, z: f64) -> Vec<EdgeId> {
    let on = |p: Point3| (p.z - z).abs() < 1e-6 && ((p.x - x).hypot(p.y) - r).abs() < 1e-6;
    b.edges().filter(|e| match e.shape() { EdgeShape::Curve { curve, interval } => (0..5).all(|k| on(curve.point(interval.min() + (interval.max() - interval.min()) * f64::from(k) / 4.0))), _ => false }).map(|e| e.id()).collect()
}

fn blk(o: [f64; 3], d: [f64; 3]) -> Brep {
    let f = Frame::new(Point3::new(o[0], o[1], o[2]), Vec3::Z, Vec3::X).unwrap();
    scx_make::block(&f, d.map(mm), &mut PlainCx::new().cx(&Document::default())).unwrap().body
}
fn cone(x: f64, r0: f64, r1: f64, z: f64, h: f64) -> Brep {
    let f = Frame::new(Point3::new(x, 0.0, z), Vec3::Z, Vec3::X).unwrap();
    scx_make::cone(&f, [mm(r0), mm(r1)], mm(h), &mut PlainCx::new().cx(&Document::default())).unwrap().body
}

fn line(b: &Brep, p: [f64; 3]) -> Vec<EdgeId> {
    let p = Point3::new(p[0], p[1], p[2]);
    b.edges().filter(|e| {
        let (a, z) = (e.start().point(), e.end().point());
        let len = a.distance(z);
        let straight = match e.shape() { EdgeShape::Curve { curve, interval } => curve.point(0.5 * (interval.min() + interval.max())).distance(a.midpoint(z)) < 1e-6, _ => false };
        straight && len > 1e-6 && (a.distance(p) + z.distance(p) - len).abs() < 1e-6
    }).map(|e| e.id()).collect()
}
type Pick = Box<dyn Fn(&Brep) -> Vec<EdgeId>>;
fn circle(x: f64, r: f64, z: f64) -> Pick { Box::new(move |b| at_rim(b, x, r, z)) }
fn along(p: [f64; 3]) -> Pick { Box::new(move |b| line(b, p)) }
/// name, body, the foot, the other picks with their sizes
type Case = (&'static str, Brep, Pick, Vec<(Pick, f64)>, Vec<f64>);
/// The edges of `b` on `z` between radii `a` and `c` about `x`.
fn between(x: f64, z: f64, a: f64, c: f64) -> Pick {
    Box::new(move |b| {
        let on = |p: Point3| (p.z - z).abs() < 1e-6 && (a..=c).contains(&(p.x - x).hypot(p.y));
        b.edges().filter(|e| match e.shape() { EdgeShape::Curve { curve, interval } => (0..5).all(|k| on(curve.point(interval.min() + (interval.max() - interval.min()) * f64::from(k) / 4.0))), _ => false }).map(|e| e.id()).collect()
    })
}
fn rounded_square(a: f64, r: f64, turn: f64, z: f64, h: f64) -> Brep {
    let (s, c) = turn.to_radians().sin_cos();
    let o = Point3::new(-a * c + a * s, -a * s - a * c, z);
    let f = Frame::new(o, Vec3::Z, Vec3::new(c, s, 0.0)).unwrap();
    let b = scx_make::block(&f, [mm(2.0 * a), mm(2.0 * a), mm(h)], &mut PlainCx::new().cx(&Document::default())).unwrap().body;
    let up: Vec<EdgeId> = b.edges().filter(|e| (e.start().point().z - e.end().point().z).abs() > 1.0).map(|e| e.id()).collect();
    let doc = Document::default();
    blend(&b, &[ask(up, r, true)], &mut PlainCx::new().cx(&doc)).unwrap().done.body
}
fn cases(s: f64) -> Vec<Case> {
    let un = |a: &Brep, b: &Brep| op(a, b, BooleanOp::Union);
    let cut = |a: &Brep, b: &Brep| op(a, b, BooleanOp::Subtract);
    let q = 270.0 + s;
    let boss = |x: f64, r: f64| cyl(x, 0.0, r, 10.0, 30.0, q);
    let hole = |x: f64, r: f64, seam: f64| cyl(x, 0.0, r, -5.0, 40.0, seam);
    let plate = blk([-30.0, -12.0, 0.0], [80.0, 24.0, 20.0]);
    let wide = blk([-30.0, -40.0, 0.0], [80.0, 80.0, 20.0]);
    let bossed = un(&plate, &boss(0.0, 10.0));
    let h = |d: f64| (circle(30.0, 3.0, 20.0), d);
    let sq = |turn: f64| cut(&un(&plate, &rounded_square(8.0, 5.0, turn, 10.0, 30.0)), &hole(30.0, 3.0, 0.0));
    let ring = || between(0.0, 20.0, 7.9, 9.4);
    let cone = |r1: f64| cut(&un(&plate, &{
        let (sn, c) = q.to_radians().sin_cos();
        let f = Frame::new(Point3::new(0.0, 0.0, 20.0), Vec3::Z, Vec3::new(c, sn, 0.0)).unwrap();
        scx_make::cone(&f, [mm(10.0), mm(r1)], mm(15.0), &mut PlainCx::new().cx(&Document::default())).unwrap().body
    }), &hole(30.0, 3.0, 0.0));
    let mut v: Vec<Case> = vec![
        ("sizes", cut(&bossed, &hole(30.0, 3.0, 0.0)), circle(0.0, 10.0, 20.0), vec![h(1.0)], vec![1.9, 1.9999, 2.0, 2.000001, 2.00001, 9.0, 12.0]),
        ("cone", cone(7.0), circle(0.0, 10.0, 20.0), vec![h(1.0)], vec![2.01, 4.0]),
        ("horn", cone(11.0), circle(0.0, 10.0, 20.0), vec![h(1.0)], vec![2.01, 4.0]),
        ("holeover", cut(&bossed, &hole(45.0, 3.0, 0.0)), circle(0.0, 10.0, 20.0), vec![(circle(45.0, 3.0, 20.0), 2.01)], vec![2.01]),
        ("holeover180", cut(&bossed, &hole(45.0, 3.0, 180.0)), circle(0.0, 10.0, 20.0), vec![(circle(45.0, 3.0, 20.0), 2.01)], vec![2.01]),
        ("wideplate", cut(&un(&wide, &boss(0.0, 10.0)), &hole(15.0, 2.0, 0.0)), circle(0.0, 10.0, 20.0), vec![(circle(15.0, 2.0, 20.0), 1.2)], vec![2.01]),
        ("crossfeet", cut(&un(&bossed, &cyl(23.0, 0.0, 10.0, 10.0, 30.0, q)), &hole(43.0, 3.0, 0.0)), circle(0.0, 10.0, 20.0), vec![(circle(23.0, 10.0, 20.0), 2.01), (circle(43.0, 3.0, 20.0), 1.0)], vec![2.01]),
        ("crossfeet2", un(&bossed, &cyl(23.0, 0.0, 10.0, 10.0, 30.0, q)), circle(0.0, 10.0, 20.0), vec![(circle(23.0, 10.0, 20.0), 2.01)], vec![2.01]),
    ];
    if s == 0.0 {
        for (name, turn) in [("square0", 0.0), ("square10", 10.0), ("square20", 20.0), ("square30", 30.0), ("square45", 45.0), ("square70", 70.0)] {
            v.push((name, sq(turn), ring(), vec![h(1.0)], vec![2.9, 3.16, 3.5, 4.2]));
        }
    }
    v
}
fn main() {
    let only = std::env::var("ONLY").unwrap_or_else(|_| "planes,nets".into());
    let seams: Vec<f64> = std::env::var("SEAMS").unwrap_or_else(|_| "0,37,90,135,180,200,270,315".into()).split(',').map(|x| x.parse().unwrap()).collect();
    for s in seams {
        for (name, b, foot, rest, sizes) in cases(s) {
            for how in only.split(',') {
                let b = if how == "planes" { b.clone() } else { scx_bodyq::nurbs_twin(&b, &[]).unwrap().body };
                for d in &sizes {
                    for round in [false, true] {
                        let tag = |k: &str| format!("{how} seam {s} {name} {} {d} {k}", if round { "round" } else { "chamfer" });
                        let first = ask(foot(&b), *d, round);
                        assert!(!first.edges.is_empty(), "{name}");
                        let mut all = vec![first.clone()];
                        all.extend(rest.iter().map(|(p, d)| ask(p(&b), *d, round)));
                        assert!(all.iter().all(|a| !a.edges.is_empty()), "{name}");
                        go(&tag("alone"), &b, &all[..1], true);
                        go(&tag("own"), &b, &all, true);
                        let mut back = all.clone();
                        back.reverse();
                        go(&tag("back"), &b, &back, true);
                        let mixed: Vec<_> = std::iter::once(first.clone()).chain(rest.iter().map(|(p, d)| ask(p(&b), *d, !round))).collect();
                        go(&tag("mixed"), &b, &mixed, true);
                        go(&tag("one"), &b, &[ask(all.iter().flat_map(|a| a.edges.clone()).collect(), *d, round)], true);
                        let doc = Document::default();
                        if let Ok(o) = blend(&b, &all[..1], &mut PlainCx::new().cx(&doc)) {
                            let after = o.done.body;
                            let left: Vec<_> = rest.iter().map(|(p, d)| ask(p(&after), *d, round)).collect();
                            if left.iter().all(|a| !a.edges.is_empty()) { go(&tag("turns"), &after, &left, true); } else { println!("{} Prove | nothing left", tag("turns")); }
                        }
                    }
                }
            }
        }
    }
}
