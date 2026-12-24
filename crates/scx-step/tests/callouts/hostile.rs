// Written for solidcorex. Apache-2.0.
//! Files made to be costly or broken: each reads within the budgets and says what it left out.

use std::fmt::Write as _;

use super::*;

/// A polyline of `n` points named by `m` curve sets, each a callout: `n · m` points from
/// `n + m` entities.
fn shared(n: usize, m: usize) -> Exchange {
    let points: Vec<String> = (0..n).map(|_| "#104".to_owned()).collect();
    let mut s = format!(
        "#104=CARTESIAN_POINT('',(0.,0.,0.));\n#105=POLYLINE('',({}));\n",
        points.join(",")
    );
    let mut shown = Vec::new();
    for k in 0..m {
        let id = 1000 + 3 * k;
        shown.push(format!("#{id}"));
        write!(
            s,
            "#{id}=DRAUGHTING_CALLOUT('c',(#{}));\n#{}=ANNOTATION_CURVE_OCCURRENCE('c',(),#{});\n\
             #{}=GEOMETRIC_CURVE_SET('note',(#105));\n",
            id + 1,
            id + 1,
            id + 2,
            id + 2
        )
        .unwrap();
    }
    writeln!(s, "#100=DRAUGHTING_MODEL('',({}),#5);", shown.join(",")).unwrap();
    file(AP242, MM, &s)
}

/// One long polyline drawn by many callouts stops at the budget of points, and the callouts
/// past it are listed.
#[test]
fn a_polyline_drawn_again_and_again_stops_at_the_budget() {
    let (n, m) = (100_000, 60);
    let r = read(&shared(n, m), &ReadOptions::default());
    let points: usize = r
        .callouts
        .iter()
        .flat_map(|c| &c.drawings)
        .flat_map(|d| d.paths.iter().flatten())
        .map(|s| match s {
            Stroke::Line(l) => l.len(),
            Stroke::Arc(_) => 1,
        })
        .sum();
    assert_eq!(points, POINTS);
    assert_eq!(r.callouts.len(), m);
    assert_eq!(r.skipped.len(), m - POINTS / n);
    assert!(r.skipped.iter().all(|s| s.why == Skip::TooMuch));
}

/// Composite curves that name one another, forty wide and seven deep, or in a
/// ring, end at the depth or the budget.
#[test]
fn composite_curves_of_composite_curves_end() {
    // A ring of one.
    let (p, r) = paths(
        "#130",
        "#130=COMPOSITE_CURVE('',(#131),.F.);\n#131=COMPOSITE_CURVE_SEGMENT(.CONTINUOUS.,.T.,#130);\n",
    );
    assert!(p.is_empty());
    assert_eq!(why(&r), [(130, &Skip::Curve("COMPOSITE_CURVE".into()))]);
    // Each level names the next 40 times: 40^7 strokes were it all followed.
    let mut s = "#121=POLYLINE('',(#117,#115));\n".to_owned();
    for level in 0..7 {
        let (curve, segment) = (200 + 10 * level, 201 + 10 * level);
        let next = if level == 6 { 121 } else { curve + 10 };
        let list = vec![format!("#{segment}"); 40].join(",");
        write!(
            s,
            "#{curve}=COMPOSITE_CURVE('',({list}),.F.);\n\
             #{segment}=COMPOSITE_CURVE_SEGMENT(.CONTINUOUS.,.T.,#{next});\n"
        )
        .unwrap();
    }
    let (p, r) = paths("#200", &s);
    assert!(p.is_empty());
    assert_eq!(why(&r), [(200, &Skip::TooMuch)]);
}

/// Callouts past the 10,000th are listed, and those before them read.
#[test]
fn callouts_past_the_limit_are_listed() {
    let n = MAX_CALLOUTS + 3;
    let r = read(&shared(2, n), &ReadOptions::default());
    assert_eq!(r.callouts.len(), 10_000);
    assert!(r.callouts.iter().all(|c| c.drawings.len() == 1));
    let past: Vec<_> = (MAX_CALLOUTS..n)
        .map(|k| (1000 + 3 * k as u64, &Skip::TooMuch))
        .collect();
    assert_eq!(why(&r), past);
}

/// A callout whose line names a point its list does not have is one entry, and the callouts
/// before and after it read whole.
#[test]
fn a_callout_naming_a_point_outside_the_list_leaves_the_others() {
    let mut s = "#100=DRAUGHTING_MODEL('',(#110,#120,#130),#5);\n\
        #101=COORDINATES_LIST('',3,((0.,0.,0.),(3.,0.,0.),(3.,4.,0.)));\n"
        .to_owned();
    for (id, strip) in [(110, "1,2,3"), (120, "1,2,4"), (130, "3,2")] {
        writeln!(
            s,
            "#{id}=DRAUGHTING_CALLOUT('c{id}',(#{}));\n#{}=TESSELLATED_ANNOTATION_OCCURRENCE('',(),#{});\n\
             #{}=TESSELLATED_GEOMETRIC_SET('note',(#{}));\n#{}=TESSELLATED_CURVE_SET('',#101,(({strip})));",
            id + 1, id + 1, id + 2, id + 2, id + 3, id + 3
        )
        .unwrap();
    }
    let r = read(&file(AP242, MM, &s), &ReadOptions::default());
    assert_eq!(why(&r), [(123, &Skip::Broken)]);
    let lengths: Vec<f64> = r
        .callouts
        .iter()
        .map(|c| c.drawings.iter().map(Drawing::length).sum())
        .collect();
    assert_eq!(lengths, [7.0, 0.0, 4.0]);
}

/// A strip and a triangle that name a point the list does not have, a list that says more points
/// than it gives, and a set that holds itself: each is listed, and what is right is read.
#[test]
fn tessellated_sets_with_wrong_indices_are_listed() {
    let text = |set: &str, more: &str| {
        format!(
            "#100=DRAUGHTING_MODEL('',(#101),#5);\n#101=DRAUGHTING_CALLOUT('c',(#102));\n\
             #102=TESSELLATED_ANNOTATION_OCCURRENCE('c',(),#103);\n#103=TESSELLATED_GEOMETRIC_SET('note',({set}));\n\
             #110=COORDINATES_LIST('',3,((0.,0.,0.),(3.,0.,0.),(0.,4.,0.)));\n\
             #111=TESSELLATED_CURVE_SET('',#110,((1,2)));\n{more}"
        )
    };
    for more in [
        "#112=TESSELLATED_CURVE_SET('',#110,((1,2),(3,4)));\n",
        "#112=TESSELLATED_CURVE_SET('',#110,((1,0)));\n",
        "#112=TESSELLATED_CURVE_SET('',#110,((1)));\n",
        "#112=TESSELLATED_CURVE_SET('',#111,((1,2)));\n",
        "#112=TESSELLATED_CURVE_SET('',#113,((1,2)));\n#113=COORDINATES_LIST('',900000000,((0.,0.,0.)));\n",
        "#112=COMPLEX_TRIANGULATED_SURFACE_SET('',#110,3,(),(),((1,2,4)),());\n",
        "#112=COMPLEX_TRIANGULATED_SURFACE_SET('',#110,900000000,(),(),((1,2,3)),());\n",
        "#112=TRIANGULATED_SURFACE_SET('',#110,3,(),(1,2,9),((1,2,3)));\n",
    ] {
        let r = read(
            &file(AP242, MM, &text("#111,#112", more)),
            &ReadOptions::default(),
        );
        assert_eq!(why(&r), [(112, &Skip::Broken)], "{more}");
        let d = &r.callouts[0].drawings[0];
        assert!((d.length() - 3.0).abs() < 1e-15 && d.triangles.triangles.is_empty());
    }
    let r = read(
        &file(AP242, MM, &text("#103,#111", "")),
        &ReadOptions::default(),
    );
    assert_eq!(why(&r), [(103, &Skip::TooMuch)]);
}

/// A chain of composite aspects as long as a file cares to write, linked at many places, and an
/// aspect with very many faces: the depth costs no stack, the number no more than itself, and
/// what the links repeat stops at the budget.
#[test]
fn long_chains_and_long_lists_of_aspects_end() {
    let link = "#100=DRAUGHTING_MODEL('',(#101),#5);\n#101=DRAUGHTING_CALLOUT('c',(#102));\n\
         #102=ANNOTATION_CURVE_OCCURRENCE('c',(),#103);\n#103=POLYLINE('',(#104,#104));\n\
         #104=CARTESIAN_POINT('',(0.,0.,0.));\n\
         #105=DRAUGHTING_MODEL_ITEM_ASSOCIATION('','',#1000,#100,#101);\n";
    let n = 200_000;
    let mut s = link.to_owned();
    for k in 0..n {
        let id = 1000 + 2 * k;
        writeln!(s, "#{id}=COMPOSITE_SHAPE_ASPECT('',$,#13,.T.);").unwrap();
        writeln!(
            s,
            "#{}=SHAPE_ASPECT_RELATIONSHIP('',$,#{id},#{});",
            id + 1,
            id + 2
        )
        .unwrap();
    }
    let r = read(&file(AP242, MM, &s), &ReadOptions::default());
    assert_eq!(r.callouts[0].shape, Some(13));
    assert_eq!(why(&r), [(1000, &Skip::NoItems)]);
    // 40 links to the first 40 aspects of the chain: five are followed within the budget.
    for k in 1..40 {
        let id = 1_000_000 + k;
        let of = 1000 + 2 * k;
        writeln!(
            s,
            "#{id}=DRAUGHTING_MODEL_ITEM_ASSOCIATION('','',#{of},#100,#101);"
        )
        .unwrap();
    }
    let r = read(&file(AP242, MM, &s), &ReadOptions::default());
    let out = r.skipped.iter().filter(|s| s.why == Skip::TooMuch).count();
    assert_eq!((r.skipped.len(), out), (40, 40 - MAX_ITEMS / n));
    // One aspect of `n` faces, each named twice.
    let mut s = link.to_owned();
    s.push_str("#1000=SHAPE_ASPECT('',$,#13,.T.);\n");
    for k in 0..n {
        let id = 2000 + 3 * k;
        writeln!(s, "#{id}=ADVANCED_FACE('',(),$,.T.);").unwrap();
        for usage in [id + 1, id + 2] {
            writeln!(
                s,
                "#{usage}=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#1000,#20,#{id});"
            )
            .unwrap();
        }
    }
    let r = read(&file(AP242, MM, &s), &ReadOptions::default());
    assert!(r.skipped.is_empty());
    assert_eq!(r.aspects[&1000].len(), n);
}

/// Every reference and number of a small file, one after another, replaced by something wrong:
/// nothing panics, and a callout that is there still reads or is listed.
#[test]
fn a_file_with_one_value_wrong_reads_what_is_right() {
    let good = "#100=DRAUGHTING_MODEL('',(#101,#150),#5);\n#101=DRAUGHTING_CALLOUT('c',(#102,#140));\n\
        #102=ANNOTATION_CURVE_OCCURRENCE('c',(#120),#103);\n#103=GEOMETRIC_CURVE_SET('note',(#104,#107,#130));\n\
        #104=POLYLINE('',(#105,#106));\n#105=CARTESIAN_POINT('',(0.,0.,0.));\n#106=CARTESIAN_POINT('',(4.,0.,0.));\n\
        #107=TRIMMED_CURVE('',#108,(#105),(PARAMETER_VALUE(1.)),.T.,.CARTESIAN.);\n#108=CIRCLE('',#109,3.);\n\
        #109=AXIS2_PLACEMENT_3D('',#106,#110,#111);\n#110=DIRECTION('',(0.,0.,1.));\n#111=DIRECTION('',(1.,0.,0.));\n\
        #120=PRESENTATION_STYLE_ASSIGNMENT((#121));\n#121=CURVE_STYLE('',$,POSITIVE_LENGTH_MEASURE(0.1),#122);\n\
        #122=COLOUR_RGB('',1.,0.,0.);\n#130=COMPOSITE_CURVE('',(#131),.F.);\n\
        #131=COMPOSITE_CURVE_SEGMENT(.CONTINUOUS.,.F.,#107);\n\
        #140=ANNOTATION_PLACEHOLDER_OCCURRENCE_WITH_LEADER_LINE('c',(),#141,.GPS_DATA.,2.,(#142));\n\
        #141=GEOMETRIC_SET('note',(#109,#143));\n#142=ANNOTATION_TO_MODEL_LEADER_LINE('',(#144,#145));\n\
        #143=PLANAR_BOX('',2.,3.,#109);\n#144=APLL_POINT('',(0.,0.,0.),.NONE.);\n\
        #145=APLL_POINT_WITH_SURFACE('',(0.,0.,1.),.DOT.,#21);\n\
        #150=ANNOTATION_PLANE('',(),#151,(#101));\n#151=PLANE('',#109);\n\
        #160=DRAUGHTING_MODEL_ITEM_ASSOCIATION_WITH_PLACEHOLDER('','',#161,#100,#101,#140);\n\
        #161=SHAPE_ASPECT('',$,#13,.T.);\n#162=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#161,#20,#21);\n\
        #163=DRAUGHTING_CALLOUT_RELATIONSHIP('','',#101,#101);\n";
    let whole = read(&file(AP242, MM, good), &ReadOptions::default());
    assert!(whole.skipped.is_empty(), "{:?}", whole.skipped);
    // Where a value starts and ends: after `(` or `,`, to the next `(`, `)` or `,`.
    let bytes = good.as_bytes();
    let mut spans = Vec::new();
    for (k, _) in good.match_indices(['(', ',']) {
        let from = k + 1;
        let to = (from..bytes.len())
            .find(|j| matches!(bytes[*j], b'(' | b')' | b','))
            .unwrap();
        if to > from {
            spans.push((from, to));
        }
    }
    let mut unread = 0;
    for (from, to) in &spans {
        for wrong in [
            "$", "*", "#999", "#101", "#5", "-1.", "1.E300", "0", "'x'", ".X.", "()", "(#101)",
        ] {
            let text = format!("{}{wrong}{}", &good[..*from], &good[*to..]);
            // What is not a file any more (a typed value's name replaced) is the parser's to
            // refuse.
            let whole = format!(
                "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('t','',(''),(''),'','','');\n\
                 FILE_SCHEMA(('{AP242}'));\nENDSEC;\nDATA;\n{text}ENDSEC;\nEND-ISO-10303-21;\n"
            );
            if scx_p21::parse(&whole).is_err() {
                continue;
            }
            let r = read(&file(AP242, MM, &text), &ReadOptions::default());
            assert_eq!(r.callouts.len(), 1, "{wrong} for {}", &good[*from..*to]);
            for d in &r.callouts[0].drawings {
                assert!(d.length().is_finite());
            }
            unread += usize::from(!r.skipped.is_empty());
        }
    }
    // Most values matter: a wrong one is seen.
    assert!(unread > spans.len() * 4, "{unread} of {}", spans.len());
}
