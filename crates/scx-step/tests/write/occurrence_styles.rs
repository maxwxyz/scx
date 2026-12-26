// Written for solidcorex. Apache-2.0.
//! #722: a plate is blue everywhere except at one end of one path.

use super::*;
use scx_step::write::{OccurrenceStyle, StyleFault, plan};
use scx_testkit::bodies::made::{Hole, plate};

const BLUE: [f64; 3] = [0.0, 0.0, 1.0];
const RED: [f64; 3] = [1.0, 0.0, 0.0];
const OVERRIDE: &str = "CONTEXT_DEPENDENT_OVER_RIDING_STYLED_ITEM";

fn pair<'a>(body: &'a Brep, blue: &'a Colour) -> [Part<'a>; 3] {
    let child = |i, name, x| Child {
        name,
        ..Child::new(i, at([x, 0.0, 0.0]))
    };
    [
        Part {
            name: "Two pairs",
            children: vec![child(1, "Left", 0.0), child(1, "Right", 200.0)],
            ..Part::default()
        },
        Part {
            name: "Pair",
            children: vec![child(2, "A", 0.0), child(2, "B", 80.0)],
            ..Part::default()
        },
        Part {
            name: "Plate",
            bodies: vec![Body {
                colour: Some(blue),
                ..Body::new("plate", body)
            }],
            ..Part::default()
        },
    ]
}

fn red(path: &[usize]) -> OccurrenceStyle {
    OccurrenceStyle {
        path: path.to_vec(),
        body: 0,
        face: None,
        colour: Some(Colour::new(RED, 0.25, "Signal").unwrap()),
        hidden: false,
    }
}

fn save(parts: &[Part<'_>], root: usize, opts: &WriteOptions) -> String {
    let file = run(|cx| write(parts, root, opts, cx)).unwrap();
    assert!(file.omitted.is_empty(), "{:?}", file.omitted);
    file.into_parts().0.text
}

/// Move the definition's styled item past the override, including every reference to it.
fn base_last(text: &str, ex: &Exchange) -> String {
    let id = |kind| ex.instances().find(|(_, e)| e.name() == kind).unwrap().0;
    let base = id("STYLED_ITEM");
    assert!(base < id(OVERRIDE));
    let old = base.to_string();
    let new = (ex.last_id().unwrap() + 1).to_string();
    let mut fields = text.split('#');
    let mut out = fields.next().unwrap().to_owned();
    for field in fields {
        let n = field.bytes().take_while(u8::is_ascii_digit).count();
        let (number, rest) = field.split_at(n);
        out.push('#');
        out.push_str(if number == old { &new } else { number });
        out.push_str(rest);
    }
    out
}

/// The sequence of usages of a body, from the product tree alone.
fn path(tree: &scx_step::ProductTree, mut index: usize) -> Vec<u64> {
    let mut ids = Vec::new();
    while let Some(parent) = tree.instances[index].parent {
        ids.push(tree.instances[index].by.as_ref().unwrap().entity);
        index = parent;
    }
    ids.reverse();
    ids
}

#[test]
fn only_the_selected_b_is_red_in_either_record_order() {
    let hole = Hole {
        centre: [15.0, 10.0],
        radius: 3.0,
    };
    let body = plate(&at([0.0; 3]), [30.0, 20.0], mm(10.0), &[hole], &doc())
        .unwrap()
        .body;
    let blue = Colour::opaque(BLUE).unwrap();
    let parts = pair(&body, &blue);
    for (root, selected, x) in [(1, vec![1], 80.0), (0, vec![1, 1], 280.0)] {
        let mut opts = WriteOptions::default().without_validation();
        opts.occurrence_styles.push(red(&selected));
        let text = save(&parts, root, &opts);
        let (ex, imported) = read_back(&text);
        let tree = &imported.read.products;
        assert_eq!(imported.built.len(), 1);
        let built = &imported.built[0];
        let item = built.entity;
        let (volume, area, moments) = measure(&built.body);
        close(volume, 6000.0 - 90.0 * PI, 1e-9);
        close(area, 2200.0 + 42.0 * PI, 1e-9);
        for (m, centre) in moments.into_iter().zip([15.0, 10.0, 5.0]) {
            close(m / volume, centre, 1e-9);
        }
        let look = presentation(&ex);
        let reordered = parse(&base_last(&text, &ex)).unwrap().exchange;
        assert_eq!(presentation(&reordered), look);
        assert!(look.unresolved.is_empty());
        assert_eq!(look.styles.len(), 1);
        assert_eq!(look.styles[&item].colour, BLUE);
        assert_eq!(look.occurrences.len(), 1);
        assert_eq!(tree.placed.len(), if root == 1 { 2 } else { 4 });
        let mut chosen = None;
        for placement in &tree.placed {
            assert_eq!(placement.body, item);
            let here = path(tree, placement.instance);
            let origin = placement.world.placed().unwrap().apply(Point3::ORIGIN);
            let own = origin.x == x;
            let resolved = look.style_at(&here, item).unwrap();
            assert_eq!(resolved.colour, if own { RED } else { BLUE });
            assert!(!look.hidden_at(&here, item));
            if own {
                assert!(chosen.replace(here.clone()).is_none());
                assert_eq!(look.occurrences[&here].len(), 1);
                assert_eq!(
                    look.occurrences[&here][&item].style.as_ref(),
                    Some(resolved)
                );
                assert_eq!(resolved.name.as_deref(), Some("Signal"));
                assert_eq!(resolved.opacity, Some(0.25));
            }
        }
        let here = chosen.unwrap();
        let own = &look.occurrences[&here][&item];
        let style = own.style.as_ref().unwrap();
        let mut again = WriteOptions::default().without_validation();
        again.occurrence_styles.push(OccurrenceStyle {
            path: selected,
            body: 0,
            face: None,
            hidden: own.hidden,
            colour: Some(
                Colour::new(
                    style.colour,
                    style.opacity.unwrap(),
                    style.name.as_ref().unwrap(),
                )
                .unwrap(),
            ),
        });
        let (saved, _) = read_back(&save(&parts, root, &again));
        assert_eq!(presentation(&saved), look);
        again.occurrence_styles.clear();
        let (cleared, _) = read_back(&save(&parts, root, &again));
        let inherited = presentation(&cleared);
        assert!(inherited.occurrences.is_empty());
        assert_eq!(inherited.style_at(&here, item).unwrap().colour, BLUE);
    }
}

#[test]
fn hiding_a_placement_and_making_a_face_transparent_are_independent() {
    let body = block([0.0; 3], [30.0, 20.0, 10.0]);
    let blue = Colour::opaque(BLUE).unwrap();
    let parts = pair(&body, &blue);
    let face = body.faces().next().unwrap().id();
    let mut opts = WriteOptions::default().without_validation();
    opts.occurrence_styles = vec![
        OccurrenceStyle {
            hidden: true,
            colour: None,
            ..red(&[1])
        },
        OccurrenceStyle {
            face: Some(face),
            colour: Some(Colour::new(RED, 0.0, "").unwrap()),
            ..red(&[1])
        },
    ];
    let w = run(|cx| write(&parts, 1, &opts, cx)).unwrap();
    assert!(w.omitted.is_empty());
    let f = w.faces[2][0].iter().find(|(k, _)| *k == face).unwrap().1;
    let (ex, imp) = read_back(&w.into_parts().0.text);
    let tree = &imp.read.products;
    let look = presentation(&ex);
    assert!(look.unresolved.is_empty());
    assert!(look.invisible.is_empty());
    let item = imp.built[0].entity;
    for placement in &tree.placed {
        let here = path(tree, placement.instance);
        let b = placement.world.placed().unwrap().apply(Point3::ORIGIN).x == 80.0;
        assert_eq!(look.hidden_at(&here, item), b);
        assert_eq!(look.style_at(&here, item).unwrap().colour, BLUE);
        assert!(!look.hidden_at(&here, f));
        assert_eq!(
            look.style_at(&here, f).and_then(|s| s.opacity),
            b.then_some(0.0)
        );
    }
}

#[test]
fn a_missing_or_ambiguous_path_never_recolours_the_definition() {
    let body = block([0.0; 3], [30.0, 20.0, 10.0]);
    let blue = Colour::opaque(BLUE).unwrap();
    let parts = pair(&body, &blue);
    let mut opts = WriteOptions::default().without_validation();
    opts.occurrence_styles.push(red(&[1, 1]));
    let text = save(&parts, 0, &opts);
    let ex = parse(&text).unwrap().exchange;
    let (id, e) = ex.instances().find(|(_, e)| e.name() == OVERRIDE).unwrap();
    let steps = e.params()[4].as_list().unwrap();
    let (a, b) = (steps[0].as_ref_id().unwrap(), steps[1].as_ref_id().unwrap());
    // B alone is ambiguous: both copies of the pair use that very same relationship.
    let short = text.replace(&format!("(#{a},#{b})"), &format!("(#{b})"));
    let look = presentation(&parse(&short).unwrap().exchange);
    assert_eq!(look.unresolved[&id], [b]);
    assert!(look.occurrences.is_empty());
    assert_eq!(look.styles, presentation(&ex).styles);

    opts.occurrence_styles = vec![
        red(&[1, 2]),
        red(&[1, 1]),
        red(&[1, 1]),
        OccurrenceStyle {
            body: 3,
            ..red(&[1, 0])
        },
        OccurrenceStyle {
            colour: None,
            ..red(&[0, 0])
        },
    ];
    let planned = run(|cx| plan(&parts, 0, &opts, cx)).unwrap();
    let w = run(|cx| write(&parts, 0, &opts, cx)).unwrap();
    assert_eq!(planned.omitted, w.omitted);
    let causes = [
        StyleFault::Path,
        StyleFault::Conflict,
        StyleFault::Conflict,
        StyleFault::Target,
        StyleFault::Empty,
    ];
    assert_eq!(w.omitted.len(), causes.len());
    for (at, (_, o)) in w.omitted.iter().enumerate() {
        let cause = causes[at];
        assert_eq!(
            *o,
            Omitted::OccurrenceStyle {
                at,
                path: opts.occurrence_styles[at].path.clone(),
                cause
            }
        );
    }
    let look = presentation(&w.into_parts().0.exchange);
    assert!(look.occurrences.is_empty());
    assert_eq!(look.styles.values().next().unwrap().colour, BLUE);
    let err = run(|cx| write(&parts, 0, &opts.refusing_unwritable(), cx)).unwrap_err();
    assert!(
        matches!(err, WriteError::OccurrenceStyle { at: 0, path, cause: StyleFault::Path } if path == [1, 2])
    );
}

/// A second DATA section can give the same base style different visibility in two
/// places. A list that cannot be resolved in full must not partly hide the plate.
#[test]
fn an_invisibility_has_to_name_items_on_its_own_path() {
    let body = block([0.0; 3], [30.0, 20.0, 10.0]);
    let blue = Colour::opaque(BLUE).unwrap();
    let parts = pair(&body, &blue);
    let opts = WriteOptions::default()
        .without_validation()
        .with_occurrence_styles([red(&[1])]);
    let (mut ex, imp) = read_back(&save(&parts, 1, &opts));
    let tree = &imp.read.products;
    let item = imp.built[0].entity;
    let a = path(tree, tree.placed[0].instance);
    let b = path(tree, tree.placed[1].instance);
    let (over, e) = ex.instances().find(|(_, e)| e.name() == OVERRIDE).unwrap();
    let base = e.params()[3].as_ref_id().unwrap();
    let hide = |ids: &[u64], context| {
        Instance::simple(
            "CONTEXT_DEPENDENT_INVISIBILITY",
            vec![
                Param::List(ids.iter().copied().map(Param::Ref).collect()),
                Param::Ref(context),
            ],
        )
    };
    let id = ex.last_id().unwrap() + 1;
    let records = vec![
        (id, hide(&[base, over], a[0])),
        (id + 1, hide(&[over], b[0])),
    ];
    ex.sections.push(scx_p21::DataSection::new(None, records).0);
    let look = presentation(&ex);
    assert_eq!(look.unresolved.len(), 1);
    assert_eq!(look.unresolved[&id], a);
    assert!(!look.hidden_at(&a, item));
    assert!(look.hidden_at(&b, item));
    assert_eq!(look.style_at(&b, item).unwrap().opacity, Some(0.25));
    assert!(look.invisible.is_empty());
}
