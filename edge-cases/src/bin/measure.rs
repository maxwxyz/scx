//! Times one step of one shape: `measure SHAPE NUMBER [CHORD]` prints the seconds the operation,
//! the full check and the display mesh take, each as soon as it is done, so that the last line
//! before a time limit names the step that runs on.

use std::time::Instant;

use scx_brep::Brep;
use scx_check::{Scope, check};
use scx_edge_cases::R;
use scx_edge_cases::shapes::*;
use scx_num::budget::{Budget, Stop};
use scx_tess::{TessSpec, tessellate};

const Z: [f64; 3] = [0.0, 0.0, 1.0];

fn ring(big: f64, small: f64) -> R<Brep> { torus_in(&frame([0.0; 3], Z, 0.0), big, small) }

/// Two posts R15 whose heights have `h` in common, joined behind by a bridge, and a web of
/// thickness `h` between their walls.
fn web(h: f64, bridge: bool) -> R<Brep> {
    let side = |c, a, b| arc(c, a, b, false);
    let web = extrude(vec![
        side([20.0, -15.0], [12.0, -9.0], [28.0, -9.0]),
        side([40.0, 0.0], [28.0, -9.0], [28.0, 9.0]),
        side([20.0, 15.0], [28.0, 9.0], [12.0, 9.0]),
        side([0.0; 2], [12.0, 9.0], [12.0, -9.0]),
    ], vec![], &at([0.0; 3]), [10.0 - h, 10.0])?;
    let mut y = union(&cyl([0.0; 3], 15.0, 10.0, 0.0)?, &web)?;
    y = union(&y, &cyl([40.0, 0.0, 10.0 - h], 15.0, 10.0, 0.0)?)?;
    if bridge {
        for b in [bx([-5.0, -40.0, 0.0], [50.0, 10.0, 20.0])?, bx([-5.0, -30.0, 0.0], [10.0, 30.0, 20.0])?, bx([35.0, -30.0, 0.0], [10.0, 30.0, 20.0])?] { y = union(&y, &b)?; }
    }
    Ok(y)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let x: f64 = a[1].parse().expect("a number");
    let t = Instant::now();
    let b = match a[0].as_str() {
        "ring" => ring(10.0, x),
        "pin" => cyl([0.0; 3], x, 10.0, 0.0),
        "ring-hollow" => ring(10.0, 3.0).and_then(|b| shell(&b, &[], x)),
        "ring-in" => ring(5.0, 2.0).and_then(|b| offset_all(&b, -x)),
        "web" => web(x, false),
        "web-bridge" => web(x, true),
        "viviani" => common(&sphere_in(&at([0.0; 3]), 10.0 * x).expect("ball"), &cyl([5.0 * x, 0.0, -15.0 * x], 5.0 * x, 30.0 * x, 0.0).expect("post")),
        // ball R10 and post R5 through its centre line, both turned by x about (1, 2, 2)
        "viviani-turned" | "viviani-moved" => {
            let k = [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];
            let (sn, cs) = x.sin_cos();
            let turn = |p: [f64; 3]| {
                let d = k[0] * p[0] + k[1] * p[1] + k[2] * p[2];
                let c = [k[1] * p[2] - k[2] * p[1], k[2] * p[0] - k[0] * p[2], k[0] * p[1] - k[1] * p[0]];
                [0, 1, 2].map(|i| p[i] * cs + c[i] * sn + k[i] * d * (1.0 - cs))
            };
            if a[0] == "viviani-turned" {
                let ax = turn(Z);
                common(&sphere_in(&frame([0.0; 3], ax, 0.0), 10.0).expect("ball"), &cyl_in(&frame(turn([5.0, 0.0, -15.0]), ax, 0.0), 5.0, 30.0).expect("post"))
            } else {
                let by = affine([0.0; 3], turn([1.0, 0.0, 0.0]), turn([0.0, 1.0, 0.0]), turn(Z));
                common(&moved(&sphere_in(&at([0.0; 3]), 10.0).expect("ball"), &by).expect("turned"), &moved(&cyl([5.0, 0.0, -15.0], 5.0, 30.0, 0.0).expect("post"), &by).expect("turned"))
            }
        }
        "ball-rest" => union(&bx([-10.0, -10.0, 0.0], [20.0; 3]).expect("cube"), &sphere_in(&frame([0.0, 0.0, 25.0], [1.0, 0.0, 0.0], x), 5.0).expect("ball")),
        // the ball's axis tilted by 30 deg, so that it rests on a point off its equator
        "ball-rest-tilted" => union(&bx([-10.0, -10.0, 0.0], [20.0; 3]).expect("cube"), &sphere_in(&frame([0.0, 0.0, 25.0], [0.75f64.sqrt(), 0.0, 0.5], x), 5.0).expect("ball")),
        "foot" => {
            let p = union(&bx([-6.0, -10.0, -10.0], [20.0, 20.0, 10.0]).expect("plate"), &cyl([0.0; 3], 5.0, 8.0, x).expect("post")).expect("join");
            let e = vec![edge_at(&p, [0.0, 5.0, 0.0]).expect("foot")];
            round(&p, e, 1.0)
        }
        "lens" => {
            let b = common(&cyl([0.0; 3], 10.0, 5.0, 0.0).expect("post"), &cyl([18.0, 0.0, 0.0], 10.0, 5.0, 0.0).expect("post")).expect("lens");
            let e = edges_where(&b, |p| (p[2] - 5.0).abs() < 1e-9).expect("top");
            round(&b, e, x)
        }
        other => panic!("no shape {other}"),
    };
    print!("{} {x:e}: operation {:.3} s", a[0], t.elapsed().as_secs_f64());
    let b = match b { Ok(b) => b, Err(e) => { println!(", refused {e:?}"); return } };
    if std::env::var_os("DUMP").is_some() {
        println!();
        for v in b.vertices() { println!("  {:?} {:?} +- {:?}", v.id(), v.point(), v.accuracy()); }
        for e in b.edges() { println!("  {:?} ends {:?} fins {} {:?}", e.id(), e.ends(), e.fins().len(), e.shape()); }
        for f in b.faces() { println!("  {:?} loops {:?} {:?}", f.id(), f.loops().map(|l| l.uses().map(|u| u.edge()).collect::<Vec<_>>()).collect::<Vec<_>>(), f.surface()); }
    }
    let t = Instant::now();
    let f = with(|cx| check(&b, cx, Scope::Full)).expect("check");
    print!(", check {:.3} s ({} findings, {} undecided)", t.elapsed().as_secs_f64(), f.list.len(), f.undecided.len());
    if !f.list.is_empty() { print!(" {:?}", f.list); }
    if !f.undecided.is_empty() { print!(" undecided {:?}", f.undecided); }
    use std::io::Write;
    std::io::stdout().flush().expect("stdout");
    let chord = a.get(2).map_or_else(|| (b.span() * 2e-4).max(2e-5), |c| c.parse().expect("a chord"));
    let t = Instant::now();
    match tessellate(&b, &TessSpec::new(mm(chord), b.resolution()).expect("spec"), &mut Budget::unlimited(), &Stop::new()) {
        Ok(m) => println!(", mesh at chord {chord:e} {:.3} s, {} triangles", t.elapsed().as_secs_f64(), m.triangles.len()),
        Err(e) => println!(", mesh refused {e:?}"),
    }
}
