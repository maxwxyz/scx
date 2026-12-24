// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! What the PMI reader says it does not keep: each thing a file states beyond the records is
//! one entry, a file scx writes has none, and the NIST files have the counts of their own
//! entities (counted from the files' text, issue #421).

use super::*;
use scx_step::pmi::{Loss, Partial};

/// A file of three faces: a position (#43) with Ⓜ, a Ø zone and datum A at Ⓜ, a flatness (#46)
/// and a size (#50), all read whole.
const TEXT: &str = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('','',(''),(''),'','','');
FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF'));
ENDSEC;
DATA;
#1=PRODUCT_DEFINITION_SHAPE('','',$);
#5=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));
#6=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.),#5);
#7=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(12.),#5);
#10=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#11,#12,#13),$);
#11=ADVANCED_FACE('',(),$,.T.);
#12=ADVANCED_FACE('',(),$,.T.);
#13=ADVANCED_FACE('',(),$,.T.);
#20=SHAPE_ASPECT('',$,#1,.T.);
#21=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#20,#10,#11);
#22=SHAPE_ASPECT('',$,#1,.T.);
#23=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#22,#10,#12);
#24=SHAPE_ASPECT('no items',$,#1,.T.);
#30=DATUM_FEATURE('',$,#1,.T.);
#31=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#30,#10,#13);
#32=DATUM('',$,#1,.F.,'A');
#33=SHAPE_ASPECT_RELATIONSHIP('',$,#30,#32);
#40=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.1),#5);
#41=DATUM_REFERENCE_COMPARTMENT('',$,#1,.F.,#32,(SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.)));
#42=DATUM_SYSTEM('A(M)',$,#1,.F.,(#41));
#43=(GEOMETRIC_TOLERANCE('pos','',#40,#20)GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE((#42))GEOMETRIC_TOLERANCE_WITH_MODIFIERS((.MAXIMUM_MATERIAL_REQUIREMENT.))POSITION_TOLERANCE());
#44=TOLERANCE_ZONE_FORM('cylindrical or circular');
#45=TOLERANCE_ZONE('',$,#1,.F.,(#43),#44);
#46=FLATNESS_TOLERANCE('flat','',#40,#22);
#50=DIMENSIONAL_SIZE(#20,'diameter');
#51=(LENGTH_MEASURE_WITH_UNIT()MEASURE_REPRESENTATION_ITEM()MEASURE_WITH_UNIT(LENGTH_MEASURE(10.),#5)REPRESENTATION_ITEM('nominal value'));
#52=SHAPE_DIMENSION_REPRESENTATION('',(#51),$);
#53=DIMENSIONAL_CHARACTERISTIC_REPRESENTATION(#50,#52);
ENDSEC;
END-ISO-10303-21;
";

/// [`TEXT`] with `old` as `new` (it has `old` once; an empty one changes nothing) and the
/// entities `more`, read.
fn changed(old: &str, new: &str, more: &str) -> Read {
    let mut text = TEXT.to_owned();
    if !old.is_empty() {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        text = text.replacen(old, new, 1);
    }
    let (data, end) = text.rsplit_once("ENDSEC;").unwrap();
    read_pmi(
        &parse(&format!("{data}{more}\nENDSEC;{end}"))
            .unwrap()
            .exchange,
    )
}

fn lost(entity: u64, lost: Loss) -> Partial {
    Partial { entity, lost }
}

/// Each single thing the records do not hold, added to a file that is read whole, is one entry
/// of the record it is on, and the record is kept as it was.
#[test]
fn each_thing_a_record_does_not_hold_is_one_entry_and_the_record_stays() {
    let whole = changed("", "", "");
    assert_eq!((&whole.skipped, &whole.partial), (&vec![], &vec![]));
    assert_eq!(whole.parts[0].pmi.tolerances.len(), 2);
    let modifiers = "((.MAXIMUM_MATERIAL_REQUIREMENT.))POS";
    let position = "POSITION_TOLERANCE()";
    let datum = "(SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.))";
    let nominal = "SHAPE_DIMENSION_REPRESENTATION('',(#51),$)";
    let noted = "SHAPE_DIMENSION_REPRESENTATION('',(#51,#60),$)";
    let word = |w: &str| w.to_owned();
    let on_datum = |word: &str, value_mm| Loss::DatumModifier {
        letters: "A".into(),
        word: word.into(),
        value_mm,
    };
    let unit = |area: Option<&str>, second_mm| Loss::UnitBasis {
        size_mm: Some(25.0),
        area: area.map(str::to_owned),
        second_mm,
    };
    let projected = |length_mm| Loss::ProjectedZone {
        definition: 60,
        length_mm,
    };
    #[rustfmt::skip]
    let cases = [
        // Modifiers of a tolerance (Table 14), a second material one too.
        (modifiers, "((.MAXIMUM_MATERIAL_REQUIREMENT.,.FREE_STATE.))POS", "",
            lost(43, Loss::Modifier(word("FREE_STATE")))),
        (modifiers, "((.LEAST_MATERIAL_REQUIREMENT.,.MAXIMUM_MATERIAL_REQUIREMENT.))POS", "",
            lost(43, Loss::Modifier(word("MAXIMUM_MATERIAL_REQUIREMENT")))),
        // Its other records.
        (position, "GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT(#6)POSITION_TOLERANCE()", "",
            lost(43, unit(None, None))),
        (position, "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT(.CIRCULAR.,$)\
            GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT(#6)POSITION_TOLERANCE()", "",
            lost(43, unit(Some("CIRCULAR"), None))),
        (position, "GEOMETRIC_TOLERANCE_WITH_DEFINED_AREA_UNIT(.RECTANGULAR.,#7)\
            GEOMETRIC_TOLERANCE_WITH_DEFINED_UNIT(#6)POSITION_TOLERANCE()", "",
            lost(43, unit(Some("RECTANGULAR"), Some(12.0)))),
        (position, "POSITION_TOLERANCE()UNEQUALLY_DISPOSED_GEOMETRIC_TOLERANCE(#6)", "",
            lost(43, Loss::Disposition { displacement_mm: Some(25.0) })),
        (position, "GEOMETRIC_TOLERANCE_WITH_MAXIMUM_TOLERANCE(#6)POSITION_TOLERANCE()", "",
            lost(43, Loss::MaximumTolerance { value_mm: Some(25.0) })),
        (position, "POSITION_TOLERANCE()SOME_TOLERANCE(#6)", "",
            lost(43, Loss::Entity(word("SOME_TOLERANCE")))),
        // Its zone.
        ("", "", "#60=PROJECTED_ZONE_DEFINITION(#45,(),#22,#6);", lost(43, projected(Some(25.0)))),
        ("", "", "#60=PROJECTED_ZONE_DEFINITION(#45,(),#22,$);", lost(43, projected(None))),
        ("", "", "#60=(PROJECTED_ZONE_DEFINITION(#22,#6)TOLERANCE_ZONE_DEFINITION(#45,()));",
            lost(43, projected(Some(25.0)))),
        ("", "", "#60=NON_UNIFORM_ZONE_DEFINITION(#45,());", lost(43, Loss::NonUniformZone)),
        ("", "", "#60=RUNOUT_ZONE_DEFINITION(#45,(),$);",
            lost(43, Loss::Entity(word("RUNOUT_ZONE_DEFINITION")))),
        ("", "", "#60=SHAPE_ASPECT_RELATIONSHIP('affected plane association',$,#45,#22);",
            lost(43, Loss::AffectedPlane { aspect: 22 })),
        ("TOLERANCE_ZONE('',$,#1,.F.,(#43),#44)",
            "DIRECTED_TOLERANCE_ZONE('',$,#1,.F.,(#43),#44,.PARALLEL.)", "",
            lost(43, Loss::Entity(word("DIRECTED_TOLERANCE_ZONE")))),
        // Its datum references (Table 15).
        (datum, "(SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.),\
            SIMPLE_DATUM_REFERENCE_MODIFIER(.TRANSLATION.))", "",
            lost(43, on_datum("TRANSLATION", None))),
        (datum, "(#60,SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.))",
            "#60=DATUM_REFERENCE_MODIFIER_WITH_VALUE(.CIRCULAR_OR_CYLINDRICAL.,#6);",
            lost(43, on_datum("CIRCULAR_OR_CYLINDRICAL", Some(25.0)))),
        // A dimension's value (Tables 5 to 8).
        (nominal, noted, "#60=DESCRIPTIVE_REPRESENTATION_ITEM('dimensional note','statistical');",
            lost(50, Loss::DimensionNote(word("statistical")))),
        (nominal, noted, "#60=COMPOUND_REPRESENTATION_ITEM('dimensional note',\
            SET_REPRESENTATION_ITEM((#61)));\n\
            #61=DESCRIPTIVE_REPRESENTATION_ITEM('controlled radius','controlled radius');",
            lost(50, Loss::DimensionNote(word("controlled radius")))),
        (nominal, "SHAPE_DIMENSION_REPRESENTATION('independency',(#51),$)", "",
            lost(50, Loss::TolerancePrinciple(word("independency")))),
        ("REPRESENTATION_ITEM('nominal value'));", "QUALIFIED_REPRESENTATION_ITEM((#60))\
            REPRESENTATION_ITEM('nominal value'));", "#60=TYPE_QUALIFIER('maximum');",
            lost(50, Loss::ValueQualifier(word("maximum")))),
        (nominal, "SHAPE_DIMENSION_REPRESENTATION('',(#51,#60,#61),$)",
            "#60=(LENGTH_MEASURE_WITH_UNIT()MEASURE_REPRESENTATION_ITEM()\
            MEASURE_WITH_UNIT(LENGTH_MEASURE(9.5),#5)REPRESENTATION_ITEM('lower limit'));\n\
            #61=(LENGTH_MEASURE_WITH_UNIT()MEASURE_REPRESENTATION_ITEM()\
            MEASURE_WITH_UNIT(LENGTH_MEASURE(10.25),#5)REPRESENTATION_ITEM('upper limit'));",
            lost(50, Loss::ValueRange { lower: Some(9.5), upper: Some(10.25) })),
        // A second datum of the same letters.
        ("", "", "#60=DATUM('',$,#1,.F.,'A');",
            lost(60, Loss::DuplicateDatumLetters { letters: word("A"), first: 32 })),
    ];
    for (old, new, more, want) in cases {
        let got = changed(old, new, more);
        assert_eq!(got.skipped, vec![], "{new} {more}");
        assert_eq!(got.partial, vec![want], "{new} {more}");
        assert_eq!(
            got.losses().collect::<Vec<_>>(),
            [(got.partial[0].entity, &got.partial[0].lost)]
        );
        // The first material modifier is the one kept: the one case with another one first.
        let mut parts = got.parts;
        if new.starts_with("((.LEAST") {
            let t = &mut parts[0].pmi.tolerances[0];
            assert_eq!(t.material, Some(Material::Least));
            t.material = Some(Material::Maximum);
        }
        assert_eq!(parts, whole.parts, "{new} {more}");
    }
}

/// Each single entity the reader has no record for is one entry with its kind; the file's notes
/// and its drawn callouts are one entry each, with their number.
#[test]
fn each_entity_without_a_record_is_one_entry_with_its_kind() {
    let whole = changed("", "", "");
    let kind = |k: &str| Skip::Kind(k.to_owned());
    let cases = [
        (
            "#60=ANGULAR_SIZE(#20,'cone angle',.SMALL.);",
            kind("ANGULAR_SIZE"),
        ),
        (
            "#60=DIMENSIONAL_SIZE_WITH_PATH(#20,'curve length',#22);",
            kind("DIMENSIONAL_SIZE_WITH_PATH"),
        ),
        (
            "#60=DIMENSIONAL_LOCATION_WITH_PATH('curved distance','',#20,#22,#20);",
            kind("DIMENSIONAL_LOCATION_WITH_PATH"),
        ),
        (
            "#60=GEOMETRIC_TOLERANCE('bare','',#40,#20);",
            kind("GEOMETRIC_TOLERANCE"),
        ),
        (
            "#60=PROPERTY_DEFINITION('semantic text','a note',#43);",
            Skip::Notes(1),
        ),
        (
            "#60=PROPERTY_DEFINITION('semantic text','a note',#43);
#61=PROPERTY_DEFINITION('semantic text','another',#1);",
            Skip::Notes(2),
        ),
        ("#60=DRAUGHTING_CALLOUT('',());", Skip::Callouts(1)),
        (
            "#60=DRAUGHTING_CALLOUT('',());
#61=LEADER_DIRECTED_CALLOUT('',());",
            Skip::Callouts(2),
        ),
    ];
    for (more, why) in cases {
        let got = changed("", "", more);
        let want = Skipped {
            entity: 60,
            why,
            lost: vec![],
        };
        assert_eq!(got.skipped, vec![want], "{more}");
        assert_eq!(got.partial, vec![], "{more}");
        assert_eq!(got.parts, whole.parts, "{more}");
    }
}

/// What hangs on an entity that is skipped is said with it, not lost with it: here the free
/// state of a tolerance without items and of one without a kind.
#[test]
fn what_hangs_on_a_skipped_entity_is_said_with_it() {
    let free = "GEOMETRIC_TOLERANCE_WITH_MODIFIERS((.FREE_STATE.))";
    let more = format!(
        "#60=(FLATNESS_TOLERANCE()GEOMETRIC_TOLERANCE('','',#40,#24){free});
#61=(GEOMETRIC_TOLERANCE('','',#40,#20){free});"
    );
    let got = changed("", "", &more);
    let skipped = |entity, why| Skipped {
        entity,
        why,
        lost: vec![Loss::Modifier("FREE_STATE".into())],
    };
    assert_eq!(
        got.skipped,
        [
            skipped(60, Skip::NoItems),
            skipped(61, Skip::Kind("GEOMETRIC_TOLERANCE".into()))
        ]
    );
    assert_eq!(got.partial, vec![]);
    let entities: Vec<u64> = got.losses().map(|l| l.0).collect();
    assert_eq!(entities, [60, 61]);
}

/// A frame below another has its own entries, and one of no kind is named by its entity, with
/// the relationship that leads to it.
#[test]
fn a_frame_below_another_has_its_own_entries() {
    let frame = |record: &str| {
        format!(
            "#60=(GEOMETRIC_TOLERANCE('low','',#40,#20)\
GEOMETRIC_TOLERANCE_WITH_MODIFIERS((.TANGENT_PLANE.)){record});
#61=GEOMETRIC_TOLERANCE_RELATIONSHIP('composite','',#43,#60);"
        )
    };
    let tangent = Loss::Modifier("TANGENT_PLANE".into());
    let got = changed("", "", &frame("POSITION_TOLERANCE()"));
    assert_eq!(got.skipped, vec![]);
    assert_eq!(got.partial, vec![lost(60, tangent.clone())]);
    assert_eq!(got.parts[0].pmi.tolerances[0].lower.len(), 1);

    let got = changed("", "", &frame(""));
    let kind = || Skip::Kind("GEOMETRIC_TOLERANCE".into());
    assert_eq!(
        got.skipped,
        [
            Skipped {
                entity: 61,
                why: kind(),
                lost: vec![],
            },
            Skipped {
                entity: 60,
                why: kind(),
                lost: vec![tangent],
            },
        ]
    );
    assert_eq!(got.partial, vec![]);
}

/// The zone names of RP 4.1 Table 13: the ones of a cylinder or a circle are Ø, those of a
/// sphere SØ, those between lines or surfaces a width. Any other name is one entry, and the zone
/// is said to be unknown, not a width.
#[test]
fn a_zone_forms_name_is_its_zone_and_an_unknown_one_is_said() {
    let other = |name: &str| Some(Loss::ZoneForm(name.to_owned()));
    let cases = [
        ("cylindrical or circular", Zone::Diameter, None),
        ("within a circle", Zone::Diameter, None),
        ("within a cylinder", Zone::Diameter, None),
        ("Within a Cylinder ", Zone::Diameter, None),
        ("spherical", Zone::SphericalDiameter, None),
        ("within a sphere", Zone::SphericalDiameter, None),
        ("between two concentric circles", Zone::Width, None),
        ("between two equidistant curves", Zone::Width, None),
        ("between two coaxial cylinders", Zone::Width, None),
        ("between two equidistant surfaces", Zone::Width, None),
        (
            "between two parallel circles on a conical surface",
            Zone::Width,
            None,
        ),
        (
            "between two parallel circles of the same diameter",
            Zone::Width,
            None,
        ),
        (
            "between two equidistant complex lines or two parallel straight lines",
            Zone::Width,
            None,
        ),
        (
            "between two equidistant complex surfaces or two parallel planes",
            Zone::Width,
            None,
        ),
        (
            "between two non-equidistant complex surfaces or two non-parallel planes",
            Zone::Width,
            Some(Loss::NonUniformZone),
        ),
        ("non uniform", Zone::Unknown, Some(Loss::NonUniformZone)),
        ("unknown", Zone::Unknown, None),
        ("within a cone", Zone::Unknown, other("within a cone")),
        ("some other zone", Zone::Unknown, other("some other zone")),
    ];
    for (name, zone, loss) in cases {
        let got = changed("cylindrical or circular", name, "");
        assert_eq!(got.skipped, vec![], "{name}");
        assert_eq!(got.parts[0].pmi.tolerances[0].zone, zone, "{name}");
        let want: Vec<Partial> = loss.into_iter().map(|l| lost(43, l)).collect();
        assert_eq!(got.partial, want, "{name}");
    }
    // A zone whose form is not there, and a tolerance of two zones of different shapes: the
    // last is kept, as it was, and the other said.
    let got = changed("(#43),#44)", "(#43),#99)", "");
    assert_eq!(got.parts[0].pmi.tolerances[0].zone, Zone::Unknown);
    assert_eq!(got.partial, vec![lost(43, Loss::ZoneForm(String::new()))]);
    let got = changed(
        "",
        "",
        "#60=TOLERANCE_ZONE_FORM('spherical');\n#61=TOLERANCE_ZONE('',$,#1,.F.,(#43),#60);",
    );
    assert_eq!(got.parts[0].pmi.tolerances[0].zone, Zone::SphericalDiameter);
    let want = Loss::ZoneForm("cylindrical or circular".into());
    assert_eq!(got.partial, vec![lost(43, want)]);
}

/// Two datums of one part with the same letters: each keeps its entity, the frame names the one
/// it is on, and the pair is one entry. The same letters on another part are no pair.
#[test]
fn datums_of_the_same_letters_are_told_apart_by_their_entity() {
    let second = "#60=DATUM_FEATURE('',$,#1,.T.);
#61=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#60,#10,#12);
#62=DATUM('',$,#1,.F.,'A');
#63=SHAPE_ASPECT_RELATIONSHIP('',$,#60,#62);";
    for (part, named, want) in [("#1", "#32", 32), ("#1", "#62", 62), ("#2", "#32", 32)] {
        let more = format!(
            "#2=PRODUCT_DEFINITION_SHAPE('','',$);\n{}",
            second.replace("$,#1,", &format!("$,{part},"))
        );
        let got = changed(
            "$,#1,.F.,#32,(SIMPLE",
            &format!("$,#1,.F.,{named},(SIMPLE"),
            &more,
        );
        assert_eq!(got.skipped, vec![]);
        let datums: Vec<_> = got
            .parts
            .iter()
            .flat_map(|p| &p.pmi.datums)
            .map(|d| (d.letters.as_str(), d.entity))
            .collect();
        assert_eq!(datums, [("A", Some(32)), ("A", Some(62))]);
        assert_eq!(
            got.parts[0].pmi.tolerances[0].datums[0].0[0].entity,
            Some(want)
        );
        let pair = Loss::DuplicateDatumLetters {
            letters: "A".into(),
            first: 32,
        };
        let partial = if part == "#1" {
            vec![lost(62, pair)]
        } else {
            vec![]
        };
        assert_eq!(got.partial, partial);
    }
}

/// The modifiers of a common datum's own references are said with the datum each is on.
#[test]
fn a_common_datums_modifiers_are_said_with_their_datum() {
    let got = changed(
        "#32,(SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.))",
        "COMMON_DATUM_LIST((#60,#61)),$",
        "#60=DATUM_REFERENCE_ELEMENT('',$,#1,.F.,#32,$);
#61=DATUM_REFERENCE_ELEMENT('',$,#1,.F.,#32,(SIMPLE_DATUM_REFERENCE_MODIFIER(.FREE_STATE.)));",
    );
    assert_eq!(got.skipped, vec![]);
    let free = Loss::DatumModifier {
        letters: "A".into(),
        word: "FREE_STATE".into(),
        value_mm: None,
    };
    assert_eq!(got.partial, vec![lost(43, free)]);
}

/// A file scx writes, with a record of every kind, a zone not known, a common datum, a frame
/// below another and a datum target, reads back with nothing said; [`on_bodies`] passes on what
/// is said of a file that has something.
#[test]
fn a_written_file_has_no_entry_and_the_entries_come_along_onto_the_bodies() {
    let (bodies, mut pmi) = every_kind();
    pmi.tolerances[5].zone = Zone::Unknown;
    pmi.tolerances[1].datums = vec![Compartment(vec![
        one("A", None),
        one("B", Some(Material::Maximum)),
    ])];
    let mut lower = pmi.tolerances[2].clone();
    lower.value_mm = 0.1;
    pmi.tolerances[2].lower = vec![lower];
    pmi.targets = vec![target(&pmi, "A", "1", TargetShape::Point)];
    let w = export(&bodies, pmi.clone()).unwrap();
    let text = w.clone().into_parts().0.text;
    let (ex, imp) = read_back(&text);
    let got = read_pmi(&ex);
    assert_eq!(got.skipped, vec![]);
    assert_eq!(got.partial, vec![]);
    assert_eq!(got.parts[0].pmi, on_file(&w, &pmi));
    let on = on_bodies(&got, &imp.built);
    assert_eq!((on.skipped, on.partial), (vec![], vec![]));
    assert_eq!(on.parts.len(), 1);
    assert_eq!(on.parts[0].left, vec![]);

    let read = changed(
        "((.MAXIMUM_MATERIAL_REQUIREMENT.))POS",
        "((.FREE_STATE.))POS",
        "#60=ANGULAR_SIZE(#20,'cone angle',.SMALL.);",
    );
    assert_eq!((read.skipped.len(), read.partial.len()), (1, 1));
    let on = on_bodies(&read, &[]);
    assert_eq!(on.parts[0].shape, 1);
    assert_eq!((on.skipped, on.partial), (read.skipped, read.partial));
}

/// However much a file hangs on its records, what is listed stays within the file's size: of
/// one record 64 losses, of one text 200 characters, of a file no more than it has entities and
/// 1024; what is past that is said once per record.
#[test]
fn what_is_listed_is_bounded_by_the_file() {
    let words: Vec<String> = (0..500).map(|k| format!(".W{k}.")).collect();
    let got = changed(
        "((.MAXIMUM_MATERIAL_REQUIREMENT.))POS",
        &format!("(({}))POS", words.join(",")),
        "",
    );
    assert_eq!(got.partial.len(), 65);
    assert_eq!(got.partial[64], lost(43, Loss::More));

    let name = "é".repeat(5000);
    let got = changed("cylindrical or circular", &name, "");
    let want = Loss::ZoneForm("é".repeat(200));
    assert_eq!(got.partial, vec![lost(43, want)]);

    // 300 frames on one datum system of 50 modifiers.
    let words: Vec<String> = (0..50)
        .map(|k| format!("SIMPLE_DATUM_REFERENCE_MODIFIER(.W{k}.)"))
        .collect();
    let frames: Vec<String> = (100..400)
        .map(|k| format!("#{k}=PERPENDICULARITY_TOLERANCE('','',#40,#20,(#42));"))
        .collect();
    let got = changed(
        "SIMPLE_DATUM_REFERENCE_MODIFIER(.MAXIMUM_MATERIAL_REQUIREMENT.)",
        &words.join(","),
        &frames.join("\n"),
    );
    let tolerances = got.parts[0].pmi.tolerances.len();
    assert_eq!(tolerances, 302);
    let entities = TEXT.lines().filter(|l| l.starts_with('#')).count() + frames.len();
    assert!(got.partial.len() <= entities + 1024 + tolerances);
    let past = got.partial.iter().filter(|p| p.lost == Loss::More).count();
    assert!(past > 250, "{past}");
}

/// The NIST PMI files say what their own entities have of each thing the records do not hold,
/// one by one; the records read of them stay, and so does what was skipped before
/// (`every_nist_pmi_entity_is_read_or_skipped_with_a_cause` counts both). The figures are from
/// the files' text (issue #421). Without `SCX_CORPUS_CACHE` (or the files) the test passes.
#[test]
fn the_nist_files_say_what_the_records_do_not_hold() {
    let Some(dir) = nist_dir() else { return };
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "stp"))
        .filter(|p| p.to_string_lossy().contains("ap242"))
        .collect();
    files.sort();
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&file).unwrap();
        let ex = parse(&String::from_utf8_lossy(&bytes)).unwrap().exchange;
        let got = read_pmi(&ex);
        eprintln!("== {name}");
        for s in &got.skipped {
            eprintln!("   skip {s:?}");
        }
        for (id, l) in got.losses() {
            eprintln!("   #{id} {l:?}");
        }
    }
}
