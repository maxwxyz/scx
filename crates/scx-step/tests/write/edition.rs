// Written for solidcorex. Apache-2.0.
//! The edition of AP242 a file states, and what of a file it changes: the identifier in
//! `FILE_SCHEMA` and the year of the `APPLICATION_PROTOCOL_DEFINITION`, nothing else.

use super::*;

/// The plate every test here writes: 80 x 40 x 10 with a hole of diameter 12 through it at
/// (40, 15), and PMI on it of every kind a designer gives such a part: datums on a face and on
/// the hole's size, datum targets, a fit, deviations, a basic distance to the hole's centre, a
/// composite position, a common datum and a form tolerance.
pub(super) fn plate() -> (Brep, Pmi<On>) {
    let b = block_less_cylinder([80.0, 40.0, 10.0], [40.0, 15.0, -1.0], 6.0, 12.0);
    let face = |axis, v| on(0, Item::Face(plane(&b, axis, v)));
    let hole = cylinders(&b)[0].1;
    let wall = on(0, Item::Face(hole));
    let datum = |letters: &str, item| Datum {
        letters: letters.into(),
        items: vec![item],
    };
    let distance = |from, to| Measured::Distance {
        location: Location::Linear,
        from: vec![from],
        to: vec![to],
    };
    let mut position = tol(
        ToleranceKind::Position,
        "F1",
        0.2,
        Zone::Diameter,
        Some(Material::Maximum),
        vec![to("A", None), to("B", None)],
        vec![wall],
    );
    position.lower = vec![tol(
        ToleranceKind::Position,
        "F1.1",
        0.05,
        Zone::Diameter,
        None,
        vec![to("A", None)],
        vec![wall],
    )];
    let mut pmi = Pmi {
        standard: Some(Standard::Asme2009),
        datums: vec![datum("A", face(2, 0.0)), datum("B", face(1, 0.0))],
        dimensions: vec![
            dim(
                Measured::Size {
                    size: Size::Diameter,
                    items: vec![wall],
                },
                12.0,
                Some(Limits::Fit {
                    deviation: "H".into(),
                    grade: "7".into(),
                }),
                None,
                Some("C"),
            ),
            dim(
                distance(on(0, Item::Centre(hole)), face(0, 0.0)),
                40.0,
                None,
                Some(Qualifier::Theoretical),
                None,
            ),
            dim(
                distance(face(2, 0.0), face(2, 10.0)),
                10.0,
                Some(Limits::Deviations {
                    upper: 0.1,
                    lower: -0.05,
                }),
                None,
                None,
            ),
        ],
        tolerances: vec![
            position,
            tol(
                ToleranceKind::Flatness,
                "F2",
                0.02,
                Zone::Width,
                None,
                vec![],
                vec![face(2, 0.0)],
            ),
            tol(
                ToleranceKind::SurfaceProfile,
                "F3",
                0.1,
                Zone::Width,
                None,
                vec![Compartment(vec![one("A", None), one("C", None)])],
                vec![face(1, 40.0)],
            ),
        ],
        targets: vec![],
    };
    pmi.targets = vec![
        target(&pmi, "A", "1", TargetShape::Point),
        target(&pmi, "A", "2", TargetShape::Circle { diameter: 4.0 }),
    ];
    (b, pmi)
}

/// The text of the plate's file with `opts` and no validation properties, whose figures are
/// the mass integrals' and not the writer's.
pub(super) fn plate_text(opts: WriteOptions) -> String {
    let (b, pmi) = plate();
    let part = Part {
        name: "Plate",
        part_number: "P-100",
        revision: "B",
        bodies: vec![Body::new("Plate", &b)],
        children: vec![],
        pmi,
    };
    let opts = opts.without_validation();
    let w = run(|cx| write(&[part], 0, &opts, cx)).unwrap();
    w.into_parts().0.text
}

#[test]
fn zz_dump_golden() {
    let text = plate_text(WriteOptions::default());
    std::fs::write(std::env::var("SCX_DUMP").unwrap(), text).unwrap();
}
