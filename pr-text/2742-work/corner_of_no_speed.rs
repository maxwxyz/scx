#![allow(warnings, clippy::all)]
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::Document;
use scx_check::Scope;
use scx_make::nurbs_sheet;
use scx_mass::{RelAccuracy, area};
use scx_num::budget::{Budget, Stop};
use scx_nurbs::KnotVector;
use scx_nurbs_surface::{Net, NurbsSurface};
use scx_stitch::{Want, gather, stitch};
fn with_cx<T>(f: impl FnOnce(&mut Cx<'_>) -> T) -> T {
    let d = Document::default();
    let (settings, mut scratch, stop) = (Settings::default(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&d, &settings, &mut scratch, &stop, &NoTrace);
    f(&mut cx)
}
fn main() {
    let t = 5f64.to_radians().tan();
    let col = |x: f64, l: f64, s: f64| [[x, 0.0, 10.0], [x, -7.0 * l, 10.0 - 7.0 * l * s], [x, -13.0, 3.0], [x, -20.0, 0.0]];
    let surf = |a: [[f64; 3]; 4], b: [[f64; 3]; 4]| {
        let mut net = vec![];
        for i in 0..4 { net.push(a[i]); net.push(b[i]); }
        NurbsSurface::new(KnotVector::new(3, vec![0., 0., 0., 0., 1., 1., 1., 1.]).unwrap(), KnotVector::new(1, vec![0., 0., 1., 1.]).unwrap(), Net::new(4, 2, net).unwrap(), None).unwrap()
    };
    for l in [1.0, 1e-3, 0.0] {
        let a = surf(col(0.0, 1.0, 0.0), col(20.0, l, 0.0));
        let b = surf(col(20.0, l, 0.0), col(40.0, 1.0, t));
        let r = with_cx(|cx| {
            let sa = nurbs_sheet(a, None, cx).map_err(|e| format!("{e:?}"))?;
            let sb = nurbs_sheet(b, None, cx).map_err(|e| format!("{e:?}"))?;
            for (n, s) in [("a", &sa), ("b", &sb)] {
                let c = scx_check::check(&s.body, cx, Scope::Full).map_err(|e| format!("check {e:?}"));
                println!("l {l} {n}: check {}", match c { Ok(c) => format!("clean {} {:?}", c.is_clean(), c).chars().take(400).collect::<String>(), Err(e) => e });
                println!("   area {:?}", area(&s.body, RelAccuracy::new(1e-8).unwrap(), &mut Scratch::new(), &mut Budget::unlimited(), &Stop::new()).map(|a| a.value));
            }
            let g = gather(&[&sa.body, &sb.body], cx).map_err(|e| format!("gather {e:?}"))?;
            let s = stitch(&[&sa.body, &sb.body], Want::Sheets, cx).map_err(|e| format!("stitch {e:?}"))?;
            let b = s.done.body;
            let c = scx_check::check(&b, cx, Scope::Full).map_err(|e| format!("check {e:?}"))?;
            println!("   sewn faces {} edges {} vertices {} clean {}", b.faces().count(), b.edges().count(), b.vertices().count(), c.is_clean());
            for e in b.edges() { if let scx_brep::EdgeShape::Curve { curve, interval } = e.shape() { println!("   edge {:?} {:?} {}", e.id(), interval, format!("{curve:?}").chars().take(330).collect::<String>()); } }
            Ok::<_, String>(())
        });
        if let Err(e) = r { println!("l {l}: {e}"); }
    }
}
