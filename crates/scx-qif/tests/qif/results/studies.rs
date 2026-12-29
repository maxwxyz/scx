// Written for solidcorex. Apache-2.0.
//! The reports and plan of a simple statistical study (issues 2534, 2549 and 2561).

use super::{MM, OWN, STANDARD, all, characteristics, item, measured, read, results};
use scx_qif::read::{Results, Skipped, Status, StudyInput, StudyInputs, StudyPlanReference};

const BOTH: &str = r#"<ResultsIds n="2"><Id>91</Id><Id>90</Id></ResultsIds>"#;

fn report(id: u32, number: &str, value: &str) -> String {
    let reading = measured(
        "Diameter",
        id + 200,
        "PASS",
        &item(101),
        &format!("<Value>{value}</Value>"),
    );
    format!(
        r#"<MeasurementResults id="{id}">
        <InspectionTraceability><ReportNumber>{number}</ReportNumber></InspectionTraceability>
        {}
        <InspectionStatus><InspectionStatusEnum>PASS</InspectionStatusEnum></InspectionStatus>
        </MeasurementResults>"#,
        all(&[reading])
    )
}

fn study(id: u32, inputs: &str, samples: &str) -> String {
    format!(
        r#"<SimpleStudyResults id="{id}">
        <Status><StatsEvalStatusEnum>PASS</StatsEvalStatusEnum></Status>{inputs}
        <NumberOfSamples>{samples}</NumberOfSamples></SimpleStudyResults>"#
    )
}

fn document(sets: &[String], studies: &[String]) -> String {
    let reports = if sets.is_empty() {
        String::new()
    } else {
        format!(
            r#"<Results><MeasurementResultsSet n="{}">{}</MeasurementResultsSet></Results>"#,
            sets.len(),
            sets.concat()
        )
    };
    format!(
        r#"<QIFDocument xmlns="http://qifstandards.org/xsd/qif3" versionQIF="3.0.0" idMax="999">
        <QPId>{OWN}</QPId>{STANDARD}<FileUnits>{MM}</FileUnits>{}{reports}
        <Statistics><StatisticalStudiesResults n="{}">{}</StatisticalStudiesResults></Statistics>
        </QIFDocument>"#,
        characteristics(),
        studies.len(),
        studies.concat()
    )
}

fn entries(inputs: &StudyInputs) -> &[StudyInput] {
    let StudyInputs::ResultsIds { entries, .. } = inputs else {
        panic!("{inputs:?}")
    };
    entries
}

#[test]
fn the_study_names_reports_in_its_own_order_whatever_the_sample_count() {
    let mut reports = [report(90, "0007", "0.060"), report(91, "0008", "0.102")];
    for (name, count) in [("study", 2), ("study-reversed", 7)] {
        let r = read(
            name,
            document(&reports, &[study(120, BOTH, &count.to_string())]),
        );
        assert_eq!(r.skipped, []);
        let [s] = &r.studies[..] else { panic!("{r:?}") };
        assert_eq!(s.id, 120);
        assert_eq!(s.status, Some(Status::Pass));
        assert_eq!(s.number_of_samples, Some(count));
        assert!(s.inputs.is_complete());
        let inputs = entries(&s.inputs);
        assert_eq!(
            inputs,
            [StudyInput::ResultSet(91), StudyInput::ResultSet(90)]
        );
        for (link, number, value) in [(inputs[0], "0008", 0.102), (inputs[1], "0007", 0.060)] {
            let StudyInput::ResultSet(id) = link else {
                panic!("{link:?}")
            };
            let set = r.sets.iter().find(|set| set.id == id).unwrap();
            assert_eq!(set.report_number.as_deref(), Some(number));
            assert_eq!(set.measurements[0].value, Some(value));
        }
        reports.reverse();
    }
}

fn one_report(inputs: &str) -> Results {
    // The remaining report's number cannot stand in for the missing report's ID.
    let xml = document(&[report(90, "91", "0.060")], &[study(120, inputs, "2")]);
    results(xml.as_bytes()).unwrap()
}

#[test]
fn missing_wrong_and_repeated_inputs_leave_the_verdict_and_the_other_report_alone() {
    for (first, answer) in [
        ("91", StudyInput::Missing(91)),
        ("120", StudyInput::WrongKind(120)),
        ("290", StudyInput::WrongKind(290)),
        ("90", StudyInput::ResultSet(90)),
        ("&#160;90", StudyInput::Invalid),
        ("090", StudyInput::Invalid),
    ] {
        let r = one_report(&BOTH.replace("91", first));
        let s = &r.studies[0];
        assert_eq!(s.status, Some(Status::Pass));
        assert_eq!(s.number_of_samples, Some(2));
        assert_eq!(entries(&s.inputs), [answer, StudyInput::ResultSet(90)]);
        assert!(!s.inputs.is_complete());
        assert_eq!(r.sets[0].measurements[0].value, Some(0.060));
    }
}

#[test]
fn a_study_can_outlive_all_its_reports() {
    let xml = document(&[], &[study(120, BOTH, "2")]);
    let r = results(xml.as_bytes()).unwrap();
    assert!(r.sets.is_empty());
    assert_eq!(
        entries(&r.studies[0].inputs),
        [StudyInput::Missing(91), StudyInput::Missing(90)]
    );
}

#[test]
fn no_list_empty_list_and_wrong_length_are_distinct() {
    let absent = one_report("");
    assert_eq!(absent.studies[0].inputs, StudyInputs::Omitted);
    assert!(!absent.studies[0].inputs.is_complete());
    for (source, len) in [
        (r#"<ResultsIds n="1"/>"#, 0),
        (r#"<ResultsIds n="2"><Id>90</Id></ResultsIds>"#, 1),
    ] {
        let r = one_report(source);
        let inputs = &r.studies[0].inputs;
        assert_eq!(entries(inputs).len(), len);
        assert!(!inputs.is_complete());
    }
}

#[test]
fn external_sources_never_select_a_local_report() {
    let r = one_report(r#"<ResultsIds n="2"><Id xId="90">90</Id><Id>90</Id></ResultsIds>"#);
    assert_eq!(
        entries(&r.studies[0].inputs),
        [
            StudyInput::External {
                document: 90,
                id: 90
            },
            StudyInput::ResultSet(90)
        ]
    );
    assert!(!r.studies[0].inputs.is_complete());
    for (source, expected) in [
        ("<ResultsQPIds/><ResultsQPIds/>", StudyInputs::ResultsQPIds),
        ("<ResultsFiles/>", StudyInputs::ResultsFiles),
        (
            "<ResultsFiles/><ResultsIds n=\"1\"><Id>90</Id></ResultsIds>",
            StudyInputs::Conflicting,
        ),
    ] {
        let r = one_report(source);
        assert_eq!(r.studies[0].inputs, expected);
        assert!(!expected.is_complete());
        assert!(matches!(&r.skipped[0], Skipped::Part { of, .. } if of == &[120]));
    }
}

#[test]
fn even_numbers_in_sections_passed_over_count_but_only_in_qif_and_with_xml_spaces() {
    let xml = document(&[report(90, "0007", "0.060")], &[study(120, BOTH, "2")]);
    let collision = xml.replace(
        "</QPId>",
        r#"</QPId><Product><Part id="&#9;90 "/><Part id="91"/></Product>"#,
    );
    let r = results(collision.as_bytes()).unwrap();
    assert_eq!(
        entries(&r.studies[0].inputs),
        [StudyInput::WrongKind(91), StudyInput::Ambiguous(90)]
    );
    assert!(!r.studies[0].inputs.is_complete());
    assert_eq!(r.studies[0].status, Some(Status::Pass));
    assert_eq!(r.sets[0].measurements[0].value, Some(0.060));

    let clean = xml
        .replace(
            "</QPId>",
            r#"</QPId><Product><Part id="&#160;90"/><Part xmlns="urn:other" id="90"/></Product>"#,
        )
        .replace("<Id>90</Id>", "<Id>&#9; 90&#13;</Id>");
    let r = results(clean.as_bytes()).unwrap();
    assert_eq!(
        entries(&r.studies[0].inputs),
        [StudyInput::Missing(91), StudyInput::ResultSet(90)]
    );
}

#[test]
fn only_simple_studies_are_read_and_their_reported_status_is_independent() {
    let xml = document(
        &[],
        &[
            study(120, "", "+003").replace("PASS", "INFORMATIONAL"),
            study(121, "", "2").replace("SimpleStudyResults", "BiasStudyResults"),
            study(122, "", "0")
                .replace("StatsEvalStatusEnum", "OtherStatsEvalStatus")
                .replace("PASS", " pending "),
        ],
    );
    let r = results(xml.as_bytes()).unwrap();
    let [a, b] = &r.studies[..] else {
        panic!("{r:?}")
    };
    assert_eq!(
        (a.id, a.number_of_samples, &a.status),
        (120, Some(3), &Some(Status::Informational))
    );
    assert_eq!((b.id, b.number_of_samples), (122, None));
    assert_eq!(b.status, Some(Status::Other(" pending ".to_owned())));
    assert!(r.skipped.iter().any(|s| matches!(s, Skipped::Part {name, of, ..} if name.ends_with("/BiasStudyResults") && of == &[121])));
    assert!(r.skipped.iter().any(|s| matches!(s, Skipped::Part {name, of, ..} if name.ends_with("/NumberOfSamples") && of == &[122])));
}

const THREE: &str =
    r#"<SimpleStudyPlan id="130"><NumberOfSamples>3</NumberOfSamples></SimpleStudyPlan>"#;
const FIVE: &str =
    r#"<SimpleStudyPlan id="131"><NumberOfSamples>5</NumberOfSamples></SimpleStudyPlan>"#;
const PLAN_131: &str = "<StudyId>131</StudyId>";

fn planned(plans: &[&str], link: &str) -> String {
    let source = format!(r#"{link}<ResultsIds n="1"><Id>90</Id></ResultsIds>"#);
    document(&[report(90, "0007", "0.060")], &[study(120, &source, "3")]).replace(
        "<Statistics>",
        &format!(
            r#"<Statistics><StatisticalStudyPlans n="{}">{}</StatisticalStudyPlans>"#,
            plans.len(),
            plans.concat()
        ),
    )
}

fn check_report(r: &Results, plan: StudyPlanReference) {
    let [s] = &r.studies[..] else { panic!("{r:?}") };
    assert_eq!(s.id, 120);
    assert_eq!(s.plan, plan);
    assert_eq!(s.number_of_samples, Some(3));
    assert_eq!(s.status, Some(Status::Pass));
    assert_eq!(entries(&s.inputs), [StudyInput::ResultSet(90)]);
    assert!(s.inputs.is_complete());
    assert_eq!(r.sets[0].id, 90);
    assert_eq!(r.sets[0].measurements[0].value, Some(0.060));
}

#[test]
fn the_study_names_a_plan_by_id_even_when_the_other_count_matches() {
    for (name, plans, link, expected, count) in [
        ("study-plan", [THREE, FIVE], PLAN_131, 131, 5),
        ("study-plan-reversed", [FIVE, THREE], PLAN_131, 131, 5),
        (
            "study-plan-changed",
            [THREE, FIVE],
            "<StudyId>130</StudyId>",
            130,
            3,
        ),
    ] {
        let r = read(name, planned(&plans, link));
        check_report(&r, StudyPlanReference::Simple(expected));
        assert!(r.skipped.is_empty());
        assert_eq!(r.study_plans.len(), 2);
        let plan = r.study_plans.iter().find(|p| p.id == expected).unwrap();
        assert_eq!(plan.number_of_samples, Some(count));
    }
}

#[test]
fn an_unavailable_plan_leaves_the_reported_data_intact() {
    use StudyPlanReference::{Invalid, Missing, Omitted, WrongKind};
    for (link, answer) in [
        ("", Omitted),
        (PLAN_131, Missing(131)),
        ("<StudyId>90</StudyId>", WrongKind(90)),
        ("<StudyId>120</StudyId>", WrongKind(120)),
        ("<StudyId>0130</StudyId>", Invalid),
        ("<StudyId>130</StudyId><StudyId>131</StudyId>", Invalid),
        (r#"<StudyId xId="bad">130</StudyId>"#, Invalid),
    ] {
        let xml = planned(&[THREE], link);
        check_report(&results(xml.as_bytes()).unwrap(), answer);
    }
}

#[test]
fn an_external_plan_does_not_select_the_local_one_with_the_same_number() {
    let xml = planned(&[THREE, FIVE], r#"<StudyId xId="131">81</StudyId>"#).replace(
        "</QPId>",
        &format!(
            r#"</QPId><ExternalQIFReferences n="1"><ExternalQIFDocument id="81">
            <QPId>{}</QPId></ExternalQIFDocument></ExternalQIFReferences>"#,
            super::PLAN
        ),
    );
    let r = read("study-plan-external", xml);
    check_report(
        &r,
        StudyPlanReference::External {
            document: 81,
            id: 131,
        },
    );
}

#[test]
fn a_plan_can_be_shared_without_reports_and_cannot_stand_in_for_one() {
    let both = format!(r#"{PLAN_131}<ResultsIds n="1"><Id>131</Id></ResultsIds>"#);
    let xml = document(&[], &[study(120, PLAN_131, "3"), study(121, &both, "4")]).replace(
        "<Statistics>",
        &format!(r#"<Statistics><StatisticalStudyPlans n="1">{FIVE}</StatisticalStudyPlans>"#),
    );
    let r = results(xml.as_bytes()).unwrap();
    assert!(r.sets.is_empty());
    let [a, b] = &r.studies[..] else {
        panic!("{r:?}")
    };
    assert_eq!(a.plan, StudyPlanReference::Simple(131));
    assert_eq!(b.plan, a.plan);
    assert_eq!(a.inputs, StudyInputs::Omitted);
    assert_eq!(entries(&b.inputs), [StudyInput::WrongKind(131)]);
    assert!(!b.inputs.is_complete());
}

#[test]
fn a_plan_number_also_used_in_the_model_is_ambiguous() {
    let xml = planned(&[FIVE], PLAN_131).replace(
        "</QPId>",
        r#"</QPId><Product><Part id="&#9;131 "/></Product>"#,
    );
    check_report(
        &results(xml.as_bytes()).unwrap(),
        StudyPlanReference::Ambiguous(131),
    );
    let clean = xml.replace("&#9;", "&#160;");
    check_report(
        &results(clean.as_bytes()).unwrap(),
        StudyPlanReference::Simple(131),
    );
}

#[test]
fn an_unreadable_plan_count_is_never_filled_from_the_report() {
    for field in [
        "",
        "<NumberOfSamples>0</NumberOfSamples>",
        "<NumberOfSamples>3</NumberOfSamples><NumberOfSamples>5</NumberOfSamples>",
    ] {
        let plan = FIVE.replace("<NumberOfSamples>5</NumberOfSamples>", field);
        let xml = planned(&[&plan], PLAN_131);
        let r = results(xml.as_bytes()).unwrap();
        check_report(&r, StudyPlanReference::Simple(131));
        assert_eq!(r.study_plans[0].number_of_samples, None);
        assert!(
            matches!(&r.skipped[..], [Skipped::Part { set: None, name, of }]
            if name == "SimpleStudyPlan/NumberOfSamples" && of == &[131])
        );
    }
}

const BY_TWO: &str = "<SubgroupSize>2</SubgroupSize>";
const BY_THREE: &str = "<SubgroupSize>3</SubgroupSize>";
const BY_FOUR: &str = "<SubgroupSize>4</SubgroupSize>";

fn grouped(planned: &str, reported: &str, link: u32, reverse: bool) -> String {
    let plan = |id: u32, size: &str| {
        format!(
            r#"<SimpleStudyPlan id="{id}">
            <NumberOfSamples>12</NumberOfSamples>{size}</SimpleStudyPlan>"#
        )
    };
    let mut plans = [plan(130, BY_TWO), plan(131, planned)];
    if reverse {
        plans.reverse();
    }
    let inputs = format!("<StudyId>{link}</StudyId>{BOTH}");
    let result = study(120, &inputs, "12").replace(
        "</SimpleStudyResults>",
        &format!("{reported}</SimpleStudyResults>"),
    );
    let reports = [report(90, "0007", "0.060"), report(91, "0008", "0.102")];
    document(&reports, &[result]).replace(
        "<Statistics>",
        &format!(
            r#"<Statistics><StatisticalStudyPlans n="2">{}</StatisticalStudyPlans>"#,
            plans.concat()
        ),
    )
}

fn check_groups(r: &Results, link: u32, planned: Option<u64>, reported: Option<u64>) {
    let [s] = &r.studies[..] else { panic!("{r:?}") };
    assert_eq!(s.id, 120);
    assert_eq!(s.plan, StudyPlanReference::Simple(link));
    assert_eq!(r.study_plans.len(), 2);
    let plan = r.study_plans.iter().find(|p| p.id == link).unwrap();
    assert_eq!(plan.number_of_samples, Some(12));
    assert_eq!(plan.subgroup_size, planned);
    assert_eq!(s.number_of_samples, Some(12));
    assert_eq!(s.subgroup_size, reported);
    assert_eq!(s.status, Some(Status::Pass));
    assert_eq!(
        entries(&s.inputs),
        [StudyInput::ResultSet(91), StudyInput::ResultSet(90)]
    );
    assert!(s.inputs.is_complete());
    assert_eq!(r.sets[0].measurements[0].value, Some(0.060));
    assert_eq!(r.sets[1].measurements[0].value, Some(0.102));
}

#[test]
fn the_plan_and_result_keep_their_own_subgroup_sizes() {
    for (name, link, reverse, size) in [
        ("subgroups", 131, false, 3),
        ("subgroups-reversed", 131, true, 3),
        ("subgroups-changed", 130, false, 2),
    ] {
        let r = read(name, grouped(BY_THREE, BY_FOUR, link, reverse));
        check_groups(&r, link, Some(size), Some(4));
        assert!(r.skipped.is_empty());
    }
}

#[test]
fn an_omitted_subgroup_size_is_neither_supplied_nor_skipped() {
    let padded = "<SubgroupSize>\t +003\r\n</SubgroupSize>";
    for (plan, report, expected_plan, expected_report) in [
        ("", BY_FOUR, None, Some(4)),
        (BY_THREE, "", Some(3), None),
        ("", "", None, None),
        (padded, BY_FOUR, Some(3), Some(4)),
        (BY_THREE, padded, Some(3), Some(3)),
    ] {
        let xml = grouped(plan, report, 131, false);
        let r = results(xml.as_bytes()).unwrap();
        check_groups(&r, 131, expected_plan, expected_report);
        assert!(r.skipped.is_empty());
    }
}

#[test]
fn a_bad_subgroup_size_is_named_only_on_its_own_record() {
    for bad in [
        "<SubgroupSize>0</SubgroupSize>",
        "<SubgroupSize>-1</SubgroupSize>",
        "<SubgroupSize>many</SubgroupSize>",
        "<SubgroupSize>&#160;3</SubgroupSize>",
        "<SubgroupSize/>",
        "<SubgroupSize>18446744073709551616</SubgroupSize>",
        "<SubgroupSize>3</SubgroupSize><SubgroupSize>5</SubgroupSize>",
    ] {
        let xml = grouped(bad, BY_FOUR, 131, false);
        let r = results(xml.as_bytes()).unwrap();
        check_groups(&r, 131, None, Some(4));
        assert!(
            matches!(&r.skipped[..], [Skipped::Part { set: None, name, of }]
            if name == "SimpleStudyPlan/SubgroupSize" && of == &[131])
        );

        let xml = grouped(BY_THREE, bad, 131, false);
        let r = results(xml.as_bytes()).unwrap();
        check_groups(&r, 131, Some(3), None);
        assert!(
            matches!(&r.skipped[..], [Skipped::Part { set: None, name, of }]
            if name == "SimpleStudyResults/SubgroupSize" && of == &[120])
        );
    }
}

#[test]
fn subgroup_sizes_cannot_make_a_missing_report_complete() {
    let bad = "<SubgroupSize>0</SubgroupSize>";
    for (plan, report) in [
        (BY_THREE, BY_FOUR),
        ("", ""),
        (bad, BY_FOUR),
        (BY_THREE, bad),
    ] {
        let doc = grouped(plan, report, 131, false);
        let xml = doc.replace("<Id>91</Id>", "<Id>92</Id>");
        let r = results(xml.as_bytes()).unwrap();
        let s = &r.studies[0];
        assert_eq!(
            entries(&s.inputs),
            [StudyInput::Missing(92), StudyInput::ResultSet(90)]
        );
        assert!(!s.inputs.is_complete());
        assert_eq!(s.status, Some(Status::Pass));
    }
}
