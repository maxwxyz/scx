// Written for solidcorex. Apache-2.0.
//! Values of what is not all there ([`scx_step::validation::compare`]): a part whose shape has
//! something that did not read, or that a limit left out, and an assembly whose uses are not all
//! in the product tree. What is there is not the total the file states, so neither a match nor a
//! difference says anything: the value is not checked, with the reason.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::fmt::Write as _;

use scx_step::validation::{Kind, On, Outcome, Report, Value};
use scx_step::write::{Body, Child, Part, WriteOptions};

mod validation_files;

use validation_files::{at, block, file, open};

/// The outcome for the value of `kind` of `on` that the file states.
#[track_caller]
fn outcome(report: &Report, on: On, kind: Kind) -> Outcome {
    let of: Vec<Outcome> = report
        .answers
        .iter()
        .filter(|a| a.on == on && a.kind == kind)
        .map(|a| a.outcome)
        .collect();
    let [only] = of[..] else {
        panic!("{on:?} {kind:?}: {report:#?}")
    };
    only
}

/// `text` with `entities` at its end.
fn and(text: &str, entities: &str) -> String {
    let end = text.rfind("ENDSEC;").unwrap();
    format!("{}{entities}{}", &text[..end], &text[end..])
}

/// The number of the entity that `text` has once and whose text starts with `start`.
#[track_caller]
fn id(text: &str, start: &str) -> u64 {
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(start)).collect();
    let [line] = lines[..] else {
        panic!("{start}: {lines:?}")
    };
    line[1..line.find('=').unwrap()].parse().unwrap()
}

/// `text` with item #`item` in the list of the one representation that has the solid.
fn listing(text: &str, item: u64) -> String {
    let solid = format!("#{}", id(text, "=MANIFOLD_SOLID_BREP("));
    let line = text
        .lines()
        .find(|l| l.contains("SHAPE_REPRESENTATION(") && l.contains(&solid))
        .unwrap();
    let more = line.replacen("),", &format!(",#{item}),"), 1);
    assert_ne!(line, more);
    text.replace(line, &more)
}

/// A file of the part 'block', 10 x 20 x 30 mm, with the values the writer states of it.
fn one() -> String {
    let body = block([10.0, 20.0, 30.0]);
    let part = Part {
        name: "block",
        bodies: vec![Body::new("block", &body)],
        ..Part::default()
    };
    file(&[part], &WriteOptions::default())
}

/// The values the writer states of a part with a solid.
const OF_A_SOLID: [Kind; 4] = [Kind::Volume, Kind::Area, Kind::Centre, Kind::BoundingBox];

/// A mapped item whose target is a point does not read, so its copy of the block is missing:
/// whether the file states the volume of one block or of two, the one that is there is not all.
#[test]
fn a_part_that_lacks_a_copy_has_its_values_unchecked() {
    let text = one();
    let report = open(&text).compare();
    assert_eq!(report.outcome(), Outcome::Matches, "{report:#?}");
    let part = On::Part(id(&text, "=PRODUCT_DEFINITION("));
    let solid = id(&text, "=MANIFOLD_SOLID_BREP(");
    let context = id(&text, "GEOMETRIC_REPRESENTATION_CONTEXT");
    let lacking = and(
        &listing(&text, 9000),
        &format!(
            "#9000=MAPPED_ITEM('',#9001,#9004);\n#9001=REPRESENTATION_MAP(#9002,#9003);\n\
             #9002=AXIS2_PLACEMENT_3D('',#9004,$,$);\n\
             #9003=SHAPE_REPRESENTATION('',(#{solid}),#{context});\n\
             #9004=CARTESIAN_POINT('',(0.,0.,0.));\n"
        ),
    );
    let twice = lacking.replacen("VOLUME_MEASURE(6000.", "VOLUME_MEASURE(12000.", 1);
    for text in [&lacking, &twice] {
        let report = open(text).compare();
        for kind in OF_A_SOLID {
            let outcome = outcome(&report, part, kind);
            assert!(
                matches!(outcome, Outcome::NotChecked { .. }),
                "{kind:?} {outcome:?}"
            );
        }
    }
}

/// The start of a file of assemblies with no geometry; #5 is a context in millimetres.
const START: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
    FILE_NAME('t','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n\
    #1=( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );\n\
    #5=( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#1)) REPRESENTATION_CONTEXT('','3D') );\n\
    #6=AXIS2_PLACEMENT_3D('',#7,$,$);\n#7=CARTESIAN_POINT('',(0.,0.,0.));\n";

/// The definition of part `k`, which has no geometry.
const fn definition(k: u64) -> u64 {
    1000 * (k + 1)
}

/// Part `k`, which places the parts `children`, each at the origin, and states `stated` children.
fn assembly(k: u64, children: &[u64], stated: Option<usize>) -> String {
    let d = definition(k);
    let mut out = format!(
        "#{}=PRODUCT('p{k}','p{k}','',());\n#{}=PRODUCT_DEFINITION_FORMATION('','',#{});\n\
         #{d}=PRODUCT_DEFINITION('design','',#{},$);\n#{}=PRODUCT_DEFINITION_SHAPE('','',#{d});\n\
         #{}=SHAPE_REPRESENTATION('',(#6),#5);\n#{}=SHAPE_DEFINITION_REPRESENTATION(#{},#{});\n",
        d + 1,
        d + 2,
        d + 1,
        d + 2,
        d + 3,
        d + 4,
        d + 5,
        d + 3,
        d + 4,
    );
    for (n, &child) in (d + 100..).step_by(10).zip(children) {
        let c = definition(child);
        writeln!(
            out,
            "#{n}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('{n}','','',#{d},#{c},$);\n\
             #{}=PRODUCT_DEFINITION_SHAPE('','',#{n});\n\
             #{}=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{},#{});\n\
             #{}=( REPRESENTATION_RELATIONSHIP('','',#{},#{}) REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{}) SHAPE_REPRESENTATION_RELATIONSHIP() );\n\
             #{}=ITEM_DEFINED_TRANSFORMATION('','',#6,#6);",
            n + 1,
            n + 2,
            n + 3,
            n + 1,
            n + 3,
            c + 4,
            d + 4,
            n + 4,
            n + 4,
        )
        .unwrap();
    }
    if let Some(stated) = stated {
        writeln!(
            out,
            "#{}=PROPERTY_DEFINITION('assembly validation property','',#{d});\n\
             #{}=REPRESENTATION('number of children',(#{}),#5);\n\
             #{}=INTEGER_REPRESENTATION_ITEM('number of children',{stated}.);\n\
             #{}=PROPERTY_DEFINITION_REPRESENTATION(#{},#{});",
            d + 10,
            d + 11,
            d + 12,
            d + 12,
            d + 13,
            d + 10,
            d + 11,
        )
        .unwrap();
    }
    out
}

/// The outcomes for the number of children of the parts `of`, in the file of `parts`.
fn children<const N: usize>(parts: &[String], of: [u64; N]) -> [Outcome; N] {
    let text = format!("{START}{}ENDSEC;\nEND-ISO-10303-21;\n", parts.concat());
    let report = open(&text).compare();
    of.map(|k| outcome(&report, On::Part(definition(k)), Kind::Children))
}

const fn differs(stated: u64, found: u64) -> Outcome {
    Outcome::Differs {
        stated: Value::Count(stated),
        found: Value::Count(found),
    }
}

/// Part 0 places part 1, which places part 2 and part 3, which places part 1 again and part 2.
/// That use of part 1 in itself is not in the tree, so part 3 has one child there and two in the
/// file. Part 1 has both of its own there, and not the three the file states.
#[test]
fn an_assembly_with_a_use_in_itself_has_its_children_unchecked() {
    let parts = [
        assembly(0, &[1], Some(1)),
        assembly(1, &[2, 3], Some(3)),
        assembly(2, &[], None),
        assembly(3, &[1, 2], Some(2)),
    ];
    let [top, whole, short] = children(&parts, [0, 1, 3]);
    assert_eq!((top, whole), (Outcome::Matches, differs(3, 2)));
    assert!(matches!(short, Outcome::NotChecked { .. }), "{short:?}");
}

/// Forty parts, each placed in the one before. The tree goes 32 below the first.
#[test]
fn an_assembly_with_uses_too_deep_has_its_children_unchecked() {
    let mut parts: Vec<String> = (0..39).map(|k| assembly(k, &[k + 1], Some(1))).collect();
    parts.push(assembly(39, &[], None));
    let [above, last, below] = children(&parts, [31, 32, 33]);
    assert_eq!(above, Outcome::Matches);
    assert!(matches!(last, Outcome::NotChecked { .. }), "{last:?}");
    assert!(matches!(below, Outcome::NotChecked { .. }), "{below:?}");
}

/// Part 0 places part 1 and part 18. Parts 1 to 17 each place the next twice, so that the tree
/// would have 2^18 instances: it ends at 100,000, before part 0's second child.
#[test]
fn an_assembly_the_tree_ends_in_has_its_children_unchecked() {
    let mut parts = vec![assembly(0, &[1, 18], Some(2))];
    parts.extend((1..18).map(|k| assembly(k, &[k + 1; 2], Some(2))));
    parts.push(assembly(18, &[], None));
    let [top, last] = children(&parts, [0, 17]);
    assert!(matches!(top, Outcome::NotChecked { .. }), "{top:?}");
    assert_eq!(last, Outcome::Matches);
}

/// The centre of what is placed is that of all of it: a row of two blocks, one of which is in an
/// assembly that is in itself.
#[test]
fn a_placed_assembly_with_a_use_in_itself_has_its_values_unchecked() {
    let body = block([10.0, 20.0, 30.0]);
    let child = |part, name| Child {
        part,
        placement: at([100.0, 0.0, 0.0]),
        name,
    };
    let parts = [
        Part {
            name: "block",
            bodies: vec![Body::new("block", &body)],
            ..Part::default()
        },
        Part {
            name: "inner",
            children: vec![child(0, "own")],
            ..Part::default()
        },
        Part {
            name: "outer",
            children: vec![child(1, "inner"), child(0, "lone")],
            ..Part::default()
        },
        Part {
            name: "top",
            children: vec![child(2, "outer")],
            ..Part::default()
        },
    ];
    let text = file(&parts, &WriteOptions::default());
    assert_eq!(open(&text).compare().outcome(), Outcome::Matches);
    // 'inner' places 'outer' too.
    let used = |name: &str| {
        let line = format!("=NEXT_ASSEMBLY_USAGE_OCCURRENCE('{name}");
        let line = text.lines().find(|l| l.contains(&line)).unwrap();
        let mut ids = line.split('#').skip(1).map(|t| {
            let digits = t.find(|c: char| !c.is_ascii_digit()).unwrap();
            t[..digits].parse::<u64>().unwrap()
        });
        [ids.next(), ids.next(), ids.next()].map(Option::unwrap)
    };
    let ([inner, outer_part, inner_part], [lone, ..], [own, ..]) =
        (used("inner"), used("lone"), used("own"));
    let text = and(
        &text,
        &format!(
            "#90000=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#{inner_part},#{outer_part},$);\n"
        ),
    );
    let report = open(&text).compare();
    for whole in [lone, own] {
        let outcome = outcome(&report, On::Occurrence(whole), Kind::Centre);
        assert_eq!(outcome, Outcome::Matches);
    }
    let short = outcome(&report, On::Occurrence(inner), Kind::Centre);
    assert!(matches!(short, Outcome::NotChecked { .. }), "{short:?}");
}
