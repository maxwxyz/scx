// Written for solidcorex. Apache-2.0.
//! The pin's #34114 (tangency-labs/solidcraft#33520): a union with a body of two solid regions
//! keeps the material of both. A block of 20 holds a block of 5 as a region of its own (the
//! cellular merge's cells: two solid regions, volume 8000, the inner block's faces with material
//! on both sides). United with a cylinder of radius 5 about (14, 14) running through the block's
//! height and 1 past each end, the volume is `20^3 + 2 * 25 pi`: the inner block lies clear of
//! the cylinder (its corner nearest the axis is 4 sqrt 2 = 5.66 away) and changes nothing. The
//! pin made the inner block's region a void, 125 short.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use core::f64::consts::PI;

use scx_boolean::{BooleanOp, boolean, merge};
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_check::{Class, Scope};
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_testkit::bodies::made::{block, cylinder};

fn at(o: [f64; 3]) -> Frame {
    Frame::new(Point3::new(o[0], o[1], o[2]), Vec3::Z, Vec3::X).unwrap()
}

fn vol(b: &Brep) -> f64 {
    volume(
        b,
        RelAccuracy::new(1e-10).unwrap(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

fn solid_regions(b: &Brep) -> usize {
    b.regions().filter(|r| !r.is_outside()).count()
}

#[test]
#[ignore = "PF6526: the union joins the untouched inner region to the block (the volume is right)"]
fn a_union_with_a_body_of_two_solid_regions_keeps_both() {
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let mm = Length::from_mm;
    let outer = block(&at([0.0; 3]), [20.0; 3].map(mm), &doc).unwrap().body;
    let inner = block(&at([5.0; 3]), [5.0; 3].map(mm), &doc).unwrap().body;
    let two = merge(&[&outer, &inner], &mut cx)
        .unwrap()
        .cells(&mut cx)
        .unwrap()
        .done
        .body;
    assert_eq!(solid_regions(&two), 2);
    assert!((vol(&two) - 8000.0).abs() <= 1e-9 * 8000.0);
    let rod = cylinder(&at([14.0, 14.0, -1.0]), mm(5.0), mm(22.0), &doc)
        .unwrap()
        .body;
    let want = 8000.0 + 50.0 * PI;
    for (first, second) in [(&two, &rod), (&rod, &two)] {
        let got = boolean(first, second, BooleanOp::Union, &mut cx)
            .unwrap_or_else(|e| panic!("{}", e.name()))
            .body;
        let v = vol(&got);
        assert!((v - want).abs() <= 1e-8 * want, "volume {v}, want {want}");
        assert_eq!(solid_regions(&got), 2, "the inner block stays a region");
        // mixed: the inner block's faces have material on both sides
        let report = scx_check::check(&got, &mut cx, Scope::Full).unwrap();
        assert!(
            report.is_clean() && report.class == Class::Mixed,
            "{report:?}"
        );
    }
}
