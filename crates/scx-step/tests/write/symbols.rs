// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! Surface texture and weld symbols as text (CAx-IF PMI Unicode String Specification 1.0):
//! written as notes and read back into their zones, and read from the texts of a file's drawn
//! annotations.

use super::pmi::{every_kind, export, named, nist_dir, on, on_file};
use super::*;
use scx_step::pmi::symbol::{Designator, Extent, Lay, Process, SurfaceTexture, Weld, Zone};
use scx_step::pmi::symbols::{Drawings, Drawn, Kind, drawn};
use scx_step::pmi::{
    FileItem, Item, Note, NoteOn, On, Pmi, Record, Skip, Symbol, SymbolError, read as read_pmi,
};

fn roughness() -> Symbol {
    Symbol::Surface(SurfaceTexture {
        designator: Some(Designator {
            process: Process::RemovalRequired,
            extent: Extent::AllAround,
        }),
        zones: ["", "", "TURN", "0.8 / Ra 3.2\nPERP 2.5 / Wt 0.8"]
            .map(Zone::new)
            .to_vec(),
    })
}

fn fillet() -> Symbol {
    Symbol::Weld(Weld {
        stated: true,
        field: true,
        all_around: false,
        reversed: true,
        zones: ["", "a4 ◺", "", "ISO 5817-C"].map(Zone::new).to_vec(),
    })
}

/// A surface texture on a face, a weld on an edge and a general one on the part are written as
/// notes, and read back as the symbols they were.
#[test]
fn symbols_are_written_as_notes_and_read_back_into_their_zones() {
    let (bodies, _) = every_kind();
    let face = on(0, Item::Face(bodies[0].faces().next().unwrap().id()));
    let edge = on(0, Item::Edge(bodies[0].edges().next().unwrap().id()));
    let general = Symbol::Surface(SurfaceTexture::default());
    let note = |s: &Symbol, on: NoteOn<On>| Note::of_symbol(s, on).unwrap();
    let pmi = Pmi {
        notes: vec![
            note(&roughness(), NoteOn::Items(vec![face])),
            note(&fillet(), NoteOn::Items(vec![edge])),
            note(&general, NoteOn::Part),
            Note::new("SURFACES AS CAST", NoteOn::Part),
        ],
        ..Pmi::default()
    };
    let w = export(&bodies, pmi.clone()).unwrap();
    let text = w.clone().into_parts().0.text;
    let ex = parse(&text).unwrap().exchange;
    let got = read_pmi(&ex);
    assert_eq!(got.skipped, vec![]);
    assert_eq!(got.parts[0].pmi, on_file(&w, &pmi));
    let symbols: Vec<_> = got.parts[0].pmi.notes.iter().map(Note::symbol).collect();
    assert_eq!(
        symbols,
        [
            Some(Ok(roughness())),
            Some(Ok(fillet())),
            Some(Ok(general)),
            None
        ]
    );
    let Some(Ok(Symbol::Surface(s))) = &symbols[0] else {
        panic!()
    };
    assert_eq!(s.lay(), Some(Lay::Perpendicular));
    let Some(Ok(Symbol::Weld(w))) = &symbols[1] else {
        panic!()
    };
    assert_eq!(w.arrow_side().to_string(), "a4 ◺");
    // A backslash is doubled in the file (ISO 10303-21 §6.4.3.1).
    assert!(text.contains(r"'SRFMRRA\\w\\w\\wTURN\\w0.8 / Ra 3.2\\nPERP 2.5 / Wt 0.8'"));
    assert_eq!(drawn(&ex), Drawings::default());
}

/// A text that starts as a symbol and is none stays the note it is, with the cause.
#[test]
fn a_symbol_that_cannot_be_read_stays_a_note() {
    let note: Note<On> = Note::new(r"WLDNNN\w\w\w\u◯\n18°", NoteOn::Part);
    assert_eq!(note.symbol(), Some(Err(SymbolError::Unclosed)));
    assert_eq!(note.text(), r"WLDNNN\w\w\w\u◯\n18°");
    // Its lines in several items, as the practice recommends for a note.
    let lines: Note<On> = Note::new("SRF\\w1.6\n0.8\\w\\w\\w0.8", NoteOn::Part);
    let one: Note<On> = Note::new(r"SRF\w1.6\n0.8\w\w\w0.8", NoteOn::Part);
    assert_eq!(lines.symbol(), one.symbol());
    assert!(matches!(lines.symbol(), Some(Ok(_))));
}

/// Annotations with an `equivalent unicode string` of a symbol, as the recommended practice has
/// them: on the features they are linked to, but for one that draws a note, a text of another
/// kind and one linked to nothing.
#[test]
fn a_drawn_symbol_is_read_on_the_features_it_is_linked_to() {
    let (bodies, _) = every_kind();
    let text = export(&bodies, Pmi::default()).unwrap().into_parts().0.text;
    let ex = parse(&text).unwrap().exchange;
    let pds = named(&ex, "PRODUCT_DEFINITION_SHAPE")[0].0;
    let rep = named(&ex, "ADVANCED_BREP_SHAPE_REPRESENTATION")[0].0;
    let faces: Vec<u64> = named(&ex, "ADVANCED_FACE").iter().map(|f| f.0).collect();
    let (f0, f1) = (faces[0], faces[1]);
    // A callout with its text, linked to `to`.
    let callout = |id: u64, says: &str, to: &[u64]| {
        let mut out = format!(
            "#{id}=DRAUGHTING_CALLOUT('',());\n\
             #{}=(CHARACTERIZED_ITEM_WITHIN_REPRESENTATION(#{id},#90000) CHARACTERIZED_OBJECT('',''));\n\
             #{}=PROPERTY_DEFINITION('pmi validation property','',#{});\n\
             #{}=PROPERTY_DEFINITION_REPRESENTATION(#{},#{});\n\
             #{}=REPRESENTATION('',(#{}),$);\n\
             #{}=DESCRIPTIVE_REPRESENTATION_ITEM('equivalent unicode string','{says}');\n",
            id + 1,
            id + 2,
            id + 1,
            id + 3,
            id + 2,
            id + 4,
            id + 4,
            id + 5,
            id + 5
        );
        for (k, to) in (6..).zip(to) {
            out += &format!(
                "#{}=DRAUGHTING_MODEL_ITEM_ASSOCIATION('','',#{to},#90000,#{id});\n",
                id + k
            );
        }
        out
    };
    let more = format!(
        "#90000=DRAUGHTING_MODEL('',(),$);\n\
         #90001=SHAPE_ASPECT('',$,#{pds},.T.);\n\
         #90002=GEOMETRIC_ITEM_SPECIFIC_USAGE('',$,#90001,#{rep},#{f0});\n\
         #90003=SHAPE_ASPECT('',$,#{pds},.T.);\n\
         #90004=GEOMETRIC_ITEM_SPECIFIC_USAGE('',$,#90003,#{rep},#{f1});\n\
         #90005=PROPERTY_DEFINITION('semantic text',$,#90001);\n\
         #90006=PROPERTY_DEFINITION_REPRESENTATION(#90005,#90007);\n\
         #90007=REPRESENTATION('',(#90008),$);\n\
         #90008=DESCRIPTIVE_REPRESENTATION_ITEM('','SRF');\n"
    ) + &callout(90100, r"SRFMRR\\w\\w\\w\\wRa 1.6", &[90001, 90003, 99999])
        + &callout(90120, r"WLD\\w\\w\\w\\u5", &[pds])
        + &callout(90140, "SRF", &[90005])
        + &callout(90160, r"FCF\\w\\w0.1", &[90001])
        + &callout(90180, "SRFNMR", &[])
        // By the name of its geometry: a general tolerance, and a roughness in words.
        + &callout(90200, "TXT\\\\wISO 2768-mK", &[pds])
            .replace("CALLOUT('',())", "CALLOUT('',(#90300))")
        + &callout(90220, "TXT\\\\wRa 3.2 all over", &[pds])
            .replace("CALLOUT('',())", "CALLOUT('',(#90302))")
        + "#90300=TESSELLATED_ANNOTATION_OCCURRENCE('',(),#90301);\n\
           #90301=TESSELLATED_GEOMETRIC_SET('general tolerance',());\n\
           #90302=(ANNOTATION_OCCURRENCE() GEOMETRIC_REPRESENTATION_ITEM() REPRESENTATION_ITEM('') STYLED_ITEM((),#90303));\n\
           #90303=GEOMETRIC_CURVE_SET('Surface Roughness',());\n";
    let at = text.rfind("ENDSEC;").unwrap();
    let text = format!("{}{more}{}", &text[..at], &text[at..]);
    let ex = parse(&text).unwrap().exchange;
    let got = drawn(&ex);
    assert_eq!(got.skipped, vec![]);
    let got = got.symbols;
    let kinds: Vec<_> = got.iter().map(|d| (d.entity, d.kind)).collect();
    assert_eq!(
        kinds,
        [
            (90102, Kind::SurfaceRoughness),
            (90122, Kind::WeldSymbol),
            (90182, Kind::SurfaceRoughness),
            (90202, Kind::GeneralTolerance),
            (90222, Kind::SurfaceRoughness),
        ]
    );
    assert_eq!(got[4].note.text(), r"TXT\wRa 3.2 all over");
    assert_eq!(got[4].note.symbol(), None);
    let say = |d: &Drawn| (d.entity, d.shape, d.note.text(), d.note.on.clone());
    let both = vec![FileItem::Face(f0), FileItem::Face(f1)];
    assert_eq!(
        got[..3].iter().map(say).collect::<Vec<_>>(),
        [
            (
                90102,
                Some(pds),
                r"SRFMRR\w\w\w\wRa 1.6".to_owned(),
                NoteOn::Items(both)
            ),
            (90122, Some(pds), r"WLD\w\w\w\u5".to_owned(), NoteOn::Part),
            (90182, None, "SRFNMR".to_owned(), NoteOn::Part),
        ]
    );
    assert!(matches!(got[0].note.symbol(), Some(Ok(Symbol::Surface(_)))));
    assert_eq!(got[1].note.symbol(), Some(Err(SymbolError::Unclosed)));
    // The one that is a note is read as that, once.
    let notes = &read_pmi(&ex).parts[0].pmi.notes;
    assert_eq!(notes.len(), 1);
    assert!(matches!(notes[0].symbol(), Some(Ok(_))));
    assert!(!matches!(notes[0].on, NoteOn::Record(Record::Note(_))));
}

/// No NIST file draws or notes a surface texture or a weld, so none may be found there.
#[test]
fn the_nist_files_have_no_symbol() {
    let Some(dir) = nist_dir() else { return };
    let mut texts = 0;
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if !path.to_string_lossy().contains("ap242") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let ex = parse(&String::from_utf8_lossy(&bytes)).unwrap().exchange;
        assert_eq!(drawn(&ex), Drawings::default(), "{path:?}");
        for part in read_pmi(&ex).parts {
            texts += part.pmi.notes.len();
            assert!(part.pmi.notes.iter().all(|n| n.symbol().is_none()));
        }
    }
    assert_eq!(texts, 96);
}

/// A file with faces `f0` and `f1`, an aspect #90001 of the first, a group #90004 of that and of
/// an aspect without items, and `more`.
fn file_with(more: &str) -> (Exchange, u64, [u64; 2]) {
    let (bodies, _) = every_kind();
    let text = export(&bodies, Pmi::default()).unwrap().into_parts().0.text;
    let ex = parse(&text).unwrap().exchange;
    let pds = named(&ex, "PRODUCT_DEFINITION_SHAPE")[0].0;
    let rep = named(&ex, "ADVANCED_BREP_SHAPE_REPRESENTATION")[0].0;
    let faces = named(&ex, "ADVANCED_FACE");
    let (f0, f1) = (faces[0].0, faces[1].0);
    let own = format!(
        "#90000=DRAUGHTING_MODEL('',(),$);\n\
         #90001=SHAPE_ASPECT('',$,#{pds},.T.);\n\
         #90002=GEOMETRIC_ITEM_SPECIFIC_USAGE('',$,#90001,#{rep},#{f0});\n\
         #90003=SHAPE_ASPECT('',$,#{pds},.T.);\n\
         #90004=COMPOSITE_GROUP_SHAPE_ASPECT('','multiple elements',#{pds},.T.);\n\
         #90005=SHAPE_ASPECT_RELATIONSHIP('',$,#90004,#90001);\n\
         #90006=SHAPE_ASPECT_RELATIONSHIP('',$,#90004,#90003);\n\
         #90010=REPRESENTATION('',(#90011),$);\n"
    );
    let at = text.rfind("ENDSEC;").unwrap();
    let more = more
        .replace("$PDS", &format!("#{pds}"))
        .replace("$REP", &format!("#{rep}"))
        .replace("$F0", &format!("#{f0}"));
    let text = format!("{}{own}{more}{}", &text[..at], &text[at..]);
    (parse(&text).unwrap().exchange, pds, [f0, f1])
}

const SIMPLE: &str = "#90011=DESCRIPTIVE_REPRESENTATION_ITEM('equivalent unicode string','SRF');\n";

/// A text item and the link of an annotation written as complex instances have their attributes
/// in the records of `REPRESENTATION_ITEM` and of the usage the link is a kind of: the symbol is
/// read, on its feature and not on the whole part.
#[test]
fn a_drawn_symbol_in_complex_instances_is_read_on_its_feature() {
    let property = "#90020=DRAUGHTING_CALLOUT('',());\n\
         #90021=PROPERTY_DEFINITION('pmi validation property','',#90020);\n\
         #90022=PROPERTY_DEFINITION_REPRESENTATION(#90021,#90010);\n";
    let texts = [
        SIMPLE,
        "#90011=(DESCRIPTIVE_REPRESENTATION_ITEM('SRF') \
         REPRESENTATION_ITEM('equivalent unicode string'));\n",
    ];
    let links = [
        "#90030=DRAUGHTING_MODEL_ITEM_ASSOCIATION('','',#90001,#90000,#90020);\n",
        "#90030=(DRAUGHTING_MODEL_ITEM_ASSOCIATION() \
         ITEM_IDENTIFIED_REPRESENTATION_USAGE('','',#90001,#90000,#90020));\n",
        "#90030=(ANNOTATION_PLACEHOLDER_LINK() DRAUGHTING_MODEL_ITEM_ASSOCIATION() \
         DRAUGHTING_MODEL_ITEM_ASSOCIATION_WITH_PLACEHOLDER($) \
         ITEM_IDENTIFIED_REPRESENTATION_USAGE('','',#90001,#90000,#90020));\n",
    ];
    for text in texts {
        for link in links {
            let (ex, pds, [face, _]) = file_with(&format!("{property}{text}{link}"));
            let got = drawn(&ex);
            assert_eq!(got.skipped, vec![]);
            let [one] = &got.symbols[..] else {
                panic!("{text} {link} {got:?}")
            };
            assert_eq!((one.shape, one.note.text()), (Some(pds), "SRF".to_owned()));
            assert_eq!(one.note.on, NoteOn::Items(vec![FileItem::Face(face)]));
        }
    }
}

/// A symbol on a feature the file gives only in part, or one past what is read of the file, is
/// left out and named: on the whole part it would say something else.
#[test]
fn a_drawn_symbol_whose_feature_is_not_read_is_named() {
    let one = |id: u64, to: u64| {
        format!(
            "#{id}=DRAUGHTING_CALLOUT('',());\n\
             #{}=PROPERTY_DEFINITION('pmi validation property','',#{id});\n\
             #{}=PROPERTY_DEFINITION_REPRESENTATION(#{},#90010);\n\
             #{}=DRAUGHTING_MODEL_ITEM_ASSOCIATION('','',#{to},#90000,#{id});\n",
            id + 1,
            id + 2,
            id + 1,
            id + 3
        )
    };
    let (ex, ..) = file_with(&(SIMPLE.to_owned() + &one(91_000, 90_004)));
    let got = drawn(&ex);
    assert_eq!(got.symbols, vec![]);
    let skipped: Vec<_> = got.skipped.iter().map(|s| (s.entity, &s.why)).collect();
    assert_eq!(skipped, [(91_001, &Skip::NoItems)]);

    // 500 symbols, each on a group of its own over one list of 2000 items.
    let list = vec!["$F0"; 2000].join(",");
    let mut more = SIMPLE.to_owned()
        + &format!(
            "#90012=SHAPE_ASPECT('',$,$PDS,.T.);\n\
             #90013=ITEM_IDENTIFIED_REPRESENTATION_USAGE('',$,#90012,$REP,SET_REPRESENTATION_ITEM(({list})));\n"
        );
    for k in 0..500 {
        let id = 91_000 + 10 * k;
        more += &one(id, id + 5);
        more += &format!(
            "#{}=COMPOSITE_GROUP_SHAPE_ASPECT('','multiple elements',$PDS,.T.);\n\
             #{}=SHAPE_ASPECT_RELATIONSHIP('',$,#{},#90012);\n",
            id + 5,
            id + 6,
            id + 5
        );
    }
    let (ex, _, [face, _]) = file_with(&more);
    let got = drawn(&ex);
    assert!(
        (1..=33).contains(&got.symbols.len()),
        "{}",
        got.symbols.len()
    );
    let on = NoteOn::Items(vec![FileItem::Face(face)]);
    assert!(got.symbols.iter().all(|d| d.note.on == on));
    assert_eq!(got.symbols.len() + got.skipped.len(), 500);
    assert!(got.skipped.iter().all(|s| s.why == Skip::TooManyNotes));
}
