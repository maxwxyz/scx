// Written for solidcorex. Apache-2.0.
//! The edition a file is taken in, and what goes with a record it does not hold. Edition 1 holds
//! every PMI record there is, so the tests say themselves which edition a record needs, and run
//! the whole write with that ([`write_with`]).

use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_num::budget::Stop;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::protocol::{Ap242Edition, Protocol, of_exchange};

use super::super::pmi::First;
use super::super::{Body, Omitted, Part, PmiCause, WriteError, WriteOptions, Written, write_with};
use super::{Element, Need};
use crate::pmi::{
    Compartment, Datum, DatumRef, Dimension, Item, Location, Measured, On, Pmi, Record, Size,
    Standard, Target, TargetKind, TargetShape, Tolerance, ToleranceKind, Zone,
};

use Ap242Edition::{Fourth, Second, Third};

fn block() -> Brep {
    let size = [40.0, 30.0, 10.0].map(Length::from_mm);
    let doc = Document::default();
    scx_make::block(&Frame::WORLD, size, &mut PlainCx::new().cx(&doc))
        .unwrap()
        .body
}

fn to(letters: &[&str]) -> Compartment {
    let one = |l: &&str| DatumRef {
        letters: (*l).into(),
        material: None,
    };
    Compartment(letters.iter().map(one).collect())
}

/// PMI on the block's faces in which every kind of record has another that rests on it: a
/// composite position to A and B whose lower frame is to A, a flatness, a profile to the common
/// datum A-C, a perpendicularity to B; C is a size's, and A rests on two datum targets.
fn pmi(b: &Brep) -> Pmi<On> {
    let faces: Vec<Vec<On>> = b
        .faces()
        .map(|f| {
            vec![On {
                body: 0,
                item: Item::Face(f.id()),
            }]
        })
        .collect();
    let datum = |letters: &str, k: usize| Datum {
        letters: letters.into(),
        items: faces[k].clone(),
    };
    let dimension = |measured, value, datum: Option<&str>| Dimension {
        measured,
        value,
        limits: None,
        qualifier: None,
        datum: datum.map(Into::into),
    };
    let target = |id: &str, shape| Target {
        datum: "A".into(),
        id: id.into(),
        kind: TargetKind::Placed {
            shape,
            at: Frame::WORLD,
            on: faces[0].clone(),
            movable: None,
        },
    };
    let frame = |kind, name: &str, datums, lower| Tolerance {
        kind,
        name: name.into(),
        value_mm: 0.1,
        zone: Zone::Width,
        material: None,
        datums,
        items: faces[3].clone(),
        lower,
    };
    let lower = frame(ToleranceKind::Position, "F1.1", vec![to(&["A"])], vec![]);
    let upper = vec![to(&["A"]), to(&["B"])];
    Pmi {
        standard: Some(Standard::Asme2009),
        datums: vec![datum("A", 0), datum("B", 1)],
        dimensions: vec![
            dimension(
                Measured::Distance {
                    location: Location::Linear,
                    from: faces[0].clone(),
                    to: faces[1].clone(),
                },
                10.0,
                None,
            ),
            dimension(
                Measured::Size {
                    size: Size::Thickness,
                    items: faces[2].clone(),
                },
                30.0,
                Some("C"),
            ),
        ],
        targets: vec![
            target("1", TargetShape::Point),
            target("2", TargetShape::Circle { diameter: 4.0 }),
        ],
        tolerances: vec![
            frame(ToleranceKind::Position, "F1", upper, vec![lower]),
            frame(ToleranceKind::Flatness, "F2", vec![], vec![]),
            frame(
                ToleranceKind::SurfaceProfile,
                "F3",
                vec![to(&["A", "C"])],
                vec![],
            ),
            frame(
                ToleranceKind::Perpendicularity,
                "F4",
                vec![to(&["B"])],
                vec![],
            ),
        ],
    }
}

fn written(
    parts: &[Part<'_>],
    opts: &WriteOptions,
    first: First,
) -> Result<Written, Box<WriteError>> {
    let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
    let mut scratch = Scratch::default();
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    write_with(parts, 0, opts, first, &mut cx).map_err(Box::new)
}

fn part<'a>(b: &'a Brep, pmi: Pmi<On>) -> [Part<'a>; 1] {
    [Part {
        name: "Block",
        bodies: vec![Body::new("Block", b)],
        pmi,
        ..Part::default()
    }]
}

fn named(edition: Ap242Edition) -> WriteOptions {
    WriteOptions::default().in_edition(edition)
}

const fn all_first(_: &Pmi<On>, _: Record) -> Option<Ap242Edition> {
    Some(Ap242Edition::First)
}

const fn need(record: Record, first: Ap242Edition) -> Need {
    Need {
        element: Element::Pmi { part: 0, record },
        first,
    }
}

/// `pmi` without the records `omitted` names, taken out by hand.
fn without(pmi: &Pmi<On>, omitted: &[(usize, Omitted)]) -> Pmi<On> {
    let gone = |r: Record| {
        omitted
            .iter()
            .any(|(_, o)| matches!(o, Omitted::Pmi { record, .. } if *record == r))
    };
    fn keep<T: Clone>(list: &[T], gone: impl Fn(usize) -> bool) -> Vec<T> {
        let kept = list.iter().enumerate().filter(|(k, _)| !gone(*k));
        kept.map(|(_, x)| x.clone()).collect()
    }
    Pmi {
        standard: pmi.standard,
        datums: keep(&pmi.datums, |k| gone(Record::Datum(k))),
        dimensions: keep(&pmi.dimensions, |k| gone(Record::Dimension(k))),
        tolerances: keep(&pmi.tolerances, |k| gone(Record::Tolerance(k))),
        targets: keep(&pmi.targets, |k| gone(Record::Target(k))),
    }
}

/// With no edition named the file is in the lowest that holds all of it, whole, and names the
/// records that asked for more than the first.
#[test]
fn the_lowest_edition_that_holds_everything_is_taken() {
    let b = block();
    let parts = part(&b, pmi(&b));
    let default = WriteOptions::default();
    let w = written(&parts, &default, all_first).unwrap();
    assert_eq!((w.edition, w.needing), (Ap242Edition::First, vec![]));

    let first: First = |_, record| match record {
        Record::Datum(1) => Some(Third),
        Record::Tolerance(1) => Some(Second),
        _ => Some(Ap242Edition::First),
    };
    let w = written(&parts, &default, first).unwrap();
    assert_eq!(w.edition, Third);
    assert_eq!(w.omitted, []);
    assert_eq!(
        w.needing,
        [
            need(Record::Datum(1), Third),
            need(Record::Tolerance(1), Second)
        ]
    );
    // The bytes of a file of that edition whose records ask for nothing.
    let same = written(&parts, &named(Third), all_first).unwrap();
    assert_eq!(same.needing, []);
    let (file, same) = (w.into_parts().0, same.into_parts().0);
    assert!(file.text == same.text);
    let read = of_exchange(&file.exchange).protocol;
    assert_eq!(read, Protocol::Ap242(Some(Third)));
}

/// Where no edition holds a record, a write that names none is refused and says which records;
/// it leaves nothing out of itself. In a named edition such a record is left out as any other
/// it does not hold.
#[test]
fn a_record_no_edition_holds_refuses_the_file_unless_one_is_named() {
    let b = block();
    let parts = part(&b, pmi(&b));
    let first: First = |_, record| match record {
        Record::Dimension(0) | Record::Tolerance(1) => None,
        Record::Datum(0) => Some(Fourth),
        _ => Some(Ap242Edition::First),
    };
    let error = written(&parts, &WriteOptions::default(), first).unwrap_err();
    let element = |record| Element::Pmi { part: 0, record };
    let elements = vec![element(Record::Dimension(0)), element(Record::Tolerance(1))];
    assert_eq!(*error, WriteError::NoEdition { elements });
    assert_eq!(error.name(), "step_write_no_edition");
    assert_eq!(
        error.to_string(),
        "no edition of AP242 holds 2 of the records to write"
    );

    let w = written(&parts, &named(Fourth), first).unwrap();
    let cause = PmiCause::Edition { first: None };
    assert_eq!(cause.to_string(), "no edition of AP242 holds it");
    let left = |record| {
        let cause = cause.clone();
        (0, Omitted::Pmi { record, cause })
    };
    assert_eq!(
        w.omitted,
        [left(Record::Dimension(0)), left(Record::Tolerance(1))]
    );
    assert_eq!(w.needing, [need(Record::Datum(0), Fourth)]);
}

/// Each record in turn needs edition 3. In edition 2 it is left out with what rests on it, each
/// with its cause, and the file is byte for byte the one of the PMI without them, counts and
/// all. In editions 3 and 4, and with none named, everything is in it.
#[test]
fn a_named_edition_leaves_out_what_it_does_not_hold_and_what_rests_on_it() {
    let b = block();
    let whole = pmi(&b);
    let lost = |letters: &str| PmiCause::DatumLeftOut {
        letters: letters.into(),
    };
    let reduced = || PmiCause::DatumTargetLeftOut {
        letters: "A".into(),
    };
    let cases: [(Record, First, Vec<(Record, PmiCause)>); 6] = [
        (
            Record::Datum(0),
            |_, r| Some(if r == Record::Datum(0) { Third } else { Second }),
            vec![
                (Record::Target(0), lost("A")),
                (Record::Target(1), lost("A")),
                (Record::Tolerance(0), lost("A")),
                (Record::Tolerance(2), lost("A")),
            ],
        ),
        (
            Record::Datum(1),
            |_, r| Some(if r == Record::Datum(1) { Third } else { Second }),
            vec![
                (Record::Tolerance(0), lost("B")),
                (Record::Tolerance(3), lost("B")),
            ],
        ),
        (
            Record::Dimension(0),
            |_, r| {
                Some(if r == Record::Dimension(0) {
                    Third
                } else {
                    Second
                })
            },
            vec![],
        ),
        (
            Record::Dimension(1),
            |_, r| {
                Some(if r == Record::Dimension(1) {
                    Third
                } else {
                    Second
                })
            },
            vec![(Record::Tolerance(2), lost("C"))],
        ),
        (
            Record::Target(1),
            |_, r| {
                Some(if r == Record::Target(1) {
                    Third
                } else {
                    Second
                })
            },
            vec![
                (Record::Tolerance(0), reduced()),
                (Record::Tolerance(2), reduced()),
            ],
        ),
        (
            Record::Tolerance(0),
            |_, r| {
                Some(if r == Record::Tolerance(0) {
                    Third
                } else {
                    Second
                })
            },
            vec![],
        ),
    ];
    let own = PmiCause::Edition { first: Some(Third) };
    assert_eq!(own.name(), "step_pmi_edition");
    assert_eq!(own.to_string(), "it needs edition 3 of AP242");
    for (record, first, resting) in cases {
        let parts = part(&b, whole.clone());
        let w = written(&parts, &named(Second), first).unwrap();
        assert_eq!(w.edition, Second);
        let mut left = vec![(record, own.clone())];
        left.extend(resting);
        let got: Vec<_> = w
            .omitted
            .iter()
            .map(|(part, o)| match o {
                Omitted::Pmi { record, cause } if *part == 0 => (*record, cause.clone()),
                _ => panic!("{record:?}: {o:?}"),
            })
            .collect();
        assert_eq!(got, left, "{record:?}");
        // All the others need edition 2, but only those in the file are told of.
        let all = whole.datums.len()
            + whole.dimensions.len()
            + whole.targets.len()
            + whole.tolerances.len();
        assert_eq!(w.needing.len(), all - left.len(), "{record:?}");
        assert!(w.needing.iter().all(|n| {
            let Element::Pmi { record: r, .. } = n.element;
            n.first == Second && left.iter().all(|l| l.0 != r)
        }));
        let by_hand = part(&b, without(&whole, &w.omitted));
        let by_hand = written(&by_hand, &named(Second), all_first).unwrap();
        assert_eq!(by_hand.omitted, []);
        assert!(w.into_parts().0.text == by_hand.into_parts().0.text);

        for (opts, edition) in [
            (named(Third), Third),
            (named(Fourth), Fourth),
            (WriteOptions::default(), Third),
        ] {
            let w = written(&parts, &opts, first).unwrap();
            assert_eq!((w.edition, w.needing.len()), (edition, all));
            assert_eq!(w.omitted, []);
            let plain = written(&parts, &named(edition), all_first).unwrap();
            assert!(w.into_parts().0.text == plain.into_parts().0.text);
        }
    }
}

/// A part whose every record is left out has no PMI at all, and a whole sphere's seam that only
/// a record left out is on is not written: the file is the one of the bare part.
#[test]
fn a_part_left_with_no_record_is_the_bare_part() {
    let doc = Document::default();
    let centre = Frame::new(
        Point3::ORIGIN,
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(1.0, 0.0, 0.0),
    );
    let ball = scx_make::sphere(
        &centre.unwrap(),
        Length::from_mm(10.0),
        &mut PlainCx::new().cx(&doc),
    )
    .unwrap()
    .body;
    let seam = ball.edges().next().unwrap().id();
    let on_seam = Pmi {
        standard: Some(Standard::Asme2009),
        datums: vec![Datum {
            letters: "A".into(),
            items: vec![On {
                body: 0,
                item: Item::Edge(seam),
            }],
        }],
        ..Pmi::default()
    };
    let parts = part(&ball, on_seam);
    let first: First = |_, _| Some(Third);
    let w = written(&parts, &named(Second), first).unwrap();
    assert_eq!((w.omitted.len(), w.needing.len()), (1, 0));
    assert!(w.edges[0][0].is_empty());
    let bare = written(&part(&ball, Pmi::default()), &named(Second), all_first).unwrap();
    assert!(w.into_parts().0.text == bare.into_parts().0.text);
    // In edition 3 it is written, with the seam it is on.
    let w = written(&parts, &named(Third), first).unwrap();
    assert_eq!((w.omitted.len(), w.needing.len()), (0, 1));
    assert_eq!(w.edges[0][0].len(), 1);
}

/// A part the root does not reach is not written, so its records ask for no edition.
#[test]
fn a_part_outside_the_tree_needs_no_edition() {
    let b = block();
    let [with] = part(&b, pmi(&b));
    let [bare] = part(&b, Pmi::default());
    let w = written(&[bare, with], &WriteOptions::default(), |_, _| None).unwrap();
    assert_eq!((w.edition, w.needing), (Ap242Edition::First, vec![]));
    assert_eq!(w.omitted, []);
}
