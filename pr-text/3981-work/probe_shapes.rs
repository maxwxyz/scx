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
fn cases(s: f64) -> Vec<Case> {
    let un = |a: &Brep, b: &Brep| op(a, b, BooleanOp::Union);
    let cut = |a: &Brep, b: &Brep| op(a, b, BooleanOp::Subtract);
    let q = 270.0 + s;
    let boss = |x: f64, r: f64| cyl(x, 0.0, r, 10.0, 30.0, q);
    let hole = |x: f64, r: f64| cyl(x, 0.0, r, -5.0, 40.0, 0.0);
    let plate = blk([-30.0, -12.0, 0.0], [80.0, 24.0, 20.0]);
    let bossed = un(&plate, &boss(0.0, 10.0));
    let holed = cut(&bossed, &hole(30.0, 3.0));
    let f = || circle(0.0, 10.0, 20.0);
    let h = |d: f64| (circle(30.0, 3.0, 20.0), d);
    let one = |b: Brep| cut(&un(&b, &boss(0.0, 10.0)), &hole(30.0, 3.0));
    let mut v: Vec<Case> = vec![
        ("issue", holed.clone(), f(), vec![h(1.0)], vec![2.0001, 2.01, 3.0, 5.0]),
        ("oneside", one(blk([-30.0, -12.0, 0.0], [80.0, 52.0, 20.0])), f(), vec![h(1.0)], vec![2.01, 4.0]),
        ("othside", one(blk([-30.0, -40.0, 0.0], [80.0, 52.0, 20.0])), f(), vec![h(1.0)], vec![2.01]),
        ("corner", one(blk([-12.0, -12.0, 0.0], [62.0, 52.0, 20.0])), f(), vec![h(1.0)], vec![2.01, 4.0]),
        ("end", one(blk([-12.0, -12.0, 0.0], [62.0, 24.0, 20.0])), f(), vec![h(1.0)], vec![2.01]),
        ("disc", cut(&un(&cyl(13.0, 0.0, 25.0, 0.0, 20.0, 45.0), &boss(0.0, 10.0)), &hole(30.0, 3.0)), f(), vec![h(1.0)], vec![2.01, 3.0]),
        ("twofeet", un(&bossed, &cyl(32.0, 0.0, 8.0, 10.0, 30.0, q)), f(), vec![(circle(32.0, 8.0, 20.0), 4.01)], vec![2.01]),
        ("smallfoot", un(&bossed, &cyl(32.0, 0.0, 5.0, 10.0, 30.0, q)), f(), vec![(circle(32.0, 5.0, 20.0), 1.0)], vec![2.01]),
        ("upright", bossed.clone(), f(), vec![(along([50.0, 12.0, 10.0]), 2.0)], vec![2.01]),
        ("endtop", bossed.clone(), f(), vec![(along([50.0, 0.0, 20.0]), 2.0)], vec![2.01]),
        ("sidetop", bossed.clone(), f(), vec![(along([-20.0, 12.0, 20.0]), 1.0)], vec![2.01]),
        ("sidebottom", bossed.clone(), f(), vec![(along([-20.0, 12.0, 0.0]), 1.0)], vec![2.01]),
        ("bottomrim", holed.clone(), f(), vec![(circle(30.0, 3.0, 0.0), 1.0)], vec![2.01]),
        ("bosstop", bossed.clone(), f(), vec![(circle(0.0, 10.0, 40.0), 1.0)], vec![2.01]),
        ("near", cut(&bossed, &hole(15.0, 2.0)), f(), vec![(circle(15.0, 2.0, 20.0), 0.5)], vec![2.01]),
        ("touch", cut(&bossed, &hole(15.0, 2.0)), f(), vec![(circle(15.0, 2.0, 20.0), 1.2)], vec![2.01]),
        ("three", cut(&holed, &hole(42.0, 3.0)), f(), vec![h(1.0), (circle(42.0, 3.0, 20.0), 2.0)], vec![2.01]),
        ("wall", one(un(&plate, &blk([-30.0, 12.0, 0.0], [80.0, 10.0, 35.0]))), f(), vec![h(1.0)], vec![2.01]),
        ("bore", cut(&cut(&plate, &cyl(0.0, 0.0, 10.0, -5.0, 40.0, q)), &hole(30.0, 3.0)), f(), vec![h(1.0)], vec![2.01]),
        ("pocketpost", cut(&un(&cut(&blk([-30.0, -20.0, 0.0], [80.0, 40.0, 20.0]), &blk([-20.0, -12.0, 12.0], [60.0, 24.0, 20.0])), &cyl(0.0, 0.0, 10.0, 5.0, 30.0, q)), &hole(30.0, 3.0)), circle(0.0, 10.0, 12.0), vec![(circle(30.0, 3.0, 12.0), 1.0)], vec![2.01]),
    ];
    // the plate's side already rounded: the foot runs out over a smooth edge
    let doc = Document::default();
    let e = line(&plate, [0.0, 12.0, 20.0]);
    let soft = blend(&plate, &[ask(e, 1.0, true)], &mut PlainCx::new().cx(&doc)).unwrap().done.body;
    v.push(("softside", one(soft), f(), vec![h(1.0)], vec![2.01]));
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
