// Probe, not for the tree.
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, Proofs, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_testkit::bodies::made::{Region, Segment, Span, extrude};

fn with<T>(proofs: Proofs, f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let doc = Document::default();
    let settings = Settings::new().with_proofs(proofs);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace))
}
fn prism(points: &[[f64; 2]], frame: Frame, lo: f64, hi: f64) -> Result<Brep, String> {
    let doc = Document::default();
    let p: Vec<Point2> = points.iter().map(|&[x, y]| Point2::new(x, y)).collect();
    let edges = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| Segment::line(*a, *b)).collect();
    let region = Region::new(edges, vec![], doc.resolution()).map_err(|e| format!("region {e:?}"))?;
    Ok(extrude(&region, &frame, Span::new(Length::from_mm(lo), Length::from_mm(hi)), &doc).map_err(|e| format!("extrude {e:?}"))?.body)
}
fn vol(b: &Brep) -> f64 {
    scx_mass::volume(b, scx_mass::RelAccuracy::new(1e-13).unwrap(), &mut Scratch::new(), &mut Budget::unlimited(), &Stop::new()).map_or(f64::NAN, |v| v.value)
}
type P = [f64; 2];
/// The part of `p` where `f >= 0`, f = a x + b y + c.
fn clip(p: &[P], [a, b, c]: [f64; 3]) -> Vec<P> {
    let f = |q: P| a * q[0] + b * q[1] + c;
    let mut out = vec![];
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        let (u, v) = (f(q), f(r));
        if u >= 0.0 { out.push(q); }
        if u * v < 0.0 { let t = u / (u - v); out.push([q[0] + t * (r[0] - q[0]), q[1] + t * (r[1] - q[1])]); }
    }
    out
}
/// Integral of a x + b y + c over `p`.
fn lin(p: &[P], [a, b, c]: [f64; 3]) -> f64 {
    let mut s = 0.0;
    for i in 1..p.len().saturating_sub(1) {
        let (o, q, r) = (p[0], p[i], p[i + 1]);
        let area = 0.5 * ((q[0] - o[0]) * (r[1] - o[1]) - (r[0] - o[0]) * (q[1] - o[1]));
        let g = [(o[0] + q[0] + r[0]) / 3.0, (o[1] + q[1] + r[1]) / 3.0];
        s += area * (a * g[0] + b * g[1] + c);
    }
    s
}
fn main() {
    let arg: Vec<String> = std::env::args().collect();
    let list = |i: usize, d: &str| -> Vec<f64> { arg.get(i).map_or(d, |s| s.as_str()).split(',').map(|x| x.parse().unwrap()).collect() };
    let degs = list(1, "0,1");
    let ws = list(2, "1e-5");
    let ks = list(3, "0.2");
    let mir = std::env::var("MIR").is_ok();
    let rows = std::env::var("ROWS").is_ok();
    let z = Vec3::new(0.36, -0.48, 0.8);
    let x = Vec3::new(0.8, 0.6, 0.0);
    let turns = [
        (Vec3::new(0.0, 0.0, 0.0), [Vec3::X, Vec3::Y, Vec3::Z]),
        (Vec3::new(3.0, -7.0, 2.0), [x, z.cross(x), z]),
    ];
    let mut tally: std::collections::BTreeMap<String, [usize; 2]> = Default::default();
    for &k in &ks { for &deg in &degs { for &w in &ws { for lids in if mir { [[-14.0, 14.0], [-10.0, 12.0]] } else { [[-14.0, 12.0], [-12.0, 10.0]] } { for pivot in [8.0, 0.0] {
        if pivot == 0.0 && (deg == 0.0 || std::env::var("PIVOT").is_err()) { continue; }
        let (sn, cs) = if deg == 0.0 { (0.0, 1.0) } else { f64::to_radians(deg).sin_cos() };
        let mut why = std::collections::BTreeMap::<String, usize>::new();
        let mut n = [0, 0];
        for (ti, (o, [ex, ey, ez])) in turns.iter().enumerate() {
            let at = |p: [f64; 3]| { let v = *o + *ex * p[0] + *ey * p[1] + *ez * p[2]; Point3::new(v.x, v.y, v.z) };
            let frame = Frame::new(at([0.0; 3]), *ez, *ex).unwrap();
            // B's own axes: u along its outline, v along its folds, about (0, pivot)
            let (u, v) = (*ex * cs + *ey * sn, *ey * cs - *ex * sn);
            let po = at([0.0, pivot, 0.0]) - v * pivot;
            let side = Frame::new(po, -v, u).unwrap();
            let poly: [P; 5] = if mir { [[-10., 0.], [12., 0.], [12., 8.], [0., 8.], [-10., 5.]] } else { [[-12., 0.], [10., 0.], [10., 5.], [0., 8.], [-12., 8.]] };
            let a = prism(&poly, frame, 0., 20.).unwrap();
            let [l, r] = lids;
            let top = 10. + k * w;
            let b = match prism(&[[l, -2.], [r, -2.], [r, top + 0.4 * r], [0., top], [-w, 10.], [l, 10.]], side, -10., 2.) { Ok(b) => b, Err(e) => { *why.entry(e.chars().take(80).collect()).or_default() += 1; n[1] += 1; continue; } };
            // x' = cs x + sn (y - pivot), y' = pivot + cs (y - pivot) - sn x
            let xp = [cs, sn, -sn * pivot];
            let yp = [-sn, cs, pivot - cs * pivot];
            let mut q = clip(&poly, [xp[0], xp[1], xp[2] - l]);
            q = clip(&q, [-xp[0], -xp[1], r - xp[2]]);
            q = clip(&q, [yp[0], yp[1], yp[2] + 2.0]);
            q = clip(&q, [-yp[0], -yp[1], 10.0 - yp[2]]);
            let m = |w: f64| lin(&clip(&q, [xp[0], xp[1], xp[2] + w]), [xp[0], xp[1], xp[2] + w]);
            let both = 10.0 * lin(&q, [0., 0., 1.]) + k * m(w) + (0.4 - k) * m(0.0);
            let va = 161.0 * 20.0;
            let vb = 12.0 * (12.0 * (r - l) + 0.5 * k * w * w + k * w * r + 0.2 * r * r);
            for (op, name, want) in [(BooleanOp::Intersect, "and", both), (BooleanOp::Subtract, "sub", f64::NAN), (BooleanOp::Union, "or", va + vb - both)] {
                if std::env::var("OPS").map_or(false, |o| !o.contains(name)) { continue; }
                for swap in [false, true] { for proofs in [Proofs::Prove, Proofs::Sample] {
                    let (p, q) = if swap { (&b, &a) } else { (&a, &b) };
                    let want = if name == "sub" { if swap { vb - both } else { va - both } } else { want };
                    let got = match with(proofs, |cx| boolean(p, q, op, cx)) {
                        Err(e) => Err(format!("{name} refused {}", format!("{e:?}").chars().filter(|c| !c.is_ascii_digit()).take(70).collect::<String>())),
                        Ok(d) => {
                            let g = vol(&d.body);
                            let full = with(Proofs::Prove, |cx| scx_check::check(&d.body, cx, scx_check::Scope::Full));
                            let clean = full.as_ref().is_ok_and(|c| c.is_proved()) && d.body.removed().is_empty();
                            let near = |p: Point3, q: [f64; 3]| p.distance(at(q)) < 1e-9;
                            // the strip: a face with corners on both folds
                            // where the fold x' = -q meets the wall the strip runs into, beside (0, 8)
                            let t = sn / cs;
                            let on = |q: f64, z: f64| { let x0 = (pivot - 8.0) * t - q / cs; if mir && x0 < 0.0 { let s = (-q - sn * (8.0 - pivot)) / (cs + 0.3 * sn); [s, 8.0 + 0.3 * s, z] } else { [x0, 8.0, z] } };
                            let cs4 = [on(w, 10.0), on(0.0, top)];
                            let strip = d.body.faces().filter(|f| cs4.iter().all(|&c| f.uses().any(|u| near(u.start().point(), c)))).count();
                            if (g - want).abs() > 1e-9 { Err(format!("{name} volume off {:.1e} clean {clean} strip {strip}", g - want)) }
                            else if !clean { Err(format!("{name} not clean, removed {}", d.body.removed().len())) }
                            else if strip == 0 && name == "and" { Err(format!("{name} strip lost, faces {} removed {} dv {:.1e}", d.body.faces().len(), d.body.removed().len(), g - want)) }
                            else { Ok((g - want).abs()) }
                        }
                    };
                    match got { Ok(_) => n[0] += 1, Err(e) => { n[1] += 1; let e = format!("{e} [{}{}{}]", ti, if swap { "s" } else { "-" }, if matches!(proofs, Proofs::Prove) { "P" } else { "S" }); if rows { println!("   {k} {deg} {w:e} {lids:?} {pivot} {e}"); } *why.entry(e.split(" [").next().unwrap().to_string()).or_default() += 1; } }
                } }
            }
        }
        println!("k {k} deg {deg} w {w:e} lids {lids:?} pivot {pivot}: good {} bad {} {why:?}", n[0], n[1]);
        let e = tally.entry(format!("k {k} w {w:e}")).or_default(); e[0] += n[0]; e[1] += n[1];
    } } } } }
    for (k, v) in tally { println!("SUM {k}: good {} bad {}", v[0], v[1]); }
}
