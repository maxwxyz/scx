// Written for solidcorex. Apache-2.0.
//! The counts and sums a file states, against what is read of it.

use scx_brep::Document;
use scx_brep::op::PlainCx;
use scx_mass::RelAccuracy;
use scx_step::ReadOptions;
use scx_step::composite::validation::{Answer, Areas, On, Outcome, Quantity, Why, areas, compare};

use super::file::{FOUR, Plate, plate};

/// States `items` of `of` in one property, as the practice's section 4 allows.
fn state(p: &mut Plate, of: u64, items: &[String]) {
    let f = &mut p.file;
    let ids: Vec<String> = items.iter().map(|i| format!("#{}", f.add(i))).collect();
    let rep = f.add(format!("REPRESENTATION('',({}),#4)", ids.join(",")));
    f.property("composite validation property", of, rep);
}

fn count(name: &str, n: &str) -> String {
    format!("INTEGER_REPRESENTATION_ITEM('{name}',{n})")
}

fn measured(p: &Plate) -> Areas {
    let doc = Document::default();
    areas(
        &p.file.exchange(),
        &p.file.composites(),
        &ReadOptions::default(),
        RelAccuracy::new(1e-6).unwrap(),
        &mut PlainCx::new().cx(&doc),
    )
}

fn answers(p: &Plate, areas: &Areas) -> Vec<Answer> {
    compare(&p.file.exchange(), &p.file.composites(), areas)
}

#[test]
fn a_ply_lost_differs() {
    let mut p = plate("PLY_LAMINATE", &FOUR, 0.0);
    let part = p.part;
    // One as Part 21 has it, one as older files do.
    state(&mut p, part, &[count("number of plies", "5.")]);
    state(&mut p, part, &[count("number of sequences", "4")]);
    let a = answers(&p, &Areas::new());
    assert_eq!((a[0].on, a[0].quantity), (On::Part(part), Quantity::Plies));
    let (stated, found) = (5.0, 4.0);
    assert_eq!(a[0].outcome, Outcome::Differs { stated, found });
    assert_eq!(
        a[0].to_string(),
        format!("part #{part}: its number of plies is stated as 5, found 4")
    );
    assert_eq!(a[1].outcome, Outcome::Matches);
}

#[test]
fn every_count_of_the_practice_and_the_area() {
    let mut p = plate("PLY_LAMINATE", &FOUR, 0.0);
    let (part, table, sequence, ply) = (p.part, p.table, p.sequences[1], p.plies[0]);
    // 80,000 mm² in square centimetres.
    let cm = p
        .file
        .add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.CENTI.,.METRE.))");
    let square = p.file.add(format!("DERIVED_UNIT_ELEMENT(#{cm},2.)"));
    let cm2 = p
        .file
        .add(format!("(AREA_UNIT()DERIVED_UNIT((#{square})))"));
    let area = |v: &str| {
        format!("MEASURE_REPRESENTATION_ITEM('total ply surface area',AREA_MEASURE({v}),#{cm2})")
    };
    let counts = [
        ("number of sequences", "4."),
        ("number of plies", "4."),
        ("number of cores", "0."),
        ("number of materials", "1."),
        ("number of orientations", "4."),
    ]
    .map(|(q, n)| count(q, n));
    let mut whole = counts.to_vec();
    whole.extend([
        count("number of tables", "1."),
        count("number of rosettes", "1."),
        area("800."),
    ]);
    state(&mut p, part, &whole);
    let mut of_table = counts.to_vec();
    of_table.push(area("800."));
    state(&mut p, table, &of_table);
    state(&mut p, sequence, &[count("number of plies", "1.")]);
    state(&mut p, ply, &[count("number of ply pieces per ply", "0.")]);
    let a = answers(&p, &measured(&p));
    assert_eq!(a.len(), 8 + 6 + 1 + 1);
    for a in &a {
        assert_eq!(a.outcome, Outcome::Matches, "{a}");
    }
    let on: Vec<_> = [a[0].on, a[8].on, a[14].on, a[15].on].to_vec();
    assert_eq!(
        on,
        [
            On::Part(part),
            On::Table(table),
            On::Sequence(sequence),
            On::Ply(ply)
        ]
    );
    // Another area, and one nobody measured.
    let mut p = plate("PLY_LAMINATE", &FOUR, 0.0);
    state(
        &mut p,
        part,
        &["MEASURE_REPRESENTATION_ITEM('total ply surface area',AREA_MEASURE(60000.),#1)".into()],
    );
    let why = Why::Unreadable;
    let a = answers(&p, &measured(&p));
    assert_eq!(a[0].outcome, Outcome::NotChecked { why });
    let why = Why::Unmeasured { ply: p.plies[0] };
    let a = answers(&p, &Areas::new());
    assert_eq!(a[0].outcome, Outcome::NotChecked { why });
}

#[test]
fn what_is_not_compared_says_so() {
    let mut p = plate("PLY_LAMINATE", &FOUR, 0.0);
    let (part, sequence, formation) = (p.part, p.sequences[0], p.formation);
    state(
        &mut p,
        part,
        &["CARTESIAN_POINT('centre point of all contours',(0.,0.,0.))".into()],
    );
    // A sequence has no tables, and a formation nothing at all.
    state(&mut p, sequence, &[count("number of tables", "1.")]);
    state(&mut p, formation, &[count("number of plies", "4.")]);
    state(&mut p, part, &[count("number of plies", "'four'")]);
    let why: Vec<_> = answers(&p, &Areas::new())
        .iter()
        .map(|a| a.outcome)
        .collect();
    let not = |why| Outcome::NotChecked { why };
    assert_eq!(
        why,
        [
            not(Why::Unsupported),
            not(Why::Unsupported),
            not(Why::NotRead),
            not(Why::Unreadable)
        ]
    );
}
