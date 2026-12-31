use scx_blend::{BlendAsk, Chamfer, Size, blend};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document, EdgeId, EdgeShape};
use scx_check::Scope;
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Surface;
use scx_surface::blend::Section;
fn mm(x: f64) -> Length { Length::from_mm(x) }
fn fr(o: [f64; 3], z: Vec3, x: Vec3) -> Frame { Frame::new(Point3::new(o[0], o[1], o[2]), z, x).unwrap() }
fn blk(o: [f64; 3], d: [f64; 3]) -> Brep { scx_make::block(&fr(o, Vec3::Z, Vec3::X), d.map(mm), &mut PlainCx::new().cx(&Document::default())).unwrap().body }
fn cut(a: &Brep, b: &Brep) -> Brep { boolean(a, b, BooleanOp::Subtract, &mut PlainCx::new().cx(&Document::default())).unwrap().body }
fn vol(b: &Brep) -> f64 { volume(b, RelAccuracy::new(1e-11).unwrap(), &mut Scratch::new(), &mut Budget::unlimited(), &Stop::new()).map(|v| v.value).unwrap() }
/// edges in the top z = 0 but no line
fn rim(b: &Brep, far: f64) -> Vec<EdgeId> {
    b.edges().filter(|e| match e.shape() {
        EdgeShape::Curve { curve, interval } => {
            let p = |k: usize| curve.point(interval.min() + interval.length() * k as f64 / 8.0);
            (0..=8).all(|k| p(k).z.abs() < 1e-7 && p(k).x.hypot(p(k).y) < far) && {
                let (a, z, m) = (p(0), p(8), p(3));
                let (u, w) = (z - a, m - a);
                a.distance(z) < 1e-9 || u.cross(w).dot(u.cross(w)).sqrt() > 1e-6
            }
        }
        _ => false }).map(scx_brep::Edge::id).collect()
}
fn main() {
    let only: Option<Vec<String>> = std::env::var("ONLY").ok().map(|s| s.split(',').map(String::from).collect());
    let rots: Vec<f64> = std::env::var("ROT").unwrap_or("0,60,130,180,250".into()).split(',').map(|s| s.parse().unwrap()).collect();
    let modes = if std::env::var_os("PROVE").is_some() { vec![Proofs::Prove] } else { vec![Proofs::Sample] };
    let gap = 5.5;
    for tool in ["ballz", "ballflat", "balllean", "bore", "cone", "leanbore"] {
        if only.as_ref().is_some_and(|o| !o.iter().any(|o| o == tool)) { continue; }
        for &rot in &rots {
            let (s, c) = rot.to_radians().sin_cos();
            let turn = |v: [f64; 3]| Vec3::new(c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]);
            let made = {
                let mut p = PlainCx::new(); let doc = Document::default(); let cx = &mut p.cx(&doc);
                match tool {
                    "ballz" => scx_make::sphere(&fr([0.0; 3], Vec3::Z, turn([1.0, 0.2, 0.0])), mm(5.0), cx).unwrap().body,
                    "ballflat" => scx_make::sphere(&fr([0.0; 3], turn([1.0, 0.0, 0.0]), turn([0.0, 0.2, 1.0])), mm(5.0), cx).unwrap().body,
                    "balllean" => scx_make::sphere(&fr([0.0; 3], turn([0.3, -0.4, 0.86]), turn([1.0, 0.2, 0.0])), mm(5.0), cx).unwrap().body,
                    "bore" => scx_make::cylinder(&fr([0.0, 0.0, -8.0], Vec3::Z, turn([1.0, 0.0, 0.0])), mm(5.0), mm(20.0), cx).unwrap().body,
                    "cone" => scx_make::cone(&fr([0.0, 0.0, -4.0], Vec3::Z, turn([1.0, 0.0, 0.0])), [mm(2.0), mm(5.0)], mm(4.0), cx).unwrap().body,
                    // leans the same way at every turn, its seam round its own axis
                    _ => { let (sn, cs) = 0.2f64.sin_cos();
                        let (z, x) = (Vec3::new(0.0, sn, cs), Vec3::X);
                        let y = z.cross(x);
                        let o = z * -9.0;
                        scx_make::cylinder(&fr([o.x, o.y, o.z], z, x * c + y * s), mm(4.9), mm(20.0), cx).unwrap().body }
                }
            };
            for side in ["one", "two", "corner", "disc"] {
                let plate = match side {
                    "one" => blk([-20.0, gap - 30.0, -10.0], [40.0, 30.0, 10.0]),
                    "two" => blk([-20.0, -gap, -10.0], [40.0, 2.0 * gap, 10.0]),
                    "corner" => blk([gap - 30.0, gap - 30.0, -10.0], [30.0, 30.0, 10.0]),
                    _ => scx_make::cylinder(&fr([0.7, 0.4, -10.0], Vec3::Z, Vec3::X), mm(6.6), mm(10.0), &mut PlainCx::new().cx(&Document::default())).unwrap().body,
                };
                let plain = cut(&plate, &made);
                let wall: Vec<_> = plain.faces().filter(|f| !matches!(f.surface(), Surface::Plane(_))).map(scx_brep::Face::id).collect();
                let forms = [("plain", plain.clone()), ("planes", scx_bodyq::nurbs_twin(&plain, &wall).unwrap().body), ("all", scx_bodyq::nurbs_twin(&plain, &[]).unwrap().body), ("wall", scx_bodyq::nurbs_twin_of(&plain, &wall).unwrap().body)];
                for (form, b) in &forms {
                    let edges = rim(b, 5.9);
                    let whole = vol(b);
                    for promote in [true, false] {
                        if promote && *form != "plain" && *form != "all" { continue; }
                        for round in [false, true] { for d in [1.0, 2.0] { for &proofs in &modes {
                            let a = BlendAsk { edges: edges.clone(), size: if round { Size::Radius(mm(d)) } else { Size::Chamfer(Chamfer::Equal(mm(d))) }, section: if round { Section::Circle } else { Section::Chord } };
                            let tag = format!("{tool} {side} {} {d} | {form} {} {rot} {proofs:?}", if round { "round" } else { "chamfer" }, if promote { "promoted" } else { "nopromo" });
                            let doc = Document::default();
                            let settings = Settings::new().with_proofs(proofs).with_geometry_promotion_disabled(!promote);
                            let (mut scratch, stop) = (Scratch::new(), Stop::new());
                            let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
                            match blend(b, &[a], &mut cx) {
                                Ok(o) => { let out = o.done.body; let rep = scx_check::check(&out, &mut cx, Scope::Full).unwrap();
                                    println!("{tag} | {:.7} {:?}{} faces {}", whole - vol(&out), rep.class, rep.list.len(), out.faces().count()); }
                                Err(e) => println!("{tag} | {}", format!("{e:?}").chars().take(200).collect::<String>().replace('|', "/")),
                            }
                        } } }
                    }
                }
            }
        }
    }
}
