// Written for solidcorex. Apache-2.0.
//! Rigid copies of Boolean differences with a trim close to a pole or a rim (#825).
#![allow(clippy::unwrap_used)]

use core::f64::consts::PI;

use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Proofs, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_check::{Scope, check};
use scx_make::{block, cone, cylinder, sphere};
use scx_mass::{Mass, MassSpec, Placement, RelAccuracy, mass};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

fn up(x: f64, y: f64, z: f64) -> Frame {
    Frame::new(Point3::new(x, y, z), Vec3::Z, Vec3::X).unwrap()
}

fn cut(a: &Brep, b: &Brep, doc: &Document) -> Brep {
    boolean(a, b, BooleanOp::Subtract, &mut PlainCx::new().cx(doc))
        .unwrap()
        .body
}

fn measure(b: &Brep, spec: &MassSpec) -> (Mass, u64) {
    let mut budget = Budget::new(1 << 30);
    let m = mass(b, spec, &mut Scratch::new(), &mut budget, &Stop::new()).unwrap();
    (m, budget.used())
}

fn motions() -> [Affine; 3] {
    let x = Vec3::new(0.6, 0.8, 0.0);
    let y = Vec3::new(-0.224, 0.168, 0.96);
    let z = Vec3::new(0.768, -0.576, 0.28);
    let far = Point3::new(1e5, -2e5, 5e4);
    [
        Affine::from_axes(Vec3::X, Vec3::Y, Vec3::Z, far),
        Affine::from_axes(x, y, z, Point3::ORIGIN),
        Affine::from_axes(x, y, z, far),
    ]
}

fn moved(b: &Brep, a: &Affine, doc: &Document) -> Brep {
    let mut draft = b.edit();
    draft.transform(a, doc).unwrap();
    draft.finish(doc).unwrap().0
}

fn copies(b: &Brep, doc: &Document, exact: f64) {
    let acc = RelAccuracy::new(1e-9).unwrap();
    let spec = MassSpec::new(acc);
    let (own, work) = measure(b, &spec);
    let settings = Settings::new()
        .with_budget(1 << 30)
        .with_proofs(Proofs::Sample);
    let mut failures = Vec::new();
    for a in motions() {
        let copy = moved(b, &a, doc);
        let (m, used) = measure(&copy, &spec);
        let at = Placement::between(b, &copy, &a).unwrap();
        let kept = own.placed(&at, acc);
        let mut scratch = Scratch::new();
        let stop = Stop::new();
        let mut cx = Cx::new(doc, &settings, &mut scratch, &stop, &NoTrace);
        let full = check(&copy, &mut cx, Scope::Full).unwrap();
        let good = m.volume > 0.0
            && (m.volume - own.volume).abs() <= own.error.volume
            && (m.volume - exact).abs() <= m.error.volume
            && m.error.volume <= 2.0 * own.error.volume
            && kept.is_some_and(|p| p.volume == own.volume)
            && full.is_clean();
        if !good {
            failures.push(format!(
                "{at:?} kept={} work={used} V={} +/- {} {:?} {:?}",
                kept.is_some(),
                m.volume,
                m.error.volume,
                full.list,
                full.undecided
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "expected {exact}, source {own:?} work={work}, faces {:?}, edges {:?}\n{}",
        b.faces().map(|f| f.surface()).collect::<Vec<_>>(),
        b.edges().map(|e| (e.id(), e.shape())).collect::<Vec<_>>(),
        failures.join("\n")
    );
}

#[test]
fn the_ring_left_at_the_base_of_a_cone() {
    let doc = Document::default();
    let mut kit = PlainCx::new();
    let mut cx = kit.cx(&doc);
    for k in [1000.0, 1.0] {
        let (r, h) = (30.0 * k, 40.0 * k);
        let bore = r - 2e-5;
        let outer = cone(&up(0.0, 0.0, 0.0), [mm(r), mm(0.0)], mm(h), &mut cx).unwrap();
        let tool = cylinder(&up(0.0, 0.0, -0.25 * h), mm(bore), mm(1.5 * h), &mut cx).unwrap();
        // Integrate 2 pi x h (1 - x/r) from the stored bore radius to r.
        let g = r - bore;
        let exact = PI * h * g * g * (1.0 - 2.0 * g / (3.0 * r));
        copies(&cut(&outer.body, &tool.body, &doc), &doc, exact);
    }
}

#[test]
fn the_notch_beside_a_pole() {
    let doc = Document::default();
    let mut kit = PlainCx::new();
    let mut cx = kit.cx(&doc);
    for r in [1e4, 10.0] {
        let ball = sphere(&up(0.0, 0.0, 0.0), mm(r), &mut cx).unwrap();
        for g in [2e-5, -2e-5] {
            let at = up(0.0, g, -2.0 * r);
            let sizes = [2.0 * r, 2.0 * r - g, 4.0 * r].map(mm);
            let tool = block(&at, sizes, &mut cx).unwrap();
            // Three quarters of the ball plus the signed integral of half-discs.
            let exact = PI * (r * r * r + 0.5 * g * (r * r - g * g / 3.0));
            copies(&cut(&ball.body, &tool.body, &doc), &doc, exact);
        }
    }
}
