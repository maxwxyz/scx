// Written for solidcorex. Apache-2.0.
//! The assembly usages that are more than one part in one place, on the files of scx#560: a higher
//! usage, which names a placement two others make, and a usage with a quantity. Each file is a
//! block of 10 x 20 x 5 mm with a corner at its origin, in an assembly.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use scx_num::math::Affine;
use scx_num::vector3d::Vec3;
use scx_p21::parse;
use scx_p21::product::UsageQuantity;
use scx_step::validation::unit_name;
use scx_step::{ImportWarning, Imported, ReadOptions, read};

const DOCUMENTS: &str = include_str!("data/usage_root_with_documents.step");
const HIGHER: &str = include_str!("data/usage_specified_higher.step");
const QUANTIFIED: &str = include_str!("data/usage_quantified.step");

fn read_text(text: &str) -> Imported {
    read(&parse(text).unwrap().exchange, &ReadOptions::default()).unwrap()
}

/// `text` with `from`, which it has once, replaced by `to`.
fn replaced(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replace(from, to)
}

/// The tree, one entry an instance: the part's name, the instance it is in, the name of the usage
/// that places it and where its origin is.
fn tree(got: &Imported) -> Vec<(&str, Option<usize>, &str, Affine)> {
    let part = |i: usize| got.products.parts[i].name.as_str();
    got.products
        .instances
        .iter()
        .map(|i| {
            let by = i.by.as_ref().map_or("", |by| by.name.as_str());
            (part(i.part), i.parent, by, *i.world.placed().unwrap())
        })
        .collect()
}

fn shifted(x: f64, z: f64) -> Affine {
    Affine::translation(Vec3::new(x, 0.0, z))
}

/// Top has Sub 100 mm up, and Sub the plate at x = 50 mm. The higher usage names that plate from
/// Top: it adds none, and says nothing that is not read.
#[test]
fn a_higher_usage_adds_no_part() {
    let got = read_text(HIGHER);
    let is = [
        ("Top", None, "", Affine::IDENTITY),
        ("Sub", Some(0), "Sub:1", shifted(0.0, 100.0)),
        ("Plate", Some(1), "Plate:1", shifted(50.0, 100.0)),
    ];
    assert_eq!(tree(&got), is);
    assert_eq!(got.products.placed.len(), 1);
    assert_eq!(got.report.warnings, []);
    // The next usage is the one of Sub in Top: no path to the plate.
    let broken = read_text(&replaced(HIGHER, "$,#197,#206)", "$,#197,#197)"));
    assert_eq!(tree(&broken), is);
    let [ImportWarning::RecordLeftOut(e)] = &broken.report.warnings[..] else {
        panic!("{:?}", broken.report.warnings)
    };
    assert_eq!(
        e.one_line().to_string(),
        "STEP input refused: #211: parameter 4: expected the component of its next usage"
    );
}

/// Four screws at x = 50 mm: one instance there, of the quantity 4, below the assembly.
#[test]
fn a_usage_of_four_screws_is_one_place_of_four() {
    let ex = parse(QUANTIFIED).unwrap().exchange;
    let got = read(&ex, &ReadOptions::default()).unwrap();
    assert_eq!(
        tree(&got),
        [
            ("Assembly", None, "", Affine::IDENTITY),
            ("Screw", Some(0), "Screw:1", shifted(50.0, 0.0)),
        ]
    );
    let quantity = |got: &Imported| got.products.instances[1].by.as_ref().unwrap().quantity;
    let four = UsageQuantity {
        value: 4.0,
        count: true,
        unit: Some(183),
    };
    assert_eq!(quantity(&got), Some(four));
    assert_eq!(unit_name(&ex, 183), Some("each"));
    assert_eq!(got.products.placed.len(), 1);
    assert_eq!(got.report.warnings, []);
    // Half a unit of a count is odd, and the file's to say; none is no quantity.
    let half = read_text(&replaced(QUANTIFIED, "(4.)", "(0.5)"));
    assert_eq!(quantity(&half).map(|q| q.value), Some(0.5));
    let none = read_text(&replaced(QUANTIFIED, "(4.)", "(0.)"));
    assert_eq!(tree(&none), tree(&got));
    assert_eq!(quantity(&none), None);
    assert!(matches!(
        none.report.warnings[..],
        [ImportWarning::RecordLeftOut(_)]
    ));
}

/// An assembly that is a `PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS` has its two plates.
#[test]
fn an_assembly_with_documents_has_its_parts() {
    let got = read_text(DOCUMENTS);
    assert_eq!(
        tree(&got),
        [
            ("Assembly", None, "", Affine::IDENTITY),
            ("Plate", Some(0), "Plate:1", Affine::IDENTITY),
            ("Plate", Some(0), "Plate:2", shifted(50.0, 0.0)),
        ]
    );
    for by in got.products.instances.iter().filter_map(|i| i.by.as_ref()) {
        assert_eq!(by.quantity, None);
    }
}

/// A usage that places nothing yet is reported as not used, written as one type or as several, and
/// its part stands by itself.
#[test]
fn a_promissory_usage_is_reported() {
    let usage = "#189=(ASSEMBLY_COMPONENT_USAGE($)NEXT_ASSEMBLY_USAGE_OCCURRENCE()\
                 PRODUCT_DEFINITION_RELATIONSHIP('Screw:1','Screw:1','',#12,#23)\
                 PRODUCT_DEFINITION_USAGE()QUANTIFIED_ASSEMBLY_COMPONENT_USAGE(#184))";
    for promissory in [
        "#189=PROMISSORY_USAGE_OCCURRENCE('Screw:1','Screw:1','',#12,#23,$)",
        "#189=(ASSEMBLY_COMPONENT_USAGE($)\
         PRODUCT_DEFINITION_RELATIONSHIP('Screw:1','Screw:1','',#12,#23)\
         PRODUCT_DEFINITION_USAGE()PROMISSORY_USAGE_OCCURRENCE())",
    ] {
        let got = read_text(&replaced(QUANTIFIED, usage, promissory));
        let names: Vec<&str> = tree(&got).iter().map(|t| t.0).collect();
        assert_eq!(names, ["Assembly", "Screw"]);
        let one = |w: &ImportWarning| {
            matches!(
                w,
                ImportWarning::Unused {
                    count: 1,
                    first: 189,
                    ..
                }
            )
        };
        let warnings = &got.report.warnings;
        assert!(warnings.len() == 1 && one(&warnings[0]), "{warnings:?}");
    }
}
