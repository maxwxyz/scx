// Written for solidcorex (scx#561). Apache-2.0.
//! The unused records of a file as nets with anchors (`scx_step::nets`). The truths are the
//! records each test writes; the face and the edge are those of the block's own file.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;

use scx_brep::Document;
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_num::budget::Stop;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::protocol::Ap242Edition;
use scx_p21::{Exchange, parse, write};
use scx_step::nets::{self, Anchor, Limit, Limits, Net, Nets, PartRecord, UseRecord};
use scx_step::pmi::FileItem;
use scx_step::write::{Body, WriteOptions, write_bodies};
use scx_step::{ImportWarning, ReadOptions, read};

/// A block's file as the crate writes it.
fn block() -> String {
    let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
    let mut scratch = Scratch::default();
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let at = Frame::new(
        Point3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 0.0),
    )
    .unwrap();
    let block = scx_make::block(&at, [40.0, 24.0, 10.0].map(Length::from_mm), &mut cx)
        .unwrap()
        .body;
    let bodies = [Body::new("part", &block)];
    let written = write_bodies("part", &bodies, &WriteOptions::default(), &mut cx).unwrap();
    written.into_parts().0.text
}

fn exchange(text: &str) -> Exchange {
    parse(text).unwrap().exchange
}

/// The ids of the records of `ex` of one kind.
fn ids(ex: &Exchange, kind: &str) -> Vec<u64> {
    let all = ex.instances().filter(|(_, e)| e.has(kind));
    all.map(|(id, _)| id).collect()
}

/// A block's file with records beside it. In these, `@face`, `@other` (another face), `@edge`,
/// `@body`, `@rep`, `@shape`, `@definition`, `@product` and `@context` are the block's.
fn beside(records: &str) -> Exchange {
    let text = block();
    let ex = exchange(&text);
    let mut records = records.to_owned();
    for (name, kind, at) in [
        ("@face", "ADVANCED_FACE", 0),
        ("@other", "ADVANCED_FACE", 1),
        ("@edge", "EDGE_CURVE", 0),
        ("@body", "MANIFOLD_SOLID_BREP", 0),
        ("@rep", "ADVANCED_BREP_SHAPE_REPRESENTATION", 0),
        ("@shape", "PRODUCT_DEFINITION_SHAPE", 0),
        ("@definition", "PRODUCT_DEFINITION", 0),
        ("@product", "PRODUCT", 0),
        ("@context", "GEOMETRIC_REPRESENTATION_CONTEXT", 0),
    ] {
        records = records.replace(name, &format!("#{}", ids(&ex, kind)[at]));
    }
    let (data, end) = text.rsplit_once("ENDSEC;").unwrap();
    exchange(&format!("{data}{records}\nENDSEC;{end}"))
}

/// The nets of `ex`, which hold what the report counts and nothing twice.
fn nets(ex: &Exchange) -> Nets {
    let nets = nets::read(ex, &ReadOptions::default(), &Limits::default()).unwrap();
    consistent(ex, &nets);
    assert!(nets.left_out.is_empty());
    let reported = read(ex, &ReadOptions::default()).unwrap().report;
    let reported = reported.warnings.iter().filter_map(|w| match w {
        ImportWarning::Unused { what, .. } => Some(what.as_str()),
        _ => None,
    });
    let what = nets.nets.iter().flat_map(|n| &n.what).map(String::as_str);
    assert_eq!(
        what.collect::<BTreeSet<_>>(),
        reported.collect::<BTreeSet<_>>()
    );
    nets
}

/// Each net has the records it lists, as the file has them, and every reference from one of them
/// ends in the net, at one of its anchors or at a record it says is missing.
fn consistent(ex: &Exchange, nets: &Nets) {
    let mut given = BTreeSet::new();
    for net in &nets.nets {
        assert!(net.records.contains(&net.root));
        for list in [&net.records, &net.anchors, &net.missing] {
            assert!(list.windows(2).all(|w| w[0] < w[1]));
        }
        let mut named = BTreeSet::new();
        for id in &net.records {
            let record = nets.records.get(*id).unwrap();
            assert_eq!(Some(record), ex.get(*id));
            named.extend(refs(&format!("{record:?}")));
        }
        let own: BTreeSet<u64> = net.records.iter().copied().collect();
        let ends: BTreeSet<u64> = net.anchors.iter().chain(&net.missing).copied().collect();
        assert!(own.is_disjoint(&ends));
        assert_eq!(
            named.difference(&own).copied().collect::<BTreeSet<_>>(),
            ends
        );
        assert!(net.anchors.iter().all(|a| nets.anchors.contains_key(a)));
        assert!(net.missing.iter().all(|a| ex.get(*a).is_none()));
        given.extend(own);
    }
    assert_eq!(given.len(), nets.records.len());
    for (record, lists) in &nets.listed {
        assert!(given.contains(record));
        assert!(lists.iter().all(|l| nets.anchors.contains_key(l)));
    }
    // A net is not within another.
    let roots: BTreeSet<u64> = nets.nets.iter().map(|n| n.root).collect();
    for net in &nets.nets {
        let within = net.records.iter().filter(|r| roots.contains(r));
        assert_eq!(within.collect::<Vec<_>>(), [&net.root]);
    }
}

/// The ids in the debug form of a record: `Ref(12)`.
fn refs(record: &str) -> Vec<u64> {
    let ids = record.split("Ref(").skip(1);
    ids.map(|r| r.split(')').next().unwrap().parse().unwrap())
        .collect()
}

fn roots(nets: &Nets) -> Vec<u64> {
    nets.nets.iter().map(|n| n.root).collect()
}

/// The faces, edges and vertices a net ends at.
fn items(nets: &Nets, net: &Net) -> Vec<FileItem> {
    let anchors = net.anchors.iter().map(|a| nets.anchors[a]);
    anchors
        .filter_map(|a| match a {
            Anchor::Item(item) => Some(item),
            _ => None,
        })
        .collect()
}

/// A requirement `#n0` on a face, with the records `#n1` to `#n3` that say so. The report counts
/// it by `#n1`, which holds the first.
fn requirement(n: u64, face: &str) -> String {
    format!(
        "#{n}0=REQUIREMENT_ASSIGNMENT('R{n}','flat within 0.1','','');
#{n}1=REQUIREMENT_ASSIGNED_OBJECT(#{n}0,(#{n}2));
#{n}2=SHAPE_ASPECT('','',@shape,.T.);
#{n}3=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{n}2,@rep,{face});
"
    )
}

/// The table of scx#561: a box with one requirement on one face is one net that ends at the face.
#[test]
fn a_requirement_on_a_face_is_one_net() {
    let ex = beside(&requirement(90001, "@face"));
    let nets = nets(&ex);
    assert_eq!(roots(&nets), [900_011]);
    let net = &nets.nets[0];
    assert_eq!(net.what, ["requirements and evidence"]);
    assert_eq!(net.records, [900_010, 900_011, 900_012, 900_013]);
    let face = ids(&ex, "ADVANCED_FACE")[0];
    assert_eq!(items(&nets, net), [FileItem::Face(face)]);
    // The aspect names the part's shape and the usage its representation, so these two are anchors
    // as well.
    let definition = ids(&ex, "PRODUCT_DEFINITION")[0];
    let shape = ids(&ex, "PRODUCT_DEFINITION_SHAPE")[0];
    let representation = ids(&ex, "ADVANCED_BREP_SHAPE_REPRESENTATION")[0];
    let part = |record| Anchor::Part { definition, record };
    assert_eq!(nets.anchors.len(), 3);
    assert_eq!(nets.anchors[&shape], part(PartRecord::Shape));
    assert_eq!(
        nets.anchors[&representation],
        part(PartRecord::Representation)
    );
    assert_eq!(net.edition, Some(Ap242Edition::First));
    assert!(net.missing.is_empty() && nets.listed.is_empty());
    let said = nets.to_string();
    assert!(
        said.contains("1 net(s)") && said.contains("neither interpreted"),
        "{said}"
    );
}

/// The table of scx#561: two requirements that share a person are two nets, and the person is
/// there once.
#[test]
fn what_two_nets_share_is_given_once() {
    let ex = beside(&format!(
        "{}{}#900031=PERSON('p','Doe','Jo',$,$,$);
#900032=ORGANIZATION('o','Works','');
#900033=PERSON_AND_ORGANIZATION(#900031,#900032);
#900034=PERSON_AND_ORGANIZATION_ROLE('creator');
#900035=APPLIED_PERSON_AND_ORGANIZATION_ASSIGNMENT(#900033,#900034,(#900010));
#900036=APPLIED_PERSON_AND_ORGANIZATION_ASSIGNMENT(#900033,#900034,(#900020));
#900037=PERSONAL_ADDRESS($,$,$,$,$,$,$,$,$,$,'jo','',(#900031),$);",
        requirement(90001, "@face"),
        requirement(90002, "@other"),
    ));
    let nets = nets(&ex);
    assert_eq!(roots(&nets), [900_011, 900_021]);
    let shared = [900_031, 900_032, 900_033, 900_034, 900_037];
    for (net, own) in nets.nets.iter().zip([
        [900_010, 900_011, 900_012, 900_013, 900_035],
        [900_020, 900_021, 900_022, 900_023, 900_036],
    ]) {
        let all: BTreeSet<u64> = own.into_iter().chain(shared).collect();
        assert_eq!(net.records, all.into_iter().collect::<Vec<_>>());
        assert_eq!(
            net.what,
            ["requirements and evidence", "administrative data"]
        );
    }
    let faces = &ids(&ex, "ADVANCED_FACE")[..2];
    assert_eq!(items(&nets, &nets.nets[0]), [FileItem::Face(faces[0])]);
    assert_eq!(items(&nets, &nets.nets[1]), [FileItem::Face(faces[1])]);
    assert_eq!(nets.records.len(), 15);
}

/// Two requirements on one shape aspect are two nets, and the aspect is in both.
#[test]
fn two_requirements_on_one_aspect_are_two_nets() {
    let ex = beside(&format!(
        "{}#900020=REQUIREMENT_ASSIGNMENT('R2','','','');
#900021=REQUIREMENT_ASSIGNED_OBJECT(#900020,(#900012));",
        requirement(90001, "@face"),
    ));
    let nets = nets(&ex);
    assert_eq!(roots(&nets), [900_011, 900_021]);
    assert_eq!(nets.nets[1].records, [900_012, 900_013, 900_020, 900_021]);
}

/// The table of scx#561: a record that refers to itself, and a loop of 1000.
#[test]
fn a_loop_is_one_net() {
    let nets_of = |records: &str| nets(&beside(records));
    let own = nets_of("#900001=REQUIREMENT_ASSIGNMENT(#900001,'','','');");
    assert_eq!(roots(&own), [900_001]);
    assert_eq!(own.nets[0].records, [900_001]);
    let ring: String = (0..1000)
        .map(|i| {
            let next = 900_000 + (i + 1) % 1000;
            format!(
                "#{}=REQUIREMENT_ASSIGNMENT(#{next},'','','');\n",
                900_000 + i
            )
        })
        .collect();
    let ring = nets_of(&ring);
    assert_eq!(roots(&ring), [900_000]);
    assert_eq!(ring.nets[0].records.len(), 1000);
    // What leads into the ring holds it, wherever the numbers stand.
    let led = nets_of(
        "#900001=REQUIREMENT_ASSIGNMENT(#900002,'','','');
#900002=REQUIREMENT_ASSIGNMENT(#900001,'','','');
#900003=REQUIREMENT_ASSIGNMENT(#900002,'','','');",
    );
    assert_eq!(roots(&led), [900_003]);
}

/// The table of scx#561: a file with 1,000,000 unused records. The nets given keep to the limits,
/// and with those left out they are all.
#[test]
fn a_million_unused_records_keep_to_the_limits() {
    let mut records = String::new();
    for i in 0..1_000_000 {
        records += &format!(
            "#{}=REQUIREMENT_ASSIGNMENT('R','','',@definition);\n",
            1_000_000 + i
        );
    }
    let ex = beside(&records);
    let of = |limits: Limits| {
        let nets = nets::read(&ex, &ReadOptions::default(), &limits).unwrap();
        assert_eq!(nets.nets.len() + nets.left_out.len(), 1_000_000);
        assert_eq!(nets.records.len(), nets.nets.len());
        let all = roots(&nets).into_iter();
        let all = all.chain(nets.left_out.iter().map(|l| l.root));
        assert!(all.eq(1_000_000..2_000_000));
        let over: Vec<Limit> = nets.left_out.iter().map(|l| l.over).collect();
        assert!(over.windows(2).all(|w| w[0] == w[1]));
        (nets.nets.len(), over.first().copied())
    };
    let limits = Limits::default();
    assert_eq!(of(limits), (100_000, Some(Limit::Nets)));
    let (nets, records) = (usize::MAX, 5000);
    assert_eq!(
        of(Limits {
            nets,
            records,
            ..limits
        }),
        (5000, Some(Limit::Records))
    );
    // Each has 22 bytes of name, 1 of text and 8 for the reference.
    let bytes = 31 * 7000 + 30;
    assert_eq!(
        of(Limits {
            nets,
            bytes,
            ..limits
        }),
        (7000, Some(Limit::Bytes))
    );
}

/// A net that does not fit is left out, and the next one that does is given.
#[test]
fn a_net_over_a_limit_does_not_end_the_others() {
    let mut records: String = (1..100)
        .map(|i| format!("#{}=PERSON('p',$,$,$,$,$);\n", 900_100 + i))
        .collect();
    let persons: Vec<_> = (1..100).map(|i| format!("#{}", 900_100 + i)).collect();
    records += &format!("#900100=PERSONAL_ADDRESS($,({}));\n", persons.join(","));
    records += "#900200=REQUIREMENT_ASSIGNMENT('R','','',@definition);";
    let limits = Limits {
        records: 50,
        ..Limits::default()
    };
    let nets = nets::read(&beside(&records), &ReadOptions::default(), &limits).unwrap();
    assert_eq!(roots(&nets), [900_200]);
    let left: Vec<_> = nets.left_out.iter().map(|l| (l.root, l.over)).collect();
    assert_eq!(left, [(900_100, Limit::Records)]);
}

/// The table of scx#561: a file that scx wrote has no nets.
#[test]
fn a_file_that_scx_wrote_has_none() {
    let nets = nets(&exchange(&block()));
    assert_eq!(nets, Nets::default());
    let plate = include_str!("data/plate_pmi.step");
    let nets = nets::read(
        &exchange(plate),
        &ReadOptions::default(),
        &Limits::default(),
    );
    assert_eq!(nets.unwrap(), Nets::default());
}

/// The records of the nets are an exchange: written and read again they are the same.
#[test]
fn the_records_can_be_written() {
    let ex = beside(&requirement(90001, "@face"));
    let nets = nets(&ex);
    assert_eq!(nets.records.header, ex.header);
    let text = write(&nets.records).unwrap();
    assert_eq!(exchange(&text), nets.records);
}

/// A document of a part, approved: the assignment is about the part and the root, the approval of
/// the document goes with it.
#[test]
fn a_document_on_a_part_is_one_net() {
    let ex = beside(
        "#900001=DOCUMENT('d','Spec','',#900002);
#900002=DOCUMENT_TYPE('specification');
#900003=APPLIED_DOCUMENT_REFERENCE(#900001,'',(@definition));
#900004=APPROVAL(#900005,'');
#900005=APPROVAL_STATUS('approved');
#900006=APPLIED_APPROVAL_ASSIGNMENT(#900004,(#900001));
#900007=APPROVAL_DATE_TIME(#900008,#900004);
#900008=CALENDAR_DATE(2026,1,2);",
    );
    let nets = nets(&ex);
    let [net] = &nets.nets[..] else { panic!() };
    assert_eq!(net.records, (900_001..=900_008).collect::<Vec<_>>());
    assert_eq!(net.what, ["documents", "administrative data"]);
    let definition = ids(&ex, "PRODUCT_DEFINITION")[0];
    assert_eq!(net.anchors, [definition]);
}

/// A free curve in the representation of a part: the representation is an anchor that the curve
/// does not name, and so are the layer and the list of what is hidden.
#[test]
fn a_list_that_names_a_net_is_told() {
    let text = write(&beside(
        "#900001=CIRCLE('',#900002,1.);
#900002=AXIS2_PLACEMENT_3D('',#900003,$,$);
#900003=CARTESIAN_POINT('',(0.,0.,0.));
#900004=STYLED_ITEM('',(),#900001);
#900005=PRESENTATION_LAYER_ASSIGNMENT('L','',(#900001,@face));
#900006=INVISIBILITY((#900004));
#900007=SHAPE_REPRESENTATION('',(#900001),@context);
#900008=SHAPE_REPRESENTATION_RELATIONSHIP('','',@rep,#900007);",
    ))
    .unwrap();
    let ex = exchange(&text);
    let nets = nets(&ex);
    // The representation is no part's own: it is a record like the others and holds the curve.
    let [net] = &nets.nets[..] else {
        panic!("{:?}", nets.nets)
    };
    assert_eq!(net.root, 900_008);
    assert_eq!(net.what, ["curves"]);
    assert_eq!(
        nets.listed.into_iter().collect::<Vec<_>>(),
        [(900_001, vec![900_005]), (900_004, vec![900_006])]
    );
    assert_eq!(nets.anchors[&900_005], Anchor::List);
    // In the part's own representation it is the root.
    let rep = ids(&ex, "ADVANCED_BREP_SHAPE_REPRESENTATION")[0];
    let body = ids(&ex, "MANIFOLD_SOLID_BREP")[0];
    let text: String = text
        .replacen(&format!("(#{body},"), &format!("(#900001,#{body},"), 1)
        .lines()
        .filter(|l| !l.starts_with("#900007=") && !l.starts_with("#900008="))
        .map(|l| format!("{l}\n"))
        .collect();
    let ex = exchange(&text);
    let nets = nets_of(&ex);
    assert_eq!(roots(&nets), [900_001]);
    assert_eq!(
        nets.nets[0].records,
        (900_001..=900_004).collect::<Vec<_>>()
    );
    assert_eq!(nets.listed[&900_001], [rep, 900_005]);
    let record = PartRecord::Representation;
    assert!(matches!(nets.anchors[&rep], Anchor::Part { record: r, .. } if r == record));
}

fn nets_of(ex: &Exchange) -> Nets {
    nets::read(ex, &ReadOptions::default(), &Limits::default()).unwrap()
}

/// A record that names one the file does not have says so.
#[test]
fn a_missing_record_is_told() {
    let nets = nets(&beside(
        "#900001=REQUIREMENT_ASSIGNED_OBJECT(#900002,(#900003,@shape));",
    ));
    assert_eq!(nets.nets[0].missing, [900_002, 900_003]);
    assert_eq!(nets.nets[0].anchors.len(), 1);
}

/// The lowest edition that has every entity type of a net.
#[test]
fn a_net_states_its_edition() {
    let edition = |records: &str| {
        let nets = nets(&beside(records));
        assert_eq!(nets.nets.len(), 1, "{:?}", nets.nets);
        nets.nets[0].edition
    };
    let requirement = "#900001=REQUIREMENT_ASSIGNMENT('R','','',#900002);";
    let with = |record: &str| edition(&format!("{requirement}\n#900002={record};"));
    assert_eq!(edition(requirement), Some(Ap242Edition::First));
    assert_eq!(with("PERSON('',$,$,$,$,$)"), Some(Ap242Edition::First));
    for (record, first) in [
        (
            "DRAUGHTING_MODEL_ITEM_ASSOCIATION_WITH_PLACEHOLDER()",
            Ap242Edition::Second,
        ),
        ("AUXILIARY_LEADER_LINE()", Ap242Edition::Third),
        ("V4_UUID_ATTRIBUTE()", Ap242Edition::Fourth),
    ] {
        assert_eq!(with(record), Some(first), "{record}");
    }
    // No edition after the third has a SEAM_EDGE, and none before the fourth a UUID.
    assert_eq!(with("(SEAM_EDGE()V4_UUID_ATTRIBUTE())"), None);
    assert_eq!(with("SEAM_EDGE()"), Some(Ap242Edition::Second));
    // The sender's own.
    assert_eq!(with("!OURS('')"), None);
}

/// The records of an occurrence, a body and an edge are anchors.
#[test]
fn a_body_and_an_edge_are_anchors() {
    let ex = beside(
        "#900001=REQUIREMENT_ASSIGNMENT('R','','','');
#900002=REQUIREMENT_ASSIGNED_OBJECT(#900001,(@body,@edge,@product,#900004,#900005));
#900003=PRODUCT_DEFINITION('sub','',$,$);
#900004=NEXT_ASSEMBLY_USAGE_OCCURRENCE('u','','',@definition,#900003,$);
#900005=PRODUCT_DEFINITION_SHAPE('','',#900004);",
    );
    let nets = nets(&ex);
    let [net] = &nets.nets[..] else { panic!() };
    assert_eq!(net.records, [900_001, 900_002]);
    let anchors: Vec<Anchor> = net.anchors.iter().map(|a| nets.anchors[a]).collect();
    let body = ids(&ex, "MANIFOLD_SOLID_BREP")[0];
    let edge = ids(&ex, "EDGE_CURVE")[0];
    let (definition, usage) = (ids(&ex, "PRODUCT_DEFINITION")[0], 900_004);
    for anchor in [
        Anchor::Body(body),
        Anchor::Item(FileItem::Edge(edge)),
        Anchor::Part {
            definition,
            record: PartRecord::Product,
        },
        Anchor::Occurrence {
            usage,
            record: UseRecord::Usage,
        },
        Anchor::Occurrence {
            usage,
            record: UseRecord::Shape,
        },
    ] {
        assert!(anchors.contains(&anchor), "{anchor:?} in {anchors:?}");
    }
    assert_eq!(anchors.len(), 5);
}

/// A tolerance that the PMI read gives is an anchor, by its part and its place there.
#[test]
fn a_tolerance_is_an_anchor() {
    let plate = include_str!("data/plate_pmi.step");
    let pmi = scx_step::pmi::read(&exchange(plate)).parts.remove(0);
    let tolerance = pmi.ids.tolerances[0].entity;
    let (data, end) = plate.rsplit_once("ENDSEC;").unwrap();
    let ex = exchange(&format!(
        "{data}#900001=REQUIREMENT_ASSIGNMENT('R','','',#{tolerance});\nENDSEC;{end}"
    ));
    let nets = nets(&ex);
    assert_eq!(nets.nets[0].anchors, [tolerance]);
    let record = pmi.ids.records()[&tolerance];
    let shape = pmi.shape;
    assert_eq!(nets.anchors[&tolerance], Anchor::Pmi { shape, record });
}
