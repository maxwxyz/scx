// Written for solidcorex. Apache-2.0.
//! Persistent identifiers handed in with a write and read back (issue 429). What stands on what is
//! checked by the geometry of the faces and edges and by the file's own entity graph.

use super::*;
use scx_p21::protocol::Ap242Edition;
use scx_step::ids::{self, FileTarget, Relationship, Role, Version};
use scx_step::write::{IdCause, IdPlace, Identifier, Ids, PRACTICE, Target};

fn uuid(k: usize) -> String {
    format!("{k:08x}-1111-5222-8333-444444444444")
}

fn id(k: usize, on: Vec<Target>) -> Identifier {
    Identifier {
        uuid: uuid(k),
        version: Version::V5,
        on,
    }
}

fn item(body: usize, item: Item) -> Target {
    Target::Item {
        part: 0,
        on: on(body, item),
    }
}

/// Which sides of the box `size` the points all lie on: `(axis, far)`. A face has one, an edge
/// two, whatever the size: what the designer calls the same face of a longer box.
fn sides(size: V, points: &[V]) -> Vec<(usize, bool)> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for far in [false, true] {
            let at = if far { size[axis] } else { 0.0 };
            if points.iter().all(|p| (p[axis] - at).abs() < 1e-9) {
                out.push((axis, far));
            }
        }
    }
    out
}

/// The 6 faces and 12 edges of a box with the sides each lies on, in the order of those.
fn named_items(b: &Brep, size: V) -> Vec<(Vec<(usize, bool)>, Item)> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for far in [false, true] {
            let v = if far { size[axis] } else { 0.0 };
            out.push((vec![(axis, far)], Item::Face(plane(b, axis, v))));
        }
    }
    let mut edges: Vec<_> = b
        .edges()
        .map(|e| {
            let ends: Vec<V> = e.ends().iter().map(|v| point(b, *v)).collect();
            (sides(size, &ends), Item::Edge(e.id()))
        })
        .collect();
    edges.sort_by(|a, b| a.0.cmp(&b.0));
    out.extend(edges);
    out
}

/// A box with the length across it as a dimension.
fn box_part(b: &Brep, size: V) -> Part<'_> {
    let ends = [0.0, size[0]].map(|x| vec![on(0, Item::Face(plane(b, 0, x)))]);
    let [from, to] = ends;
    let across = dim(
        Measured::Distance {
            location: Location::Linear,
            from,
            to,
        },
        size[0],
        None,
        None,
        None,
    );
    Part {
        name: "Box",
        part_number: "P-1",
        revision: "A",
        bodies: vec![Body::new("Box", b)],
        children: vec![],
        pmi: Pmi {
            dimensions: vec![across],
            ..Pmi::default()
        },
    }
}

/// The designer's 21: the product, the version, 6 faces, 12 edges and the dimension.
fn box_ids(b: &Brep, size: V) -> Ids {
    let mut on = vec![Target::Product { part: 0 }, Target::Version { part: 0 }];
    on.extend(named_items(b, size).into_iter().map(|(_, i)| item(0, i)));
    on.push(Target::Record {
        part: 0,
        record: Record::Dimension(0),
    });
    Ids {
        identifiers: on
            .into_iter()
            .enumerate()
            .map(|(k, t)| id(k, vec![t]))
            .collect(),
        relationships: vec![],
    }
}

fn fourth(ids: Ids) -> WriteOptions {
    WriteOptions::default()
        .without_validation()
        .in_edition(Ap242Edition::Fourth)
        .identifying(ids)
}

fn text(parts: &[Part<'_>], opts: &WriteOptions) -> Result<String, WriteError> {
    run(|cx| write(parts, 0, opts, cx)).map(|w| w.into_parts().0.text)
}

/// The file entity each identifier of `ex` stands on, which is one.
fn standing(ex: &Exchange) -> Vec<(String, FileTarget)> {
    let got = ids::read(ex);
    assert_eq!(got.notes, []);
    got.identifiers
        .into_iter()
        .map(|i| {
            assert_eq!(i.on.len(), 1, "{i:?}");
            (i.uuid, i.on[0])
        })
        .collect()
}

/// Writes the box of `size` with the 21 identifiers and checks, on the file read back, that each
/// is on what it was handed in for: the same product, the same version, the faces and edges on
/// the same sides, the dimension of the box's length. Gives the UUIDs.
fn boxed(size: V) -> Vec<String> {
    let b = block([0.0; 3], size);
    let handed = box_ids(&b, size);
    assert_eq!(handed.identifiers.len(), 21);
    let text = text(&[box_part(&b, size)], &fourth(handed)).unwrap();
    assert_eq!(text.matches("=V5_UUID_ATTRIBUTE(").count(), 21);
    let (ex, imp) = read_back(&text);
    let standing = standing(&ex);
    let uuids: Vec<String> = standing.iter().map(|x| x.0.clone()).collect();
    assert_eq!(uuids, (0..21).map(uuid).collect::<Vec<_>>());

    let part = &imp.read.products.parts[0];
    let FileTarget::Product(shape) = standing[0].1 else {
        panic!("{:?}", standing[0]);
    };
    assert_eq!(get(&ex, shape).name(), "PRODUCT_DEFINITION_SHAPE");
    assert_eq!(rid(&get(&ex, shape).params()[2]), part.definition);
    assert_eq!(standing[1].1, FileTarget::Version(part.definition));

    let built = &imp.built[0].body;
    let on = ids::on_bodies(&ids::read(&ex).identifiers, &imp.built);
    let sides_of: Vec<_> = named_items(&b, size).into_iter().map(|x| x.0).collect();
    for (k, want) in sides_of.iter().enumerate() {
        let [found] = on[k + 2][..] else {
            panic!("{:?}", on[k + 2]);
        };
        let ends: Vec<V> = match found.item {
            Item::Edge(e) => built.edge(e).unwrap().ends().to_vec(),
            Item::Face(f) => {
                let [side] = want[..] else { panic!("{want:?}") };
                let v = if side.1 { size[side.0] } else { 0.0 };
                assert_eq!(f, plane(built, side.0, v));
                continue;
            }
            _ => panic!("{found:?}"),
        }
        .into_iter()
        .map(|v| point(built, v))
        .collect();
        assert_eq!(&sides(size, &ends), want);
    }

    let pmi = read_pmi(&ex);
    let source = pmi
        .sources
        .iter()
        .find(|s| standing[20].1 == FileTarget::Pmi(s.entity))
        .unwrap();
    assert_eq!(source.record, Record::Dimension(0));
    assert_eq!(pmi.parts[0].pmi.dimensions[0].value, size[0]);
    uuids
}

#[test]
fn a_box_reads_back_the_21_identifiers_it_was_written_with() {
    boxed([20.0, 30.0, 10.0]);
}

#[test]
fn a_box_made_longer_keeps_its_21_identifiers() {
    assert_eq!(boxed([20.0, 30.0, 10.0]), boxed([25.0, 30.0, 10.0]));
}

#[test]
fn an_edition_before_the_fourth_is_refused_and_named() {
    let size = [20.0, 30.0, 10.0];
    let b = block([0.0; 3], size);
    for asked in [
        Ap242Edition::First,
        Ap242Edition::Second,
        Ap242Edition::Third,
    ] {
        let opts = fourth(box_ids(&b, size)).in_edition(asked);
        let e = text(&[box_part(&b, size)], &opts).unwrap_err();
        let cause = IdCause::Edition {
            asked,
            needs: Ap242Edition::Fourth,
        };
        assert_eq!(e.name(), "step_id_edition");
        assert!(e.one_line().to_string().contains("need edition 4 of AP242"));
        let at = IdPlace::Identifier(0);
        assert_eq!(e, WriteError::Id { at, cause });
    }
    // A relationship alone needs it too, and the default is edition 1.
    let ids = Ids {
        identifiers: vec![],
        relationships: vec![split(1, 2, 3)],
    };
    let opts = WriteOptions::default().identifying(ids);
    let e = text(&[box_part(&b, size)], &opts).unwrap_err();
    assert!(matches!(
        e,
        WriteError::Id {
            at: IdPlace::Relationship(0),
            cause: IdCause::Edition { .. }
        }
    ));
}

fn split(own: usize, from: usize, to: usize) -> Relationship {
    Relationship {
        uuid: uuid(own),
        uuid_1: uuid(from),
        uuid_2: uuid(to),
        role: Role::Split,
    }
}

#[test]
fn an_identifier_that_cannot_stand_is_a_typed_refusal() {
    let size = [20.0, 30.0, 10.0];
    let b = block([0.0; 3], size);
    let refused = |change: &dyn Fn(&mut Ids)| {
        let mut ids = box_ids(&b, size);
        change(&mut ids);
        match text(&[box_part(&b, size)], &fourth(ids)) {
            Err(WriteError::Id { at, cause }) => (at, cause),
            x => panic!("{x:?}"),
        }
    };
    let id_ = IdPlace::Identifier;
    let corner = on(0, Item::Vertex(vertex(&b, [0.0; 3])));
    let centre = on(0, Item::Centre(plane(&b, 0, 0.0)));

    let twice = refused(&|i| i.identifiers[7].uuid = uuid(3).to_uppercase());
    let cause = IdCause::Repeated {
        uuid: uuid(3).to_uppercase(),
    };
    assert_eq!(twice, (id_(7), cause));

    let short = refused(&|i| {
        i.identifiers[4].uuid.pop();
    });
    let text_ = uuid(4)[..35].to_owned();
    assert_eq!(short, (id_(4), IdCause::NotAUuid { text: text_ }));

    let on_vertex = refused(&|i| i.identifiers[5].on = vec![item(0, corner.item)]);
    let cause = IdCause::Vertex {
        part: 0,
        on: corner,
    };
    assert_eq!(on_vertex, (id_(5), cause));

    let on_centre = refused(&|i| i.identifiers[5].on = vec![item(0, centre.item)]);
    let cause = IdCause::Centre {
        part: 0,
        on: centre,
    };
    assert_eq!(on_centre, (id_(5), cause));

    assert_eq!(
        refused(&|i| i.identifiers[6].on.clear()),
        (id_(6), IdCause::NoItems)
    );
    for target in [
        Target::Product { part: 1 },
        Target::Version { part: 9 },
        item(1, Item::Face(plane(&b, 0, 0.0))),
        Target::Record {
            part: 0,
            record: Record::Dimension(1),
        },
        Target::Record {
            part: 0,
            record: Record::Datum(0),
        },
    ] {
        let got = refused(&|i| i.identifiers[2].on.push(target));
        assert_eq!(got, (id_(2), IdCause::NotWritten { target }));
    }
}

#[test]
fn a_relationship_the_schema_forbids_is_a_typed_refusal() {
    let b = block([0.0; 3], [1.0; 3]);
    let refused = |relationships: Vec<Relationship>| {
        let ids = Ids {
            identifiers: vec![id(100, vec![Target::Product { part: 0 }])],
            relationships,
        };
        match text(&[box_part(&b, [1.0; 3])], &fourth(ids)) {
            Err(WriteError::Id {
                at: IdPlace::Relationship(k),
                cause,
            }) => (k, cause.name()),
            x => panic!("{x:?}"),
        }
    };
    let repeated = "step_id_repeated";
    assert_eq!(refused(vec![split(100, 1, 2)]), (0, repeated));
    assert_eq!(refused(vec![split(1, 2, 3), split(1, 4, 5)]), (1, repeated));
    assert_eq!(refused(vec![split(1, 1, 2)]), (0, repeated));
    assert_eq!(refused(vec![split(1, 2, 1)]), (0, repeated));
    let mut bad = split(1, 2, 3);
    bad.uuid_2.clear();
    assert_eq!(refused(vec![bad]), (0, "step_id_not_a_uuid"));
    let circular = "step_id_circular";
    assert_eq!(refused(vec![split(1, 2, 2)]), (0, circular));
    // 5 to 6 to 7 and back to 5; 4 leads in and is no part of it.
    let around = vec![
        split(10, 4, 5),
        split(11, 5, 6),
        split(12, 6, 7),
        split(13, 7, 5),
    ];
    assert_eq!(refused(around), (1, circular));
}

/// A bar whose round is drawn as two half circles, so its wall is two faces.
fn halves() -> (Brep, [FaceId; 2]) {
    use scx_num::frame::Sense;
    use scx_num::vector2d::Point2;
    use scx_planar::{Region, Segment};
    let (o, a, b) = ([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
    let half = |from: [f64; 2], to: [f64; 2]| {
        Segment::arc(
            Point2::from(o),
            Point2::from(from),
            Point2::from(to),
            Sense::Forward,
        )
    };
    let region = Region::new(vec![half(a, b), half(b, a)], vec![], doc().resolution()).unwrap();
    let span = scx_make::Span::new(mm(0.0), mm(10.0));
    let body = scx_make::extrude(&region, &at([0.0; 3]), span, &mut PlainCx::new().cx(&doc()))
        .unwrap()
        .body;
    let walls = cylinders(&body);
    assert_eq!(walls.len(), 2);
    let walls = [walls[0].1, walls[1].1];
    (body, walls)
}

fn plain<'a>(b: &'a Brep) -> Part<'a> {
    Part {
        name: "Part",
        bodies: vec![Body::new("Body", b)],
        ..Part::default()
    }
}

#[test]
fn one_identifier_on_two_half_cylinders_reads_back_as_one_with_two_faces() {
    let (b, walls) = halves();
    // Handed in twice, a face is still one of the two.
    let on = [walls[0], walls[1], walls[0]].map(|f| item(0, Item::Face(f)));
    let ids = Ids {
        identifiers: vec![id(1, on.to_vec())],
        relationships: vec![],
    };
    let (ex, imp) = read_back(&text(&[plain(&b)], &fourth(ids)).unwrap());
    let got = ids::read(&ex).identifiers;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].on.len(), 2);
    let found: std::collections::BTreeSet<Item> = ids::on_bodies(&got, &imp.built)[0]
        .iter()
        .map(|on| on.item)
        .collect();
    let built = cylinders(&imp.built[0].body);
    assert_eq!(found, built.iter().map(|x| Item::Face(x.1)).collect());
    assert_eq!(found.len(), 2);
}

/// The identifier of every PMI record is on the entity the reader takes the record from, and a
/// datum's on its feature: the `DATUM_FEATURE`, or the size that is one, never the `DATUM`.
#[test]
fn the_identifier_of_a_datum_stands_on_its_feature() {
    let (bodies, pmi) = every_kind();
    let mut records: Vec<Record> = (0..pmi.datums.len()).map(Record::Datum).collect();
    records.extend((0..pmi.dimensions.len()).map(Record::Dimension));
    records.extend((0..pmi.tolerances.len()).map(Record::Tolerance));
    records.extend((0..pmi.targets.len()).map(Record::Target));
    let identifiers = records
        .iter()
        .enumerate()
        .map(|(k, &record)| id(k, vec![Target::Record { part: 0, record }]))
        .collect();
    let part = Part {
        name: "Part",
        bodies: bodies.iter().map(|b| Body::new("Body", b)).collect(),
        pmi,
        ..Part::default()
    };
    let opts = fourth(Ids {
        identifiers,
        relationships: vec![],
    });
    let ex = parse(&text(&[part], &opts).unwrap()).unwrap().exchange;
    let standing = standing(&ex);
    assert_eq!(standing.len(), records.len());
    let sources = read_pmi(&ex).sources;
    assert_eq!(sources.len(), records.len());
    for ((_, on), record) in standing.iter().zip(&records) {
        let source = sources.iter().find(|s| s.record == *record).unwrap();
        assert_eq!(*on, FileTarget::Pmi(source.entity), "{record:?}");
        let e = get(&ex, source.entity);
        assert!(!e.has("DATUM"), "{record:?}");
        if matches!(record, Record::Datum(_)) {
            assert_eq!(e.name(), "DATUM_FEATURE");
        }
    }
}

#[test]
fn a_split_in_two_reads_back_with_its_direction() {
    let b = block([0.0; 3], [1.0; 3]);
    let relationships = vec![split(1, 7, 8), split(2, 7, 9)];
    let ids = Ids {
        identifiers: vec![],
        relationships: relationships.clone(),
    };
    let ex = parse(&text(&[plain(&b)], &fourth(ids)).unwrap()).unwrap();
    let got = ids::read(&ex.exchange);
    let back: Vec<Relationship> = got.relationships.into_iter().map(|x| x.1).collect();
    assert_eq!(back, relationships);
}

/// With identifiers the file is the file without them and more: the line that names the
/// practice, and the new entities after all others. Without any it is the same bytes. (That
/// those are the bytes written before there were identifiers, `edition`'s golden file shows.)
#[test]
fn identifiers_change_nothing_else_of_the_file() {
    let size = [20.0, 30.0, 10.0];
    let b = block([0.0; 3], size);
    let part = [box_part(&b, size)];
    let without = WriteOptions::default().in_edition(Ap242Edition::Fourth);
    let without = without.without_validation();
    let before = text(&part, &without).unwrap();
    let none = without.clone().identifying(Ids::default());
    assert!(text(&part, &none).unwrap() == before);

    let after = text(&part, &fourth(box_ids(&b, size))).unwrap();
    let kept: Vec<&str> = after
        .lines()
        .filter(|l| !l.contains("V5_UUID_ATTRIBUTE"))
        .collect();
    let is_description = |l: &&str| l.starts_with("FILE_DESCRIPTION");
    let of = |ls: &[&str]| ls.iter().copied().filter(|l| !is_description(l)).collect();
    let (a, b_): (Vec<&str>, Vec<&str>) = (of(&kept), of(&before.lines().collect::<Vec<_>>()));
    assert_eq!(a, b_);
    let said = parse(&after).unwrap().exchange.header.file_description();
    assert_eq!(said.unwrap().description, [PRACTICE]);

    // A caller that names the practice itself has it once.
    let mut opts = fourth(box_ids(&b, size));
    opts.description = vec!["mine".into(), PRACTICE.into()];
    assert_eq!(text(&part, &opts).unwrap().matches(PRACTICE).count(), 1);
}

/// Each part of an assembly has its own product and version; a part the root does not reach is
/// not in the file, so nothing can stand on it.
#[test]
fn each_part_of_an_assembly_has_its_own_identifiers() {
    let b = block([0.0; 3], [1.0; 3]);
    let child = Child {
        part: 1,
        placement: at([5.0, 0.0, 0.0]),
        name: "",
    };
    let part = |name, children| Part {
        name,
        children,
        ..plain(&b)
    };
    let parts = [
        part("Top", vec![child]),
        part("Under", vec![]),
        part("Loose", vec![]),
    ];
    let both = |part| [Target::Product { part }, Target::Version { part }];
    let ids_on = |of: &[usize]| Ids {
        identifiers: of
            .iter()
            .flat_map(|&p| both(p))
            .enumerate()
            .map(|(k, t)| id(k, vec![t]))
            .collect(),
        relationships: vec![],
    };
    let file = text(&parts, &fourth(ids_on(&[1, 0]))).unwrap();
    let (ex, imp) = read_back(&file);
    let definition = |name: &str| {
        let parts = &imp.read.products.parts;
        parts.iter().find(|p| p.name == name).unwrap().definition
    };
    let standing = standing(&ex);
    for (at, name) in [(0, "Under"), (2, "Top")] {
        let FileTarget::Product(shape) = standing[at].1 else {
            panic!("{:?}", standing[at]);
        };
        assert_eq!(rid(&get(&ex, shape).params()[2]), definition(name));
        assert_eq!(standing[at + 1].1, FileTarget::Version(definition(name)));
    }
    let e = text(&parts, &fourth(ids_on(&[2]))).unwrap_err();
    assert_eq!(e.name(), "step_id_not_written");
}

/// A whole sphere is bounded by its pole and its seam is not written; an identifier on the seam
/// has it written, as PMI on it does.
#[test]
fn an_identifier_on_a_whole_spheres_seam_has_it_written() {
    let b = ball(&at([0.0; 3]), 5.0);
    let seam = b.edges().find(|e| e.ends()[0] != e.ends()[1]).unwrap().id();
    let ids = Ids {
        identifiers: vec![id(1, vec![item(0, Item::Edge(seam))])],
        relationships: vec![],
    };
    let ex = parse(&text(&[plain(&b)], &fourth(ids)).unwrap()).unwrap();
    let [(_, FileTarget::Edge(e))] = standing(&ex.exchange)[..] else {
        panic!()
    };
    assert_eq!(get(&ex.exchange, e).name(), "EDGE_CURVE");
}

/// A UUID another system made is written as it came: its letters, its kind, also where the
/// version digit says otherwise (the practice's §4.3.5.1 example has `A`).
#[test]
fn a_foreign_uuid_is_written_letter_for_letter() {
    let b = block([0.0; 3], [1.0; 3]);
    let foreign = [
        ("D6DEF23B-76ED-A5DE-03CC-78238E586F87", Version::V5),
        ("2723d061-c3bf-4f9e-98aa-cfb73feeab98", Version::V4),
    ];
    let on = [Target::Product { part: 0 }, Target::Version { part: 0 }];
    let identifiers = foreign
        .iter()
        .zip(on)
        .map(|(&(uuid, version), on)| Identifier {
            uuid: uuid.into(),
            version,
            on: vec![on],
        })
        .collect();
    let opts = fourth(Ids {
        identifiers,
        relationships: vec![],
    });
    let ex = parse(&text(&[plain(&b)], &opts).unwrap()).unwrap();
    let got = ids::read(&ex.exchange).identifiers;
    let got: Vec<_> = got.iter().map(|i| (i.uuid.as_str(), i.version)).collect();
    assert_eq!(got, foreign);
}
