// Written for solidcorex. Apache-2.0.
//! Writing: what is read back is what was written, and what cannot be is refused.

use std::sync::Arc;

use scx_brep::op::PlainCx;
use scx_brep::{Brep, Document};
use scx_mass::RelAccuracy;
use scx_num::frame::Frame;
use scx_p21::Exchange;
use scx_p21::part42::geom::{Curve, Placement, Surface, Vector};
use scx_p21::protocol::Ap242Edition;
use scx_step::composite::validation::{Outcome, Quantity, areas, compare};
use scx_step::composite::{
    Basis, Composites, Outline, PlyKind, Segment, ShapeKind, TableKind, read,
};
use scx_step::write::composite::{
    Angle, Composite, Ply, PlyShape, Record, Rosette, Sequence, Stock, Table,
};
use scx_step::write::{
    Body, Child, CompositeCause, Element, Need, Omitted, Part, WriteError, WriteOptions,
    plan_composite, write, write_composite,
};
use scx_step::{ReadOptions, build_body, import};

use super::file::{FOUR, File, Layer, plate};

/// A sheet of 200 × 100 mm at height `z`.
fn sheet(z: f64) -> Brep {
    let mut f = File::new();
    let model = f.sheet([200.0, 100.0], z);
    let (_, d) = f.product("sheet", "part");
    let rep = f.add(format!(
        "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#{model}),#4)"
    ));
    f.shape(d, rep);
    let doc = Document::default();
    let ex = f.exchange();
    let mut built = import(&ex, &ReadOptions::default(), &mut PlainCx::new().cx(&doc)).unwrap();
    built.built.remove(0).body
}

/// A block of 200 × 100 × 10 mm.
fn block() -> Brep {
    let doc = Document::default();
    let mut plain = PlainCx::new();
    let made = scx_make::block(
        &Frame::WORLD,
        [200.0, 100.0, 10.0].map(scx_num::units::Length::from_mm),
        &mut plain.cx(&doc),
    );
    made.unwrap().body
}

const UP: Placement = Placement {
    origin: [0.0; 3],
    axis: Some([0.0, 0.0, 1.0]),
    ref_direction: Some([1.0, 0.0, 0.0]),
};

fn laid(b: &Brep) -> PlyShape<'_> {
    PlyShape {
        kind: ShapeKind::Laid,
        manufacturing: false,
        bodies: vec![b],
        curves: Vec::new(),
    }
}

/// The four plies of the issue, each on its own sheet, for part 0.
fn four(sheets: &[Brep]) -> Composite<'_> {
    let angles = [(0.0_f64, "0"), (45.0, "45"), (-45.0, "-45"), (90.0, "90")];
    let names = ["P1", "P2", "P3", "P4"];
    let plies = sheets
        .iter()
        .zip(angles)
        .zip(names)
        .map(|((b, (degrees, name)), ply)| Ply {
            material: Some(0),
            thickness: Some(0.125),
            angle: Some(Angle {
                radians: degrees.to_radians(),
                name,
                rosette: 0,
            }),
            shapes: vec![laid(b)],
            ..Ply::new(PlyKind::Ply, ply)
        })
        .collect();
    Composite {
        materials: vec![Stock {
            id: "M1",
            name: "carbon tape",
            category: "filament_assembly",
            density: Some(1.6),
        }],
        rosettes: vec![Rosette {
            name: "main",
            basis: Basis::Placement(UP),
        }],
        plies,
        tables: vec![Table {
            part: 0,
            kind: TableKind::Ply,
            name: "table 1",
            description: "",
            sequences: (0..4)
                .map(|i| Sequence {
                    name: ["S1", "S2", "S3", "S4"][i],
                    entries: vec![i],
                })
                .collect(),
            thickness: None,
            base: Some((Surface::Plane { position: UP }, [0.0, 0.0, 1.0])),
            rosettes: vec![0],
        }],
    }
}

fn sheets() -> Vec<Brep> {
    (0..4).map(|i| sheet(0.125 * f64::from(i))).collect()
}

/// Whatever does not write refuses the file: these tests are to see all of it written.
fn strict() -> WriteOptions {
    WriteOptions::default().refusing_unwritable()
}

/// One part, `plate`, with the body `b`.
fn parts(b: &Brep) -> Vec<Part<'_>> {
    vec![Part {
        name: "plate",
        bodies: vec![Body::new("plate", b)],
        ..Part::default()
    }]
}

fn written(
    parts: &[Part<'_>],
    c: &Composite<'_>,
    opts: &WriteOptions,
) -> Result<Exchange, WriteError> {
    let doc = Document::default();
    let w = write_composite(parts, 0, c, opts, &mut PlainCx::new().cx(&doc))?;
    let text = w.into_parts().0.text;
    Ok(scx_p21::parse(&text).unwrap().exchange)
}

fn cause(c: &Composite<'_>) -> CompositeCause {
    let b = sheet(0.0);
    match written(&parts(&b), c, &strict()) {
        Err(WriteError::Composite { cause }) => cause,
        other => panic!("{other:?}"),
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Every value the file states of its layers is what is read of them.
fn all_match(ex: &Exchange, c: &Composites) -> usize {
    let doc = Document::default();
    let measured = areas(
        ex,
        c,
        &ReadOptions::default(),
        RelAccuracy::new(1e-6).unwrap(),
        &mut PlainCx::new().cx(&doc),
    );
    let answers = compare(ex, c, &measured);
    for a in &answers {
        assert_eq!(a.outcome, Outcome::Matches, "{a}");
    }
    answers.len()
}

#[test]
fn four_plies_come_back() {
    let sheets = sheets();
    let b = sheet(0.0);
    let ex = written(&parts(&b), &four(&sheets), &strict()).unwrap();
    let c = read(&ex, &ReadOptions::default());
    assert_eq!((&c.unread[..], &c.faults[..]), (&[][..], &[][..]));
    let t = &c.tables[0];
    assert_eq!((t.kind, t.name.as_str()), (TableKind::Ply, "table 1"));
    assert_eq!(t.sequences.len(), 4);
    assert!(near(t.thickness.unwrap(), 0.5));
    let base = t.base_surface.as_ref().unwrap();
    assert_eq!(base.side, Some([0.0, 0.0, 1.0]));
    let of: Vec<_> = c
        .entries(t)
        .map(|p| {
            let o = c.orientation(t, p).unwrap();
            (p.name.as_str(), o.name.as_str(), o.angle, p.thickness)
        })
        .collect();
    let degrees = |d: f64| d.to_radians();
    assert_eq!(
        of,
        [
            ("P1", "0", 0.0, Some(0.125)),
            ("P2", "45", degrees(45.0), Some(0.125)),
            ("P3", "-45", degrees(-45.0), Some(0.125)),
            ("P4", "90", degrees(90.0), Some(0.125)),
        ]
    );
    let m = &c.materials[0];
    assert_eq!(
        (m.id.as_str(), m.name.as_str(), m.category.as_str()),
        ("M1", "carbon tape", "filament_assembly")
    );
    assert!(near(m.density.unwrap(), 1.6));
    assert_eq!(c.rosettes[0].name, "main");
    // Eight values of the part, six of the table, one of each sequence.
    assert_eq!(all_match(&ex, &c), 8 + 6 + 4);
    let area = compare(&ex, &c, &std::collections::BTreeMap::new());
    assert!(area.iter().any(|a| a.quantity == Quantity::PlyArea));
    let read = scx_step::read(&ex, &ReadOptions::default()).unwrap();
    assert_eq!((read.products.parts.len(), read.bodies.len()), (1, 1));
    // The practice's identification, and the edition it is for.
    let said = ex.header.file_description().unwrap().description;
    assert_eq!(
        said,
        ["CAx-IF Rec.Pracs.---Composite Materials---4.4---2025-12-03"]
    );
    assert!(ex.header.schemas()[0].contains("10303 442 7 1 4"));
}

/// An earlier edition does not hold layers: asked for by name it is written without them, each
/// table listed, or refused where nothing may be left out.
#[test]
fn an_earlier_edition_has_no_layers() {
    let sheets = sheets();
    let b = sheet(0.0);
    let c = four(&sheets);
    let doc = Document::default();
    for asked in [
        Ap242Edition::First,
        Ap242Edition::Second,
        Ap242Edition::Third,
    ] {
        let cause = CompositeCause::Edition {
            first: Ap242Edition::Fourth,
        };
        let opts = WriteOptions::default().in_edition(asked);
        let w = write_composite(&parts(&b), 0, &c, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
        assert_eq!((w.edition, &w.needing[..]), (asked, &[][..]));
        let omitted = Omitted::Composite {
            record: Record::Table(0),
            cause: cause.clone(),
        };
        assert_eq!(w.omitted, [(0, omitted)]);
        // Byte for byte the file of the part alone.
        let plain = write(&parts(&b), 0, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
        assert_eq!(w.into_parts().0.text, plain.into_parts().0.text);

        let e = written(&parts(&b), &c, &opts.refusing_unwritable()).unwrap_err();
        assert_eq!(e, WriteError::Composite { cause });
        assert_eq!(e.name(), "step_composite_edition");
        let line = e.one_line().to_string();
        assert!(line.contains("needs edition 4 of AP242"), "{line}");
    }
}

/// With no edition named the file is in the fourth, for the tables alone.
#[test]
fn layers_take_the_file_to_edition_4() {
    let sheets = sheets();
    let b = sheet(0.0);
    let c = four(&sheets);
    let doc = Document::default();
    let opts = WriteOptions::default();
    let w = write_composite(&parts(&b), 0, &c, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    let need = Need {
        element: Element::Table { table: 0 },
        first: Ap242Edition::Fourth,
    };
    assert_eq!(
        (w.edition, &w.needing[..]),
        (Ap242Edition::Fourth, &[need][..])
    );
    assert_eq!(w.omitted, []);
    let plan = plan_composite(&parts(&b), 0, &c, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    assert_eq!(
        (plan.edition, plan.needing, plan.omitted),
        (w.edition, w.needing.clone(), vec![])
    );
}

/// With no layers the file is the one [`write`] gives, in any edition.
#[test]
fn no_layers_change_nothing() {
    let b = sheet(0.0);
    let doc = Document::default();
    let opts = WriteOptions::default();
    let text = |w: scx_step::write::Written| w.into_parts().0.text;
    let plain = write(&parts(&b), 0, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    let none = Composite::default();
    let with = write_composite(&parts(&b), 0, &none, &opts, &mut PlainCx::new().cx(&doc));
    assert_eq!(text(plain), text(with.unwrap()));
}

/// Four bases, a core drawn as a solid, a laminate as a layer, two zones that share plies, and
/// a ply of pieces.
#[test]
fn a_composite_assembly_with_everything() {
    let (skin, ply_sheet, core) = (sheet(0.0), sheet(0.0), block());
    let line = |to: [f64; 3]| Curve::Polyline(vec![[0.0; 3], to]);
    let along = |curve: Curve, same_sense| Segment {
        curve: Arc::new(curve),
        same_sense,
    };
    let outline = |segments| Outline {
        entity: 0,
        segments,
    };
    let guide = outline(vec![
        along(line([10.0, 0.0, 0.0]), false),
        along(line([0.0, 10.0, 0.0]), true),
    ]);
    let axis = Curve::Line {
        origin: [5.0, 0.0, 0.0],
        vector: Vector {
            orientation: [0.0, 0.0, 1.0],
            magnitude: 1.0,
            scale: [1.0; 3],
        },
    };
    let bases = [
        Basis::Placement(UP),
        Basis::Curve {
            curve: Arc::new(guide.clone()),
            offset: 0.25,
            reverse: true,
        },
        Basis::Cylinder(Arc::new(outline(vec![along(axis, true)]))),
        Basis::Radial(UP),
    ];
    let at = |rosette, radians| {
        Some(Angle {
            radians,
            name: "",
            rosette,
        })
    };
    let ply = |name, rosette, radians| Ply {
        material: Some(0),
        thickness: Some(0.125),
        angle: at(rosette, radians),
        shapes: vec![
            laid(&ply_sheet),
            PlyShape {
                kind: ShapeKind::OuterEdge,
                manufacturing: false,
                bodies: Vec::new(),
                curves: vec![guide.clone()],
            },
        ],
        ..Ply::new(PlyKind::Ply, name)
    };
    let seq = |name, entries| Sequence { name, entries };
    let table = |part, kind, description, sequences| Table {
        part,
        kind,
        name: "t",
        description,
        sequences,
        thickness: None,
        base: None,
        rosettes: Vec::new(),
    };
    let zone = |name, plies: &[usize]| {
        let q = plies.iter().map(|&p| seq("", vec![p])).collect();
        table(0, TableKind::Thickness, name, q)
    };
    let mut c = Composite {
        materials: vec![
            Stock {
                name: "tape",
                category: "filament_assembly",
                ..Stock::default()
            },
            Stock {
                name: "foam",
                category: "stock_core",
                ..Stock::default()
            },
        ],
        rosettes: bases
            .iter()
            .map(|b| Rosette {
                name: "",
                basis: b.clone(),
            })
            .collect(),
        plies: vec![
            ply("A", 1, 0.5),
            Ply {
                material: Some(1),
                thickness: Some(10.0),
                shapes: vec![laid(&core)],
                ..Ply::new(PlyKind::Core, "core")
            },
            Ply {
                pieces: vec![4, 5],
                ..ply("B", 2, 0.5)
            },
            Ply {
                part: Some(1),
                ..Ply::new(PlyKind::Laminate, "")
            },
            Ply::new(PlyKind::Ply, "B1"),
            Ply::new(PlyKind::Ply, "B2"),
            ply("S", 3, 0.0),
        ],
        tables: vec![
            table(
                0,
                TableKind::CompositeAssembly,
                "",
                vec![
                    seq("1", vec![0]),
                    seq("2", vec![1]),
                    seq("3", vec![2]),
                    seq("4", vec![3]),
                ],
            ),
            table(1, TableKind::Ply, "", vec![seq("1", vec![6])]),
            zone("Zone 1", &[0, 1, 2]),
            zone("Zone 2", &[0, 2]),
        ],
    };
    // No ply's angle names the first basis: the table does.
    c.tables[0].rosettes = vec![0];
    let parts = vec![
        Part {
            name: "panel",
            bodies: vec![Body::new("panel", &skin)],
            ..Part::default()
        },
        Part {
            name: "skin",
            ..Part::default()
        },
    ];
    let ex = written(&parts, &c, &strict()).unwrap();
    let back = read(&ex, &ReadOptions::default());
    assert_eq!((&back.unread[..], &back.faults[..]), (&[][..], &[][..]));
    let names = |t: usize| -> Vec<&str> {
        let t = &back.tables[t];
        back.entries(t).map(|p| p.name.as_str()).collect()
    };
    assert_eq!(names(0), ["A", "core", "B", "skin"]);
    assert_eq!(names(1), ["S"]);
    assert_eq!(names(2), ["A", "core", "B"]);
    assert_eq!(names(3), ["A", "B"]);
    let thick: Vec<f64> = back.tables.iter().filter_map(|t| t.thickness).collect();
    for (got, want) in thick.iter().zip([10.375, 0.125, 10.25, 0.25]) {
        assert!(near(*got, want), "{thick:?}");
    }
    assert_eq!(thick.len(), 4);
    for (r, b) in back.rosettes.iter().zip(&bases) {
        let (Basis::Curve { curve: a, .. }, Basis::Curve { curve: b, .. }) = (&r.basis, b) else {
            continue;
        };
        assert_eq!(a.segments, b.segments);
    }
    let shape = |b: &Basis| match b {
        Basis::Placement(p) => format!("placement {p:?}"),
        Basis::Radial(p) => format!("radial {p:?}"),
        Basis::Curve {
            curve,
            offset,
            reverse,
        } => format!("curve {:?} {offset} {reverse}", curve.segments),
        Basis::Cylinder(c) => format!("cylinder {:?}", c.segments),
        other => format!("{other:?}"),
    };
    let got: Vec<_> = back.rosettes.iter().map(|r| shape(&r.basis)).collect();
    let mut want: Vec<_> = bases.iter().map(shape).collect();
    let mut sorted = got.clone();
    want.sort();
    sorted.sort();
    assert_eq!(sorted, want);
    let b = back.plies.iter().find(|p| p.name == "B").unwrap();
    let pieces: Vec<_> = b
        .pieces
        .iter()
        .map(|&p| back.plies[p].name.as_str())
        .collect();
    assert_eq!(pieces, ["B1", "B2"]);
    assert_eq!(b.shapes[1].kind, ShapeKind::OuterEdge);
    assert_eq!(b.shapes[1].curves[0].segments, guide.segments);
    // The core is a solid of its own volume.
    let core = back.plies.iter().find(|p| p.kind == PlyKind::Core).unwrap();
    let doc = Document::default();
    let solid = build_body(
        &ex,
        &core.shapes[0].bodies[0],
        &ReadOptions::default(),
        &mut PlainCx::new().cx(&doc),
    );
    assert!(solid.unwrap().body.faces().len() == 6);
    all_match(&ex, &back);
    let read = scx_step::read(&ex, &ReadOptions::default()).unwrap();
    assert_eq!((read.products.parts.len(), read.bodies.len()), (1, 1));
}

#[test]
fn a_percentage_table_comes_back() {
    let share = |name, percentage| Ply {
        percentage: Some(percentage),
        ..Ply::new(PlyKind::Percentage, name)
    };
    let c = Composite {
        plies: vec![share("0", 60.0), share("90", 40.0)],
        tables: vec![Table {
            part: 0,
            kind: TableKind::Percentage,
            name: "shares",
            description: "",
            sequences: vec![Sequence {
                name: "",
                entries: vec![0, 1],
            }],
            thickness: Some(2.0),
            base: None,
            rosettes: Vec::new(),
        }],
        ..Composite::default()
    };
    let b = sheet(0.0);
    let ex = written(&parts(&b), &c, &strict()).unwrap();
    let back = read(&ex, &ReadOptions::default());
    assert_eq!(back.unread, []);
    let t = &back.tables[0];
    assert_eq!((t.kind, t.thickness), (TableKind::Percentage, Some(2.0)));
    let shares: Vec<_> = back
        .entries(t)
        .map(|p| (p.name.as_str(), p.percentage))
        .collect();
    assert_eq!(shares, [("0", Some(60.0)), ("90", Some(40.0))]);
    all_match(&ex, &back);
    let read = scx_step::read(&ex, &ReadOptions::default()).unwrap();
    assert_eq!(read.products.parts.len(), 1);
}

#[test]
fn an_assembly_keeps_its_parts() {
    let sheets = sheets();
    let b = sheet(0.0);
    let mut parts = parts(&b);
    parts.push(Part {
        name: "wing",
        children: vec![Child {
            part: 0,
            placement: Frame::WORLD,
            name: "",
        }],
        ..Part::default()
    });
    let doc = Document::default();
    let c = four(&sheets);
    let w = write_composite(&parts, 1, &c, &strict(), &mut PlainCx::new().cx(&doc)).unwrap();
    let ex = w.into_parts().0.exchange;
    let read = scx_step::read(&ex, &ReadOptions::default()).unwrap();
    let names: Vec<_> = read
        .products
        .parts
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["plate", "wing"]);
    assert_eq!(read.products.instances.len(), 2);
}

/// Why `base` with `change` made to it is refused.
fn refused<'a>(base: &Composite<'a>, change: impl FnOnce(&mut Composite<'a>)) -> CompositeCause {
    let mut c = base.clone();
    change(&mut c);
    cause(&c)
}

/// Each way a composite would not come back as it was given.
#[test]
fn what_would_not_come_back_is_refused() {
    let sheets = sheets();
    let base = four(&sheets);
    let first = base.tables[0].clone();
    let zone = move |entries: &[usize]| Table {
        kind: TableKind::Thickness,
        description: "zone",
        sequences: entries
            .iter()
            .map(|&p| Sequence {
                name: "",
                entries: vec![p],
            })
            .collect(),
        ..first.clone()
    };
    type C = CompositeCause;
    assert_eq!(
        refused(&base, |c| c.plies[1].material = Some(9)),
        C::BadReference { ply: 1 }
    );
    assert_eq!(
        refused(&base, |c| c.tables[0].part = 7),
        C::BadTable { table: 0 }
    );
    assert_eq!(
        refused(&base, |c| c.plies[1].kind = PlyKind::Core),
        C::Mismatch { table: 0 }
    );
    assert_eq!(
        refused(&base, |c| c.tables.extend([zone(&[0]), zone(&[1])])),
        C::Zone { table: 2 }
    );
    assert_eq!(
        refused(&base, |c| c.tables.push(zone(&[0, 1, 0]))),
        C::Repeated { ply: 0 }
    );
    assert_eq!(
        refused(&base, |c| c.plies[0].pieces = vec![1]),
        C::Repeated { ply: 1 }
    );
    assert_eq!(
        refused(&base, |c| {
            c.tables[0].sequences.pop();
        }),
        C::Unused
    );
    assert!(matches!(
        refused(&base, |c| c.plies[0].thickness = Some(f64::NAN)),
        C::NotANumber { .. }
    ));
    assert_eq!(
        refused(&base, |c| c.rosettes[0].basis = Basis::Unread),
        C::Basis { rosette: 0 }
    );
    assert_eq!(
        refused(&base, |c| c.plies[2].shapes[0].bodies.clear()),
        C::Shape { ply: 2 }
    );
    // A laminate that is a layer of itself.
    let mut c = base.clone();
    c.plies[0] = Ply {
        part: Some(0),
        ..Ply::new(PlyKind::Laminate, "")
    };
    c.tables[0].kind = TableKind::CompositeAssembly;
    let b = sheet(0.0);
    let e = written(&parts(&b), &c, &strict()).unwrap_err();
    assert_eq!(e, WriteError::Recursive);
}

/// What the test file of the reader says is what the writer says.
#[test]
fn the_figures_file_and_the_writers_agree() {
    let sheets = sheets();
    let b = sheet(0.0);
    let ex = written(&parts(&b), &four(&sheets), &strict()).unwrap();
    let ours = read(&ex, &ReadOptions::default());
    let theirs = plate("PLY_LAMINATE", &FOUR, 0.0).file.composites();
    let of = |c: &Composites| {
        let t = &c.tables[0];
        c.entries(t)
            .map(|p| {
                let angle = c.orientation(t, p).unwrap().angle;
                let degrees = (angle.to_degrees() * 1e6).round() / 1e6;
                let shape = (p.shapes[0].kind, p.shapes[0].bodies.len());
                (p.name.clone(), p.kind, p.thickness, degrees, shape)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(of(&ours), of(&theirs));
}

/// A table that does not write goes whole, with the tables its part is a layer of, and with the
/// plies, materials and bases that only they have. The others are the file they are alone.
#[test]
fn a_table_left_out_takes_only_what_rests_on_it() {
    let sheets = sheets();
    let b = sheet(0.0);
    let mut c = four(&sheets);
    let ply = |name, thickness| Ply {
        thickness: Some(thickness),
        ..Ply::new(PlyKind::Ply, name)
    };
    c.materials.push(Stock {
        name: "of the lost ply",
        ..Stock::default()
    });
    c.plies.extend([
        Ply {
            material: Some(1),
            ..ply("bad", f64::INFINITY)
        },
        Ply {
            part: Some(1),
            ..Ply::new(PlyKind::Laminate, "")
        },
        ply("loose", 1.0),
    ]);
    let table = |part, kind, plies: &[usize]| Table {
        part,
        kind,
        name: "",
        description: "",
        sequences: plies
            .iter()
            .map(|&p| Sequence {
                name: "",
                entries: vec![p],
            })
            .collect(),
        thickness: None,
        base: None,
        rosettes: Vec::new(),
    };
    c.tables
        .push(table(0, TableKind::CompositeAssembly, &[0, 5]));
    c.tables.push(table(1, TableKind::Ply, &[4]));
    let mut parts = parts(&b);
    parts.push(Part {
        name: "skin",
        ..Part::default()
    });
    let doc = Document::default();
    let opts = WriteOptions::default();
    let w = write_composite(&parts, 0, &c, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    let left = |part, record, cause| (part, Omitted::Composite { record, cause });
    let value = f64::INFINITY;
    assert_eq!(
        w.omitted,
        [
            left(1, Record::Table(2), CompositeCause::NotANumber { value }),
            left(
                0,
                Record::Table(1),
                CompositeCause::LaminateLeftOut { table: 2 }
            ),
            left(0, Record::Ply(6), CompositeCause::Unused),
        ]
    );
    let plan = plan_composite(&parts, 0, &c, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    assert_eq!(plan.omitted, w.omitted);
    let text = w.into_parts().0.text;
    let alone = four(&sheets);
    let alone = write_composite(&parts, 0, &alone, &opts, &mut PlainCx::new().cx(&doc)).unwrap();
    assert_eq!(text, alone.into_parts().0.text);
}

/// A zone of no description among others, or over a ply of pieces, would not be told apart.
#[test]
fn a_zone_needs_a_description_of_its_own() {
    let sheets = sheets();
    let base = four(&sheets);
    let zone = |description, plies: &[usize]| Table {
        kind: TableKind::Thickness,
        description,
        sequences: plies
            .iter()
            .map(|&p| Sequence {
                name: "",
                entries: vec![p],
            })
            .collect(),
        ..four(&[]).tables.remove(0)
    };
    let mut c = base.clone();
    c.tables.extend([zone("", &[0, 1]), zone("b", &[0, 2])]);
    assert_eq!(cause(&c), CompositeCause::Zone { table: 2 });
    let mut c = base.clone();
    c.plies.push(Ply::new(PlyKind::Ply, "piece"));
    c.plies[0].pieces = vec![4];
    c.tables.push(zone("", &[0, 1]));
    assert_eq!(cause(&c), CompositeCause::Zone { table: 1 });
    // Alone, or each with one, they come back.
    let b = sheet(0.0);
    let mut c = base.clone();
    c.tables.push(zone("", &[0, 1]));
    let ex = written(&parts(&b), &c, &strict()).unwrap();
    assert_eq!(read(&ex, &ReadOptions::default()).tables.len(), 2);
}

/// What a laminate says, without the ids of the file it is in and in a form that compares
/// within the rounding of an inch.
#[derive(Debug, PartialEq)]
struct Said {
    kind: TableKind,
    names: Vec<(String, Vec<String>)>,
    /// Thicknesses, angles in degrees and areas, each to a millionth.
    numbers: Vec<i64>,
    materials: Vec<Option<String>>,
}

fn millionths(x: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let n = (x * 1e6).round() as i64;
    n
}

/// Every table of `ex`, that of the laminate in it too.
fn said(ex: &Exchange) -> Vec<Said> {
    let c = read(ex, &ReadOptions::default());
    assert_eq!((&c.unread[..], &c.faults[..]), (&[][..], &[][..]));
    let doc = Document::default();
    let accuracy = RelAccuracy::new(1e-9).unwrap();
    let mut plain = PlainCx::new();
    let area = areas(
        ex,
        &c,
        &ReadOptions::default(),
        accuracy,
        &mut plain.cx(&doc),
    );
    let mut all: Vec<Said> = c
        .tables
        .iter()
        .map(|t| {
            let mut numbers = vec![millionths(t.thickness.unwrap())];
            for p in c.entries(t) {
                numbers.push(millionths(p.thickness.unwrap()));
                let o = c.orientation(t, p);
                numbers.push(o.map_or(-1, |o| millionths(o.angle.to_degrees())));
                numbers.push(area.get(&p.definition).map_or(-1, |a| millionths(*a)));
                if let Some(d) = c.fibre(t, p) {
                    numbers.extend([d.x, d.y, d.z].map(millionths));
                }
            }
            let name = |p: usize| c.plies[p].name.clone();
            Said {
                kind: t.kind,
                names: t
                    .sequences
                    .iter()
                    .map(|q| {
                        let entries = q.entries.iter().map(|&p| name(p)).collect();
                        (q.name.clone(), entries)
                    })
                    .collect(),
                numbers,
                materials: c
                    .entries(t)
                    .map(|p| p.material.map(|m| c.materials[m].name.clone()))
                    .collect(),
            }
        })
        .collect();
    all.sort_by_key(|t| t.kind);
    all
}

/// A panel of plies, a core and a laminate with a table of its own, as a file in millimetres or
/// in inches states it.
fn panel(inches: bool) -> Exchange {
    let mut p = plate(
        "COMPOSITE_ASSEMBLY",
        &[
            super::file::ply(0.0, 0),
            Layer {
                category: "processed_core",
                thickness: 10.0,
                ..super::file::ply(90.0, 1)
            },
            super::file::ply(45.0, 2),
        ],
        30.0,
    );
    let f = &mut p.file;
    let (formation, skin) = f.product("skin", "ply_laminate");
    let table = f.definition("PLY_LAMINATE_TABLE", "skin table", "", formation);
    f.made_from(skin, table);
    let basis = f.cartesian(table, 15.0);
    let (_, glass) = f.product("glass tape", "filament_assembly");
    let mut before = table;
    for (i, angle) in [-45.0, 12.5].into_iter().enumerate() {
        let name = format!("S{i}");
        let s = f.definition("PLY_LAMINATE_SEQUENCE_DEFINITION", &name, "", formation);
        f.uses(before, s);
        before = s;
        let (_, d) = f.product(&format!("skin ply {i}"), "ply");
        f.uses(s, d);
        f.made_from(d, glass);
        f.thickness(d, 0.25, 1);
        f.angle(d, angle, basis);
        let model = f.sheet([50.0, 20.0], 11.0);
        let rep = f.laid(model);
        f.aspect(d, "laid ply shape", rep);
    }
    let s = f.definition(
        "COMPOSITE_ASSEMBLY_SEQUENCE_DEFINITION",
        "sequence 4",
        "",
        p.formation,
    );
    f.uses(p.sequences[2], s);
    f.uses(s, skin);
    let whole = f.whole();
    if !inches {
        return scx_p21::parse(&whole).unwrap().exchange;
    }
    // The same panel in inches: every coordinate and thickness over 25.4, every context and
    // thickness in the inch, whose factor is a complex instance in the file.
    let mut text = String::new();
    for l in whole.lines() {
        let l = l
            .replace("CONTEXT((#1,", "CONTEXT((#9,")
            .replace("),#1)", "),#9)");
        let l = if l.contains("=CARTESIAN_POINT(") || l.contains("'thickness',LENGTH_MEASURE(") {
            over(&l, 25.4)
        } else if l.contains("=(LENGTH_MEASURE_WITH_UNIT()") {
            l.replace("),#9)", "),#1)")
        } else {
            l
        };
        text.push_str(&l);
        text.push('\n');
    }
    scx_p21::parse(&text).unwrap().exchange
}

/// `line` with every real in its last brackets over `by`.
fn over(line: &str, by: f64) -> String {
    let (head, tail) = line.rsplit_once('(').unwrap();
    let (numbers, rest) = tail.split_once(')').unwrap();
    let numbers: Vec<String> = numbers
        .split(',')
        .map(|n| format!("{:?}", n.parse::<f64>().unwrap() / by))
        .collect();
    format!("{head}({}){rest}", numbers.join(","))
}

/// `ex` read, its sheets built, and all of it written again.
fn again(ex: &Exchange) -> Exchange {
    let c = read(ex, &ReadOptions::default());
    let doc = Document::default();
    let build = |b| {
        let made = build_body(ex, b, &ReadOptions::default(), &mut PlainCx::new().cx(&doc));
        made.unwrap().body
    };
    let bodies: Vec<Vec<Brep>> = c
        .plies
        .iter()
        .map(|p| {
            let shape = p.shapes.iter().find(|s| s.kind == ShapeKind::Laid);
            shape.map_or_else(Vec::new, |s| s.bodies.iter().map(|b| build(b)).collect())
        })
        .collect();
    // The assembly's part, and the skin.
    let part_of = |table: u64| usize::from(c.table(table).unwrap().kind == TableKind::Ply);
    let made = Composite {
        materials: c
            .materials
            .iter()
            .map(|m| Stock {
                id: &m.id,
                name: &m.name,
                category: &m.category,
                density: m.density,
            })
            .collect(),
        rosettes: c
            .rosettes
            .iter()
            .map(|r| Rosette {
                name: &r.name,
                basis: r.basis.clone(),
            })
            .collect(),
        plies: c
            .plies
            .iter()
            .zip(&bodies)
            .map(|(p, bodies)| Ply {
                kind: p.kind,
                name: &p.name,
                material: p.material,
                thickness: p.thickness,
                percentage: p.percentage,
                angle: p.orientations.first().map(|o| Angle {
                    radians: o.angle,
                    name: &o.name,
                    rosette: o.rosette.unwrap(),
                }),
                shapes: if bodies.is_empty() {
                    Vec::new()
                } else {
                    vec![PlyShape {
                        kind: ShapeKind::Laid,
                        manufacturing: false,
                        bodies: bodies.iter().collect(),
                        curves: Vec::new(),
                    }]
                },
                part: p.table.map(part_of),
                pieces: p.pieces.clone(),
            })
            .collect(),
        tables: c
            .tables
            .iter()
            .map(|t| Table {
                part: part_of(t.entity),
                kind: t.kind,
                name: &t.name,
                description: &t.description,
                sequences: t
                    .sequences
                    .iter()
                    .map(|q| Sequence {
                        name: &q.name,
                        entries: q.entries.clone(),
                    })
                    .collect(),
                thickness: None,
                base: None,
                rosettes: t.rosettes.clone(),
            })
            .collect(),
    };
    let b = sheet(0.0);
    let mut parts = parts(&b);
    parts.push(Part {
        name: "skin",
        ..Part::default()
    });
    written(&parts, &made, &strict()).unwrap()
}

/// A laminate with plies, angles, thicknesses and a table in a table says the same read in inches
/// or in millimetres, and the same again once written and read back.
#[test]
fn a_nested_laminate_comes_back_from_inches_and_millimetres() {
    let (mm, inches) = (panel(false), panel(true));
    let want = said(&mm);
    let first = |ex| read(ex, &ReadOptions::default()).plies.remove(0);
    let unit = |ex| first(ex).shapes[0].bodies[0].context.units.len;
    assert_eq!((unit(&mm), unit(&inches)), (1.0, 25.4));
    // By hand: two plies of 0.125, a core of 10 and the skin of two plies of 0.25.
    assert_eq!(want.len(), 2);
    let of = |k| want.iter().find(|t| t.kind == k).unwrap();
    let (outer, skin) = (of(TableKind::CompositeAssembly), of(TableKind::Ply));
    assert_eq!(outer.numbers[0], millionths(10.75));
    assert_eq!(skin.numbers[0], millionths(0.5));
    // The skin's first ply: 0.25 mm, -45°, 50 × 20 mm, its fibres at 15° - 45°.
    assert_eq!(skin.numbers[1..4], [250_000, -45_000_000, 1_000_000_000]);
    let (x, y) = (0.75_f64.sqrt(), -0.5);
    assert_eq!(skin.numbers[4..7], [millionths(x), millionths(y), 0]);
    assert_eq!(outer.names[3], ("sequence 4".into(), vec!["skin".into()]));
    assert_eq!(said(&inches), want);
    assert_eq!(said(&again(&mm)), want);
    assert_eq!(said(&again(&inches)), want);
    let (ex, c) = (
        again(&inches),
        read(&again(&inches), &ReadOptions::default()),
    );
    all_match(&ex, &c);
}
