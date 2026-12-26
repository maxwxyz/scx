// Written for solidcorex. Apache-2.0.
//! What a solid by construction is refused for: each with its name, and nothing else of the file
//! lost for it.

use scx_p21::P21Error;
use scx_step::{BuildError, SkipReason};

use super::*;

/// The placements a fault is written against, and a good block #100.
fn beside(record: &str) -> String {
    let good = "#100=BLOCK('good',#30,1.,2.,3.);";
    let records = format!("{}{good}\n#40={record};", PLAIN.records());
    part(Unit::Mm, "#40,#100", &records)
}

/// The fault of the one body skipped of `text`, the good one built all the same.
fn fault(text: &str) -> P21Error {
    let got = read(text);
    assert_eq!(got.built.len(), 1, "{:?}", got.unbuilt);
    assert_eq!(got.built[0].entity, 100);
    near(measure(&got.built[0].body).volume, 6.0, 6.0, "volume");
    assert!(got.unbuilt.is_empty(), "{:?}", got.unbuilt);
    // Skipped, so not unused as well.
    assert_eq!(unused(&got.read.report), []);
    let [skipped] = &got.read.skipped[..] else {
        panic!("{:?}", got.read.skipped);
    };
    assert_eq!(skipped.entity, 40);
    match &skipped.why {
        SkipReason::Malformed(e) => (**e).clone(),
        why => panic!("{why:?}"),
    }
}

/// Sizes that are zero, negative, not finite or against one another, by the name of the fault.
#[test]
fn a_size_that_is_none() {
    for (record, name) in [
        ("BLOCK('',#30,0.,20.,30.)", "solid_size"),
        ("BLOCK('',#30,10.,-20.,30.)", "solid_size"),
        ("BLOCK('',#30,10.,20.,1.E400)", "bad_param"),
        ("BLOCK('',#30,10.,20.,$)", "bad_param"),
        ("BLOCK('',#30,10.,20.)", "bad_param"),
        ("RIGHT_CIRCULAR_CYLINDER('',#31,0.,5.)", "solid_size"),
        ("RIGHT_CIRCULAR_CYLINDER('',#31,20.,-5.)", "solid_size"),
        ("RIGHT_CIRCULAR_CONE('',#31,0.,5.,0.5)", "solid_size"),
        ("RIGHT_CIRCULAR_CONE('',#31,20.,-5.,0.5)", "solid_cone"),
        ("RIGHT_CIRCULAR_CONE('',#31,20.,5.,-0.5)", "solid_cone"),
        ("RIGHT_CIRCULAR_CONE('',#31,20.,5.,1.6)", "solid_cone"),
        ("RIGHT_CIRCULAR_CONE('',#31,20.,0.,0.)", "solid_cone"),
        ("SPHERE('',0.,#32)", "solid_size"),
        ("SPHERE('',-1.E400,#32)", "bad_param"),
        ("TORUS('',#31,2.,10.)", "solid_torus"),
        ("TORUS('',#31,2.,2.)", "solid_torus"),
        ("TORUS('',#31,-10.,2.)", "solid_size"),
        ("RIGHT_ANGULAR_WEDGE('',#30,10.,20.,30.,10.)", "solid_wedge"),
        ("RIGHT_ANGULAR_WEDGE('',#30,10.,20.,30.,-1.)", "solid_wedge"),
        ("RIGHT_ANGULAR_WEDGE('',#30,10.,20.,0.,4.)", "solid_size"),
    ] {
        assert_eq!(fault(&beside(record)).name(), name, "{record}");
    }
}

/// Placements that are none: left out, not in the file, of another kind, the solid itself, one of
/// no direction, and one whose two directions are one.
#[test]
fn a_placement_that_is_none() {
    for (record, name) in [
        ("BLOCK('',$,10.,20.,30.)", "bad_param"),
        ("BLOCK('',#999,10.,20.,30.)", "missing"),
        ("BLOCK('',#31,10.,20.,30.)", "wrong_type"),
        ("BLOCK('',#40,10.,20.,30.)", "wrong_type"),
        ("SPHERE('',5.,#40)", "wrong_type"),
        ("TORUS('',#30,10.,2.)", "wrong_type"),
        (
            "TORUS('',#41,10.,2.);\n#41=AXIS1_PLACEMENT('',#32,#42);\n#42=DIRECTION('',(0.,0.,0.))",
            "zero_direction",
        ),
        (
            "BLOCK('',#41,1.,1.,1.);\n#41=AXIS2_PLACEMENT_3D('',#32,#33,#33)",
            "solid_placement",
        ),
        (
            "TORUS('',#41,10.,2.);\n#41=AXIS1_PLACEMENT('',#41,#33)",
            "wrong_type",
        ),
    ] {
        assert_eq!(fault(&beside(record)).name(), name, "{record}");
    }
}

/// A size within the document's resolution is a number like any other, and no body: the build
/// says so of it alone.
#[test]
fn a_size_too_small_for_a_body() {
    let got = read(&beside("BLOCK('',#30,10.,20.,1.E-7)"));
    assert_eq!(got.built.len(), 1);
    assert!(got.read.skipped.is_empty());
    let [unbuilt] = &got.unbuilt[..] else {
        panic!("{:?}", got.unbuilt);
    };
    assert_eq!(unbuilt.entity, 40);
    assert!(matches!(unbuilt.why, BuildError::Solid { entity: 40, .. }));
    assert_eq!(unbuilt.why.name(), "size");
}

/// Every way to build a file's bodies gives the same solid, and the same refusal.
#[test]
fn no_option_makes_another_of_it() {
    let ex = exchange(&beside("BLOCK('',#30,10.,20.,1.E-7)"));
    let options = [
        ReadOptions::default().closing_gaps(),
        ReadOptions::default().healing(),
        ReadOptions::default().keeping_refused_as_surfaces(),
    ];
    for opts in options {
        let got = run(|cx| import(&ex, &opts, cx)).unwrap();
        assert_eq!(got.built.len(), 1);
        assert_eq!(got.built[0].body.faces().count(), 6);
        assert_eq!(got.unbuilt.len(), 1);
        assert_eq!(got.unbuilt[0].why.name(), "size");
    }
}

/// Without units such a solid is skipped, and the file is read all the same, as it was when the
/// solid was read by nobody.
#[test]
fn a_solid_without_units_refuses_no_file() {
    let text = beside("BLOCK('',#30,10.,20.,30.)");
    let text = text.replace("GLOBAL_UNIT_ASSIGNED_CONTEXT((#10,#11,#12))", "");
    let got = read(&text);
    assert!(got.built.is_empty());
    let skipped: Vec<u64> = got.read.skipped.iter().map(|s| s.entity).collect();
    assert_eq!(skipped, [40, 100]);
}
