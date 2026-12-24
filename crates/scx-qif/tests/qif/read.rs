// Written for solidcorex. Apache-2.0.
//! A part read back: bodies to their closed-form volumes, identifiers and requirements to what
//! was written, and what cannot be read by name.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

use scx_brep::{Brep, Entity};
use scx_mass::{RelAccuracy, volume};
use scx_num::error::ErrorKind;
use scx_p21::units::Units;
use scx_pmi_model::datum::{Compartment, Datum, DatumRef, Material};
use scx_pmi_model::dimension::{Dimension, Limits, Location, Measured, Qualifier, Size};
use scx_pmi_model::part::{Pmi, Record};
use scx_pmi_model::standard::Standard;
use scx_pmi_model::target::{Target, TargetKind, TargetShape};
use scx_pmi_model::tolerance::{Tolerance, ToleranceKind, Zone};
use scx_qif::read::{Model, ReadError, Unread, model};
use scx_qif::{Body, EntityId, Header, Identified, Mark, Part, Requirements, Uuid, write};
use scx_step::pmi::{Item, On};
use scx_step::{Built, Note, ReadOptions, SolidOrSheet};
use scx_surface::Surface;

use crate::bodies::{self, V, all, block, edge_at, frame, run};
use crate::model::{certified, document, uuid};
use crate::tree::Node;

fn read(text: &str) -> Model {
    run(|cx| model(text.as_bytes(), &ReadOptions::default(), cx)).unwrap()
}

fn text_of(part: &Part<'_>) -> (String, Vec<EntityId>) {
    let w = run(|cx| write(&document(), &Header::default(), part, cx)).unwrap();
    assert_eq!(w.omitted, []);
    let entities = w.entities.clone();
    (certified(w), entities)
}

fn plain(name: &str, body: &Brep) -> String {
    text_of(&Part::new(name, vec![Body::new(name, body)])).0
}

fn vol(b: &Brep) -> f64 {
    let accuracy = RelAccuracy::new(1e-9).unwrap();
    run(|cx| volume(b, accuracy, cx.scratch, &mut cx.budget(), cx.stop))
        .unwrap()
        .value
}

/// Whether two documents have the same elements with the same text, numbers to 1e-12 of the
/// models' size (about 10 mm).
fn same_but_rounding(name: &str, a: &str, b: &str) {
    let split = |t: &str| -> Vec<String> {
        t.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
            .map(str::to_owned)
            .collect()
    };
    let (a, b) = (split(a), split(b));
    assert_eq!(a.len(), b.len(), "{name}");
    for (x, y) in a.iter().zip(&b) {
        if x != y {
            let (p, q): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
            assert!((p - q).abs() < 1e-11, "{name}: {x} {y}");
        }
    }
}

/// The build took the document as it is: no finding, and nothing healed, such as a face whose
/// side contradicts its loops.
fn as_written(name: &str, built: &Built) {
    assert!(built.findings.list.is_empty(), "{name}");
    assert_eq!(built.notes, [], "{name}");
}

/// The volume of each solid of [`all`], from its measures.
fn truth(name: &str) -> f64 {
    match name {
        "block" => 6000.0,
        "cylinder" => 20.0 * PI,
        "frustum" | "widening" => PI * 4.0 / 3.0 * (9.0 + 3.0 + 1.0),
        "cone" => 12.0 * PI,
        "ball" => 4.0 / 3.0 * PI * 2.5 * 2.5 * 2.5,
        "torus" => 2.0 * PI * PI * 5.0 * 1.5 * 1.5,
        // The hole's cylinder and the corner outside the round are missing.
        "plate" => 12000.0 - 160.0 * PI - 10.0 * (25.0 - 25.0 * PI / 4.0),
        // The plane z = 20 + y takes the wedge where y < 0 off the top: 2 r^3 / 3.
        "mitred" => 180.0 * PI - 18.0,
        "hollow" => 1000.0 - 64.0,
        other => panic!("{other}"),
    }
}

/// Every body comes back as it was: a solid to its volume, a sheet as a sheet, whole and with no
/// finding, and written again it is the same model.
#[test]
fn bodies_come_back_to_their_volumes() {
    for (name, body, form) in all() {
        let text = plain(name, &body);
        let m = read(&text);
        assert_eq!(m.skipped, [], "{name}");
        assert_eq!(m.passed_over, [""; 0], "{name}");
        assert_eq!((m.name.as_str(), &m.document), (name, &document()));
        let [b] = m.bodies.as_slice() else {
            panic!("{name}: {} bodies", m.bodies.len())
        };
        assert_eq!(b.name, name);
        as_written(name, &b.built);
        assert_eq!(b.built.body.faces().count(), body.faces().count(), "{name}");
        if form == "SHEET" {
            assert_eq!(b.built.kind, SolidOrSheet::Sheet);
        } else {
            assert_eq!(b.built.kind, SolidOrSheet::Solid);
            let (v, t) = (vol(&b.built.body), truth(name));
            assert!((v - t).abs() <= 1e-7 * t, "{name}: {v} {t}");
        }
        // Reading and writing settle: what is read writes a document that reads the same.
        let again = plain(name, &b.built.body);
        let twice = read(&again);
        same_but_rounding(name, &plain(name, &twice.bodies[0].built.body), &again);
    }
}

/// The identifiers come back on the entities at the same places, and the numbers are the
/// document's.
#[test]
fn identifiers_come_back_on_their_entities() {
    let body = bodies::plate();
    let mut entities: Vec<Entity> = Vec::new();
    entities.extend(body.faces().map(|f| Entity::Face(f.id())));
    entities.extend(body.edges().map(|e| Entity::Edge(e.id())));
    entities.extend(body.vertices().map(|v| Entity::Vertex(v.id())));
    let solid = body.regions().find(|r| r.is_solid()).unwrap();
    entities.push(Entity::Region(solid.id()));
    entities.push(Entity::Shell(solid.shells().next().unwrap().id()));
    let named: Vec<Identified> = entities
        .iter()
        .enumerate()
        .map(|(k, e)| Identified {
            entity: *e,
            uuid: uuid(k),
        })
        .collect();
    let part = Part::new("Plate", vec![Body::new("Plate", &body).identified(&named)])
        .identified(uuid(999))
        .numbered("P-100", "B");
    let (text, numbers) = text_of(&part);
    let m = read(&text);
    assert_eq!(m.uuid, Some(uuid(999)));
    assert_eq!((m.number.as_str(), m.version.as_str()), ("P-100", "B"));
    let b = &m.bodies[0];
    assert_eq!(b.identifiers.len(), named.len());
    let place = |body: &Brep, e: Entity| -> (usize, V) {
        let middle = |ends: Vec<V>| {
            let n = ends.len() as f64;
            [0, 1, 2].map(|i| ends.iter().map(|p| p[i]).sum::<f64>() / n)
        };
        let at = |v: scx_brep::Vertex<'_>| {
            let p = v.point();
            [p.x, p.y, p.z]
        };
        match e {
            Entity::Region(_) => (0, [0.0; 3]),
            Entity::Shell(_) => (1, [0.0; 3]),
            Entity::Face(f) => {
                let f = body.face(f).unwrap();
                (2, middle(f.uses().map(|u| at(u.start())).collect()))
            }
            Entity::Edge(e) => {
                let e = body.edge(e).unwrap();
                (3, middle(vec![at(e.start()), at(e.end())]))
            }
            Entity::Vertex(v) => (4, at(body.vertex(v).unwrap())),
        }
    };
    for (k, e) in entities.iter().enumerate() {
        let i = b.identifiers.iter().find(|i| i.uuid == uuid(k)).unwrap();
        let (a, c) = (place(&body, *e), place(&b.built.body, i.entity));
        assert_eq!(a.0, c.0);
        let off = (0..3).map(|i| (a.1[i] - c.1[i]).abs()).fold(0.0, f64::max);
        assert!(off < 1e-9, "{e:?}: {a:?} {c:?}");
        let number = numbers.iter().find(|n| n.entity == *e).unwrap().id;
        let read = b.entities.iter().find(|n| n.entity == i.entity).unwrap().id;
        assert_eq!(number, read);
    }
}

fn on(item: Item) -> On {
    On { body: 0, item }
}

/// The records of the plate: every kind of dimension, tolerance and target QIF has.
fn requirements(body: &Brep) -> Requirements {
    let plane = |axis: usize, at: f64| {
        let f = body.faces().find(|f| {
            matches!(f.surface(), Surface::Plane(_))
                && f.uses().all(|u| {
                    let p = u.start().point();
                    ([p.x, p.y, p.z][axis] - at).abs() < 1e-9
                })
        });
        f.unwrap().id()
    };
    let cylinder = |r: f64| {
        body.faces()
            .find(|f| matches!(f.surface(), Surface::Cylinder(c) if c.radius().mm() == r))
            .unwrap()
            .id()
    };
    let (bottom, top) = (
        on(Item::Face(plane(2, 0.0))),
        on(Item::Face(plane(2, 10.0))),
    );
    let (left, front) = (on(Item::Face(plane(0, 0.0))), on(Item::Face(plane(1, 0.0))));
    let (hole, round) = (cylinder(4.0), on(Item::Face(cylinder(5.0))));
    let (axis, hole) = (on(Item::Centre(hole)), on(Item::Face(hole)));
    let foot = on(Item::Edge(edge_at(body, [40.0, 15.0, 0.0])));
    let rim = on(Item::Edge(edge_at(body, [24.0, 15.0, 10.0])));
    let dimension = |measured, value, limits, qualifier| Dimension {
        measured,
        value,
        limits,
        qualifier,
        datum: None,
    };
    let size = |size, items| Measured::Size { size, items };
    let within = |upper, lower| Some(Limits::Deviations { upper, lower });
    let datum = |letters: &str, items| Datum {
        letters: letters.to_owned(),
        items,
    };
    let to = |letters: &str, material| DatumRef {
        letters: letters.to_owned(),
        material,
    };
    let abc = vec![
        to("A", None).into(),
        Compartment(vec![to("B", None), to("C", Some(Material::Least))]),
    ];
    let tolerance = |kind: ToleranceKind, on| Tolerance {
        kind,
        name: format!("{kind:?} 1"),
        value_mm: 0.1,
        zone: Zone::Width,
        material: None,
        datums: if kind.takes_no_datums() {
            Vec::new()
        } else {
            abc.clone()
        },
        items: vec![on],
        lower: Vec::new(),
    };
    let mut tolerances: Vec<Tolerance<On>> = [
        ToleranceKind::Straightness,
        ToleranceKind::Flatness,
        ToleranceKind::Roundness,
        ToleranceKind::Cylindricity,
        ToleranceKind::LineProfile,
        ToleranceKind::SurfaceProfile,
        ToleranceKind::Parallelism,
        ToleranceKind::Perpendicularity,
        ToleranceKind::Angularity,
        ToleranceKind::Coaxiality,
        ToleranceKind::Concentricity,
        ToleranceKind::Symmetry,
        ToleranceKind::CircularRunout,
        ToleranceKind::TotalRunout,
    ]
    .into_iter()
    .map(|k| {
        tolerance(
            k,
            if k == ToleranceKind::LineProfile {
                rim
            } else {
                hole
            },
        )
    })
    .collect();
    let mut position = tolerance(ToleranceKind::Position, hole);
    position.zone = Zone::Diameter;
    position.material = Some(Material::Maximum);
    let mut second = position.clone();
    second.name = String::new();
    second.value_mm = 0.05;
    second.datums.truncate(1);
    let mut third = second.clone();
    third.value_mm = 0.02;
    third.material = None;
    third.datums.clear();
    second.lower = vec![third];
    position.lower = vec![second];
    tolerances.push(position);
    let at = frame([10.0, 20.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    let placed = |shape| TargetKind::Placed {
        shape,
        at,
        on: vec![bottom],
        movable: None,
    };
    let kinds = [
        placed(TargetShape::Line { length: 6.0 }),
        placed(TargetShape::Rectangle {
            length: 8.0,
            width: 2.0,
        }),
        TargetKind::Area(vec![bottom]),
        TargetKind::Curve(vec![foot]),
    ];
    let pmi = Pmi {
        standard: Some(Standard::Asme2009),
        datums: vec![
            datum("A", vec![bottom]),
            datum("B", vec![left]),
            datum("C", vec![front]),
        ],
        dimensions: vec![
            dimension(
                size(Size::Diameter, vec![hole]),
                8.0,
                within(0.05, -0.02),
                None,
            ),
            dimension(size(Size::Radius, vec![round]), 5.0, None, None),
            dimension(
                size(Size::Diameter, vec![hole]),
                8.0,
                Some(Limits::Fit {
                    deviation: "H".to_owned(),
                    grade: "7".to_owned(),
                }),
                None,
            ),
            dimension(
                Measured::Pattern {
                    size: Size::Radius,
                    features: vec![vec![round], vec![hole]],
                },
                5.0,
                None,
                None,
            ),
            dimension(size(Size::Thickness, vec![bottom, top]), 10.0, None, None),
            dimension(size(Size::CurveLength, vec![foot]), 30.0, None, None),
            dimension(
                Measured::Distance {
                    location: Location::Linear,
                    from: vec![left],
                    to: vec![axis],
                },
                20.0,
                None,
                Some(Qualifier::Theoretical),
            ),
            dimension(
                Measured::Angle {
                    from: vec![left],
                    to: vec![front],
                },
                FRAC_PI_2,
                within(0.01, -0.01),
                Some(Qualifier::Auxiliary),
            ),
        ],
        tolerances,
        targets: kinds
            .into_iter()
            .zip(1..)
            .map(|(kind, k)| Target {
                datum: "A".to_owned(),
                id: k.to_string(),
                kind,
            })
            .collect(),
    };
    let mark = |record, designator: &str, k| Mark {
        record,
        designator: designator.to_owned(),
        uuid: Some(uuid(k)),
    };
    let marks = vec![
        mark(Record::Datum(1), "", 1),
        mark(Record::Target(2), "", 2),
        mark(Record::Dimension(0), "12.1", 3),
        mark(Record::Tolerance(14), "7", 4),
    ];
    Requirements { pmi, marks }
}

/// `pmi` with its items as the document's numbers, so that two bodies' records compare.
fn numbered(pmi: &Pmi<On>, entities: &[EntityId]) -> Pmi<(bool, u32)> {
    let numbers: BTreeMap<Entity, u32> = entities.iter().map(|e| (e.entity, e.id)).collect();
    let (out, left) = pmi.map(|on| {
        let (axis, e) = match on.item {
            Item::Face(f) => (false, Entity::Face(f)),
            Item::Centre(f) => (true, Entity::Face(f)),
            Item::Edge(e) => (false, Entity::Edge(e)),
            Item::Vertex(v) => (false, Entity::Vertex(v)),
        };
        numbers.get(&e).map(|n| vec![(axis, *n)]).ok_or(e)
    });
    assert_eq!(left, []);
    let mut out = out;
    // The faces of one size are a set: its order says nothing.
    for d in &mut out.dimensions {
        if let Measured::Size { items, .. } = &mut d.measured {
            items.sort_unstable();
        }
    }
    out
}

/// Every record comes back as it was written, on the same faces and edges, with its designator
/// and identifier.
#[test]
fn requirements_come_back_as_they_were_written() {
    let body = bodies::plate();
    let r = requirements(&body);
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(r.clone());
    let w = run(|cx| write(&document(), &Header::default(), &part, cx)).unwrap();
    assert_eq!(w.omitted, []);
    let (entities, mut numbers) = (w.entities.clone(), w.requirements.clone());
    let text = crate::model::kept("round_trip", certified(w));
    let m = read(&text);
    assert_eq!(m.skipped, []);
    let own = numbered(&r.pmi, &entities);
    let back = numbered(&m.requirements.pmi, &m.bodies[0].entities);
    assert_eq!(back.standard, own.standard);
    assert_eq!(back.datums, own.datums);
    assert_eq!(back.dimensions, own.dimensions);
    assert_eq!(back.tolerances, own.tolerances);
    assert_eq!(back.targets, own.targets);
    assert_eq!(m.requirements.marks, r.marks);
    let mut read = m.numbers.clone();
    read.sort_by_key(|n| n.1);
    numbers.sort_by_key(|n| n.1);
    assert_eq!(read, numbers);
}

/// A target that says no direction across its normal comes back at its place, along its normal.
#[test]
fn a_round_target_comes_back_at_its_place() {
    let body = bodies::plate();
    let mut r = requirements(&body);
    let TargetKind::Placed { at, on, .. } = r.pmi.targets[0].kind.clone() else {
        unreachable!()
    };
    r.marks.clear();
    let shapes = [
        TargetShape::Point,
        TargetShape::Circle { diameter: 3.0 },
        TargetShape::CircularCurve { diameter: 4.0 },
    ];
    for (t, shape) in r.pmi.targets.iter_mut().zip(shapes) {
        t.kind = TargetKind::Placed {
            shape,
            at,
            on: on.clone(),
            movable: Some([0.0, 0.0, 1.0]),
        };
    }
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(r);
    let m = read(&text_of(&part).0);
    for (t, truth) in m.requirements.pmi.targets.iter().zip(shapes) {
        let TargetKind::Placed {
            shape,
            at: a,
            movable,
            ..
        } = &t.kind
        else {
            panic!("{t:?}")
        };
        assert_eq!((*shape, *movable), (truth, Some([0.0, 0.0, 1.0])));
        assert!((a.origin() - at.origin()).length() < 1e-12);
        assert!(a.z().dot(*at.z()) > 1.0 - 1e-12);
    }
}

/// Lengths are in mm whatever the document's unit, and a document without one is read only
/// when the caller says what it means.
#[test]
fn a_model_in_inches_comes_in_millimetres() {
    let text = plain("block", &block([1.0, 2.0, 3.0], [10.0, 20.0, 30.0]));
    let inches = text.replacen("0.001", "0.0254", 1);
    let v = vol(&read(&inches).bodies[0].built.body);
    let truth = 6000.0 * 25.4 * 25.4 * 25.4;
    assert!((v - truth).abs() < 1e-7 * truth, "{v}");
    let from = text.find("<FileUnits>").unwrap();
    let to = text.find("<Product>").unwrap();
    let bare = format!("{}{}", &text[..from], &text[to..]);
    let m = read(&bare);
    assert!(m.bodies.is_empty());
    assert_eq!(m.skipped[0].why, Unread::Unit);
    let mut opts = ReadOptions::default();
    opts.assume_units = Some(Units::default());
    let m = run(|cx| model(bare.as_bytes(), &opts, cx)).unwrap();
    assert!((vol(&m.bodies[0].built.body) - 6000.0).abs() < 1e-3);
}

/// The other ways the schema has to state the same solids: a sphere without loops, and a shell
/// turned as a whole.
#[test]
fn other_ways_to_state_a_solid_are_the_same_solid() {
    let ball = plain("ball", &bodies::ball(&bodies::tilted(), 2.5));
    let from = ball.find("<LoopIds n=\"1\">").unwrap();
    let to = from + ball[from..].find("</LoopIds>").unwrap() + "</LoopIds>".len();
    let bare = format!("{}{}", &ball[..from], &ball[to..]);
    let v = vol(&read(&bare).bodies[0].built.body);
    assert!((v - truth("ball")).abs() < 1e-7 * v, "{v}");

    let pin = plain("cylinder", &bodies::cylinder(&bodies::tilted(), 2.0, 5.0));
    let shell = pin.find("<Shell ").unwrap();
    let turned = |text: &str| {
        text.replace("turned=\"false\"", "turned=\"x\"")
            .replace("turned=\"true\"", "turned=\"false\"")
            .replace("turned=\"x\"", "turned=\"true\"")
    };
    // Every face turned and the shell too: twice is not at all. The edges' uses stay.
    let faces = pin.find("<FaceSet").unwrap();
    let all = format!(
        "{}{}{}",
        &pin[..faces],
        turned(&pin[faces..shell]),
        pin[shell..].replacen("<Shell ", "<Shell turned=\"true\" ", 1)
    );
    let m = read(&all);
    as_written("turned shell", &m.bodies[0].built);
    let v = vol(&m.bodies[0].built.body);
    assert!((v - truth("cylinder")).abs() < 1e-7 * v, "{v}");
}

/// `turnedV` turns a surface's own normal over: the face then says the other side, and its loop
/// runs the other way round.
#[test]
fn a_surface_turned_by_its_parameters_is_the_same_solid() {
    let pin = plain("cylinder", &bodies::cylinder(&bodies::tilted(), 2.0, 5.0));
    let root = Node::read(&pin);
    let wall = root.named("Cylinder23")[0].id();
    let faces = root.named("Face");
    let face = faces
        .iter()
        .find(|f| f.at("Surface").ids() == [wall])
        .unwrap();
    let mut text = pin.replacen("<Cylinder23Core>", "<Cylinder23Core turnedV=\"true\">", 1);
    // Without the rest the face contradicts its loop, which the build sees and heals.
    let half = read(&text);
    let healed = |n: &Note| matches!(n, Note::TurnedFace { .. });
    assert!(half.bodies[0].built.notes.iter().any(healed));
    let tag = format!("<Face id=\"{}\" turned=\"false\"", face.id());
    assert!(text.contains(&tag));
    text = text.replacen(&tag, &tag.replace("false", "true"), 1);
    for l in face.at("LoopIds").ids() {
        let from = text.find(&format!("<Loop id=\"{l}\"")).unwrap();
        let from = from + text[from..].find("<CoEdge>").unwrap();
        let to = from + text[from..].find("</CoEdges>").unwrap();
        let mut uses: Vec<String> = text[from..to]
            .split_inclusive("</CoEdge>")
            .filter(|u| u.contains("<CoEdge>"))
            .map(|u| {
                if u.contains("turned=\"true\"") {
                    u.replace("turned=\"true\"", "turned=\"false\"")
                } else {
                    u.replace("turned=\"false\"", "turned=\"true\"")
                }
            })
            .collect();
        uses.reverse();
        text.replace_range(from..to, &uses.concat());
    }
    let m = read(&text);
    assert_eq!(m.skipped, []);
    as_written("turnedV", &m.bodies[0].built);
    let v = vol(&m.bodies[0].built.body);
    assert!((v - truth("cylinder")).abs() < 1e-7 * v, "{v}");
}

/// What a body or requirement refers to in vain is named, and the rest is read.
#[test]
fn what_cannot_be_read_is_named_and_the_rest_is_read() {
    let (a, b) = (block([0.0; 3], [1.0; 3]), block([5.0; 3], [2.0; 3]));
    let (text, entities) = text_of(&Part::new(
        "Two",
        vec![Body::new("a", &a), Body::new("b", &b)],
    ));
    let face = entities
        .iter()
        .find(|e| e.body == 0 && matches!(e.entity, Entity::Face(_)))
        .unwrap()
        .id;
    let other = entities
        .iter()
        .find(|e| e.body == 1 && matches!(e.entity, Entity::Face(_)))
        .unwrap()
        .id;
    // The second body's shell names a face of the first.
    let shell = text.rfind("<Shell ").unwrap();
    let (one, two) = text.split_at(shell);
    let stolen = two.replacen(&format!("<Id>{other}</Id>"), &format!("<Id>{face}</Id>"), 1);
    let m = read(&format!("{one}{stolen}"));
    assert_eq!(m.bodies.len(), 1);
    assert_eq!(m.skipped.len(), 1);
    assert_eq!(m.skipped[0].element, "Body");
    assert_eq!(m.skipped[0].why, Unread::Shared(face));

    let change = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        let m = read(&text.replacen(from, to, 1));
        assert_eq!((m.bodies.len(), m.skipped.len()), (1, 1), "{from}");
        m.skipped[0].why.clone()
    };
    assert_eq!(
        change("<Surface>\n", "<Surface><Id>4000000</Id>\n"),
        Unread::Reference(4_000_000)
    );
    assert_eq!(change("<StartPoint>", "<StartPoint>1 "), Unread::Number);
    assert_eq!(change("<StartPoint>", "<StartPoint>INF "), Unread::Number);
    assert_eq!(change("<DirU>1 0 0", "<DirU>0 0 0"), Unread::Degenerate);
    let binary = plain("patch", &bodies::patch());
    let binary = binary
        .replacen("<CPs ", "<CPsBinary ", 1)
        .replacen("</CPs>", "</CPsBinary>", 1);
    let m = read(&binary);
    assert!(m.bodies.is_empty());
    // The curves of the sheet's edges come first, or its net.
    assert_eq!(m.skipped[0].why, Unread::Binary);
}

/// A spline whose numbers do not fit together is refused before anything is made of them.
#[test]
fn a_spline_that_does_not_fit_together_is_refused() {
    let text = plain("patch", &bodies::patch());
    for (from, to) in [
        ("<OrderV>2", "<OrderV>4000000000"),
        ("<OrderV>2", "<OrderV>1"),
        ("<OrderU>3", "<OrderU>2"),
        (">0 0 1 1</KnotsV>", ">0 1 0 1</KnotsV>"),
        (">0 0 1 1</KnotsV>", ">0 0 1</KnotsV>"),
        (">1 2 1 1 2 1</Weights>", ">1 2 1 1 -2 1</Weights>"),
        (">1 2 1 1 2 1</Weights>", ">1 2 1 1 2</Weights>"),
    ] {
        assert!(text.contains(from), "{from}");
        let m = read(&text.replacen(from, to, 1));
        assert_eq!(m.skipped[0].why, Unread::Spline, "{to}");
    }
}

/// No damage makes the reader panic, and a document cut off is refused.
#[test]
fn damaged_models_are_refused_or_read_and_never_panic() {
    let body = bodies::plate();
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(requirements(&body));
    let text = text_of(&part).0;
    let bytes = text.as_bytes();
    let read = |b: &[u8]| run(|cx| model(b, &ReadOptions::default(), cx));
    for n in (0..text.trim_end().len()).step_by(997) {
        assert!(read(&bytes[..n]).is_err(), "{n}");
    }
    let mut rng = scx_num::hash::Rng::new(0x5149_4601);
    let mut readable = 0;
    for _ in 0..300 {
        let mut b = bytes.to_vec();
        for _ in 0..1 + rng.next_u64() % 4 {
            let at = (rng.next_u64() % b.len() as u64) as usize;
            if let Some(k) = (at..b.len()).find(|k| b[*k].is_ascii_digit()) {
                b[k] = b"0123456789"[(rng.next_u64() % 10) as usize];
            }
        }
        readable += usize::from(read(&b).is_ok());
    }
    assert!(readable > 100, "{readable}");
}

/// Groups that hold each other end, and a feature that names nothing is no feature.
#[test]
fn groups_in_a_circle_end() {
    let body = bodies::plate();
    let mut r = requirements(&body);
    r.marks.clear();
    r.pmi.dimensions.retain(|d| {
        matches!(
            d.measured,
            Measured::Size {
                size: Size::Thickness,
                ..
            }
        )
    });
    r.pmi.tolerances.clear();
    r.pmi.targets.clear();
    r.pmi.datums.clear();
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(r);
    let text = text_of(&part).0;
    let from = text.find("<GroupFeatureNominal id=\"").unwrap();
    let id: String = text[from..]
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    let list = from + text[from..].find("<FeatureNominalIds n=\"2\">").unwrap();
    let mut own = text.clone();
    own.insert_str(
        list + "<FeatureNominalIds n=\"2\">".len(),
        &format!("<Id>{id}</Id>"),
    );
    let m = read(&own);
    assert_eq!(m.skipped, []);
    assert_eq!(m.requirements.pmi.dimensions.len(), 1);
}

#[test]
fn what_is_no_model_is_refused_by_name() {
    let e = run(|cx| model(b"<a/>", &ReadOptions::default(), cx)).unwrap_err();
    assert_eq!(e, ReadError::NotQif);
    assert_eq!(e.kind(), ErrorKind::Refused);
    // A plan alone has no part.
    let text = format!(
        "<QIFDocument xmlns=\"http://qifstandards.org/xsd/qif3\" versionQIF=\"3.0.0\" idMax=\"1\">\
         <QPId>{}</QPId><Rules/></QIFDocument>",
        document()
    );
    let m = read(&text);
    assert!(m.bodies.is_empty() && m.uuid.is_none());
    assert_eq!(m.passed_over, ["Rules"]);
    assert_eq!(Uuid::new(document().as_str()).unwrap(), m.document);
}

/// A cone stated from its wide end, which this crate never writes, is the same cone.
#[test]
fn a_cone_that_narrows_along_its_axis_is_the_same_cone() {
    let text = plain("frustum", &bodies::cone(&bodies::tilted(), [3.0, 1.0], 4.0));
    let root = Node::read(&text);
    let c = root.named("Cone23Core")[0];
    let number = |n: &str| c.at(n).number();
    let (o, z) = (
        c.at("Axis/AxisPoint").point(),
        c.at("Axis/Direction").point(),
    );
    let far = [0, 1, 2].map(|i| o[i] + number("Length") * z[i]);
    let list = |v: V| format!("{} {} {}", v[0], v[1], v[2]);
    let mut turned = text.clone();
    for (name, own, new) in [
        ("AxisPoint", &c.at("Axis/AxisPoint").text, list(far)),
        (
            "Direction",
            &c.at("Axis/Direction").text,
            list(z.map(|x| -x)),
        ),
        (
            "DiameterBottom",
            &c.at("DiameterBottom").text,
            c.at("DiameterTop").text.clone(),
        ),
        (
            "DiameterTop",
            &c.at("DiameterTop").text,
            c.at("DiameterBottom").text.clone(),
        ),
    ] {
        let from = format!("<{name}>{own}</{name}>");
        assert!(turned.contains(&from), "{from}");
        turned = turned.replacen(&from, &format!("<{name}>{new}</{name}>"), 1);
    }
    let m = read(&turned);
    as_written("narrowing", &m.bodies[0].built);
    let v = vol(&m.bodies[0].built.body);
    assert!((v - truth("frustum")).abs() < 1e-7 * v, "{v}");
}

/// Limits come as deviations from the target, a unit of a value's own is followed, and what a
/// record has no place for is named beside it.
#[test]
fn other_ways_to_state_a_requirement_are_the_same_requirement() {
    let body = bodies::plate();
    let mut r = requirements(&body);
    r.marks.clear();
    r.pmi.dimensions.truncate(1);
    r.pmi
        .tolerances
        .retain(|t| t.kind == ToleranceKind::Position);
    r.pmi.targets.clear();
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(r);
    let text = text_of(&part).0;
    let change = |all: &[(&str, &str)]| {
        let mut t = text.clone();
        for (from, to) in all {
            assert!(t.contains(from), "{from}");
            t = t.replacen(from, to, 1);
        }
        read(&t)
    };
    let deviations = |m: &Model| match m.requirements.pmi.dimensions[0].limits {
        Some(Limits::Deviations { upper, lower }) => (upper, lower),
        ref other => panic!("{other:?}"),
    };
    let m = change(&[
        ("<MaxValue>0.05", "<MaxValue>8.05"),
        ("<MinValue>-0.02", "<MinValue>7.98"),
        ("<DefinedAsLimit>false", "<DefinedAsLimit>true"),
    ]);
    let (upper, lower) = deviations(&m);
    assert!((upper - 0.05).abs() < 1e-12 && (lower + 0.02).abs() < 1e-12);

    let m = change(&[(
        "<MaterialCondition>MAXIMUM</MaterialCondition>",
        "<MaterialCondition>MAXIMUM</MaterialCondition>\
         <ProjectedToleranceZoneValue>5</ProjectedToleranceZoneValue>",
    )]);
    assert_eq!(m.requirements.pmi.tolerances.len(), 1);
    assert_eq!(m.skipped.len(), 1);
    assert_eq!(m.skipped[0].element, "ProjectedToleranceZoneValue");

    // What says something else than any record can is not read at all.
    for (from, to) in [
        (
            "<MaterialCondition>MAXIMUM",
            "<MaterialCondition>MAXIMUM_RPR",
        ),
        ("<ToleranceValue>0.1", "<ToleranceValue>-0.1"),
        (
            "<ToleranceValue>0.1",
            "<ToleranceValue linearUnit=\"inch\">0.1",
        ),
    ] {
        let m = change(&[(from, to)]);
        assert!(m.requirements.pmi.tolerances.is_empty(), "{to}");
        assert_eq!(m.requirements.pmi.dimensions.len(), 1);
        assert_eq!(m.skipped[0].element, "PositionCharacteristicNominal");
    }
}

/// Many requirements on one element of many children end: what is followed counts, and what is
/// beyond the bound is named.
#[test]
fn many_requirements_on_one_large_definition_end() {
    let body = bodies::plate();
    let mut r = requirements(&body);
    r.marks.clear();
    r.pmi.datums.clear();
    r.pmi.targets.clear();
    r.pmi.tolerances.clear();
    r.pmi.dimensions.truncate(1);
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(r);
    let text = text_of(&part).0;
    // The definition gets twenty thousand empty children, the nominal ten thousand copies.
    let filler = "<Description/>".repeat(20_000);
    let text = text.replacen("<Tolerance>", &format!("{filler}<Tolerance>"), 1);
    let from = text.find("<DiameterCharacteristicNominal ").unwrap();
    let end = "</DiameterCharacteristicNominal>";
    let to = from + text[from..].find(end).unwrap() + end.len();
    let one = &text[from..to];
    let id = one.split('"').nth(1).unwrap();
    let many: String = (100_000..110_000)
        .map(|n| one.replacen(&format!("\"{id}\""), &format!("\"{n}\""), 1))
        .collect();
    let m = read(&format!("{}{many}{}", &text[..to], &text[to..]));
    let dimensions = m.requirements.pmi.dimensions.len();
    assert!(dimensions > 1000 && dimensions < 10_000, "{dimensions}");
    assert_eq!(dimensions + m.skipped.len(), 10_001);
    assert!(m.skipped.iter().all(|s| s.why == Unread::Limit));
}

/// A datum without its feature is not read, and then neither is what refers to it: every letter
/// of a record read is a datum's of the same part.
#[test]
fn what_refers_to_a_datum_that_is_not_read_is_not_read() {
    let body = bodies::plate();
    let part = Part::new("Plate", vec![Body::new("Plate", &body)]).requiring(requirements(&body));
    let text = text_of(&part).0;
    let label = text.find("<DatumLabel>A</DatumLabel>").unwrap();
    let from = label + text[label..].find("<FeatureNominalIds").unwrap();
    let end = "</FeatureNominalIds>";
    let to = from + text[from..].find(end).unwrap() + end.len();
    let m = read(&format!("{}{}", &text[..from], &text[to..]));
    let pmi = &m.requirements.pmi;
    let letters: Vec<&str> = pmi.datums.iter().map(|d| d.letters.as_str()).collect();
    assert_eq!(letters, ["B", "C"]);
    assert!(pmi.targets.is_empty());
    // The four forms have no datum, and every other tolerance has A.
    assert_eq!(pmi.tolerances.len(), 4);
    assert!(pmi.tolerances.iter().all(|t| t.kind.takes_no_datums()));
    assert_eq!(pmi.dimensions.len(), 8);
    // The datum, its four targets, eleven tolerances.
    assert_eq!(m.skipped.len(), 16);
    // What is read can be written.
    let again = Part::new("Plate", vec![Body::new("Plate", &m.bodies[0].built.body)])
        .requiring(m.requirements.clone());
    text_of(&again);
}
