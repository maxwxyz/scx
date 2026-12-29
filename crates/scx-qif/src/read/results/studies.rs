// Written for solidcorex. Apache-2.0.
//! The plan and reports named by a simple study (QIF 3.0 `QIFStatistics`, issues 2534, 2549 and 2561).

use super::{At, BTreeMap, BTreeSet, ReadError, Results, Skipped, Status, Unread, Wrong, id};
use crate::read::xml;

/// A `SimpleStudyPlan` in this document's `StatisticalStudyPlans`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SimpleStudyPlan {
    /// The plan's local number.
    pub id: u32,
    /// The intended sample count. A missing or unreadable count is named in
    /// [`Results::skipped`]. No result supplies a default.
    pub number_of_samples: Option<u64>,
    /// Planned samples per subgroup, if stated. An unreadable or repeated
    /// size is named in [`Results::skipped`] with the plan's ID.
    pub subgroup_size: Option<u64>,
}

/// What a simple study's `StudyId` names. Only [`Self::Simple`] establishes a local link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StudyPlanReference {
    /// No plan was specified.
    Omitted,
    /// The [`SimpleStudyPlan::id`] of a plan in [`Results::study_plans`].
    Simple(u32),
    /// No QIF element has this number.
    Missing(u32),
    /// The number belongs to something other than a simple plan in the study plan list.
    WrongKind(u32),
    /// A section passed over by the reader also uses this number.
    Ambiguous(u32),
    /// A reference into another document, left unresolved.
    External {
        /// Local number of the external document reference.
        document: u32,
        /// Number of the plan in that document (`xId`).
        id: u32,
    },
    /// An unreadable or repeated `StudyId`.
    Invalid,
}

/// A `SimpleStudyResults` in this document.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SimpleStudy {
    /// The study result's own number, distinct from the plan's `StudyId`.
    pub id: u32,
    /// The associated study plan, independent of the measurement reports.
    pub plan: StudyPlanReference,
    /// The reported evaluation, even when some of the inputs are unavailable.
    pub status: Option<Status>,
    /// The reported positive sample count, independent of the number of reports.
    /// A missing or unreadable count is named in [`Results::skipped`].
    pub number_of_samples: Option<u64>,
    /// Reported samples per subgroup, independent of the plan. An unreadable
    /// or repeated size is named in [`Results::skipped`] with the result's ID.
    pub subgroup_size: Option<u64>,
    /// The source choice, in the order the study gives it.
    pub inputs: StudyInputs,
}

/// Which reports a study names. No address or other document is opened.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StudyInputs {
    /// The optional source choice was absent.
    Omitted,
    /// The list was present, even if empty or damaged.
    ResultsIds {
        /// The list's own `n`, if readable. Never used to allocate storage.
        declared: Option<u32>,
        /// One answer per entry, including repetitions.
        entries: Vec<StudyInput>,
    },
    /// References by persistent identifier, not resolved.
    ResultsQPIds,
    /// References to external files, not resolved.
    ResultsFiles,
    /// More than one source choice. None was selected.
    Conflicting,
}

/// One entry in `ResultsIds`. Only [`Self::ResultSet`] establishes a local link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StudyInput {
    /// The [`ResultSet::id`](super::ResultSet::id) of a report in this document.
    ResultSet(u32),
    /// No QIF element has this number.
    Missing(u32),
    /// The number belongs to something other than a report in the results table.
    WrongKind(u32),
    /// A second element in a section passed over by the reader has this number.
    Ambiguous(u32),
    /// A reference into another document, left unresolved.
    External {
        /// Number of the external document reference in this file.
        document: u32,
        /// Number of the object in that document (`xId`).
        id: u32,
    },
    /// An unreadable number or a list member other than `Id`.
    Invalid,
}

impl StudyInputs {
    /// Whether a nonempty list names exactly its declared number of distinct local reports.
    /// This does not evaluate the study, its sample count or any of the readings.
    pub fn is_complete(&self) -> bool {
        let Self::ResultsIds {
            declared: Some(n),
            entries,
        } = self
        else {
            return false;
        };
        let mut seen = BTreeSet::new();
        !entries.is_empty()
            && entries.len() == *n as usize
            && entries
                .iter()
                .all(|e| matches!(e, StudyInput::ResultSet(i) if seen.insert(i)))
    }
}

fn samples(at: Option<At<'_, '_>>) -> Option<u64> {
    at.and_then(|c| c.text().parse().ok()).filter(|n| *n > 0)
}

fn subgroup_size(record: At<'_, '_>, number: u32, unread: &mut Unread) -> Option<u64> {
    let size = match record.only("SubgroupSize") {
        Ok(None) => return None,
        Ok(field) => samples(field),
        Err(_) => None,
    };
    if size.is_none() {
        unread.add(Some(record.name()), "SubgroupSize", Some(number));
    }
    size
}

/// The number written in the element and, for an external link, the target in that
/// document. A damaged `xId` must never turn an external reference into a local one.
fn reference(at: At<'_, '_>) -> Option<(u32, Option<u32>)> {
    let number = id(at.text())?;
    let external = match at.given("xId") {
        Some(value) => Some(id(value)?),
        None => None,
    };
    Some((number, external))
}

fn plan_reference(study: At<'_, '_>) -> StudyPlanReference {
    let at = match study.only("StudyId") {
        Ok(None) => return StudyPlanReference::Omitted,
        Ok(Some(at)) => at,
        Err(_) => return StudyPlanReference::Invalid,
    };
    match reference(at) {
        Some((number, None)) => StudyPlanReference::Missing(number),
        Some((document, Some(id))) => StudyPlanReference::External { document, id },
        None => StudyPlanReference::Invalid,
    }
}

fn plans(list: At<'_, '_>, unread: &mut Unread) -> Result<Vec<SimpleStudyPlan>, Wrong> {
    let mut plans = Vec::new();
    for plan in list.children() {
        if plan.name() != "SimpleStudyPlan" {
            unread.add(Some(list.name()), plan.name(), plan.number());
            continue;
        }
        let number = plan.id()?;
        for field in plan.children() {
            if !matches!(field.name(), "NumberOfSamples" | "SubgroupSize") {
                unread.add(Some(plan.name()), field.name(), Some(number));
            }
        }
        let count = samples(plan.only("NumberOfSamples").ok().flatten());
        if count.is_none() {
            unread.add(Some(plan.name()), "NumberOfSamples", Some(number));
        }
        plans.push(SimpleStudyPlan {
            id: number,
            number_of_samples: count,
            subgroup_size: subgroup_size(plan, number, unread),
        });
    }
    Ok(plans)
}

pub(super) fn read(stats: At<'_, '_>, unread: &mut Unread, out: &mut Results) -> Result<(), Wrong> {
    if stats.children().next().is_none() {
        unread.add(None, "Statistics", None);
    }
    for child in stats.children() {
        if !matches!(
            child.name(),
            "StatisticalStudiesResults" | "StatisticalStudyPlans"
        ) {
            unread.add(Some(stats.name()), child.name(), None);
        }
    }
    if let Some(list) = stats.only("StatisticalStudyPlans")? {
        out.study_plans = plans(list, unread)?;
    }
    let Some(list) = stats.only("StatisticalStudiesResults")? else {
        return Ok(());
    };
    for study in list.children() {
        if study.name() != "SimpleStudyResults" {
            unread.add(Some(list.name()), study.name(), study.number());
            continue;
        }
        let number = study.id()?;
        let mut inputs = StudyInputs::Omitted;
        for part in study.children() {
            match part.name() {
                "Status" | "StudyId" | "NumberOfSamples" | "SubgroupSize" => continue,
                "ResultsIds" if inputs == StudyInputs::Omitted => {
                    inputs = StudyInputs::ResultsIds {
                        declared: part.given("n").and_then(|n| n.parse().ok()),
                        entries: part.children().map(input).collect(),
                    };
                    continue;
                }
                "ResultsQPIds"
                    if matches!(inputs, StudyInputs::Omitted | StudyInputs::ResultsQPIds) =>
                {
                    inputs = StudyInputs::ResultsQPIds;
                }
                "ResultsFiles" if inputs == StudyInputs::Omitted => {
                    inputs = StudyInputs::ResultsFiles;
                }
                "ResultsIds" | "ResultsQPIds" | "ResultsFiles" => inputs = StudyInputs::Conflicting,
                _ => {}
            }
            unread.add(Some(study.name()), part.name(), Some(number));
        }
        let count = samples(study.only("NumberOfSamples")?);
        if count.is_none() {
            unread.add(Some(study.name()), "NumberOfSamples", Some(number));
        }
        out.studies.push(SimpleStudy {
            id: number,
            plan: plan_reference(study),
            status: status(study.only("Status")?, number, &mut out.skipped),
            number_of_samples: count,
            subgroup_size: subgroup_size(study, number, unread),
            inputs,
        });
    }
    Ok(())
}

fn status(at: Option<At<'_, '_>>, of: u32, skipped: &mut Vec<Skipped>) -> Option<Status> {
    let mut words = at.into_iter().flat_map(At::children);
    let mut text = "";
    if let (Some(word), None) = (words.next(), words.next()) {
        text = word.text();
        match (word.name(), text) {
            ("StatsEvalStatusEnum", "PASS") => return Some(Status::Pass),
            ("StatsEvalStatusEnum", "FAIL") => return Some(Status::Fail),
            ("StatsEvalStatusEnum", "INFORMATIONAL") => return Some(Status::Informational),
            ("StatsEvalStatusEnum", "UNDEFINED") => return Some(Status::Undefined),
            ("OtherStatsEvalStatus", value) => return Some(Status::Other(value.to_owned())),
            _ => {}
        }
    }
    skipped.push(Skipped::Status {
        of,
        text: text.to_owned(),
    });
    None
}

fn input(entry: At<'_, '_>) -> StudyInput {
    if entry.name() != "Id" {
        return StudyInput::Invalid;
    }
    match reference(entry) {
        Some((number, None)) => StudyInput::Missing(number),
        Some((document, Some(id))) => StudyInput::External { document, id },
        None => StudyInput::Invalid,
    }
}

/// A number can be requested as both a report and a plan. Count its occurrences
/// first, then identify unique targets by membership in the two tables.
#[derive(Clone, Copy)]
enum Target {
    Missing,
    Other,
    Ambiguous,
    Report,
    Plan,
}

/// Check all requested local numbers in one bounded scan. Even a link to a report
/// or plan we read can be ambiguous: a skipped section can reuse its ID.
pub(super) fn resolve(text: &str, nodes: usize, out: &mut Results) -> Result<(), ReadError> {
    let mut targets = BTreeMap::new();
    for study in &out.studies {
        if let StudyPlanReference::Missing(n) = study.plan {
            targets.insert(n, Target::Missing);
        }
        if let StudyInputs::ResultsIds { entries, .. } = &study.inputs {
            for entry in entries {
                if let StudyInput::Missing(n) = *entry {
                    targets.insert(n, Target::Missing);
                }
            }
        }
    }
    if targets.is_empty() {
        return Ok(());
    }
    let mut reader = xml::Reader::new(text, nodes);
    while let Some(event) = reader.next_event()? {
        let xml::Event::Start(e) = event else {
            continue;
        };
        if !e.ours {
            reader.skip_element()?;
        } else if let Some((_, value)) = e.given.iter().find(|(name, _)| name == "id")
            && let Some(n) = id(value.trim_matches(xml::SPACES))
            && let Some(target) = targets.get_mut(&n)
        {
            *target = match target {
                Target::Missing => Target::Other,
                _ => Target::Ambiguous,
            };
        }
    }
    for set in &out.sets {
        if let Some(target @ Target::Other) = targets.get_mut(&set.id) {
            *target = Target::Report;
        }
    }
    for plan in &out.study_plans {
        if let Some(target @ Target::Other) = targets.get_mut(&plan.id) {
            *target = Target::Plan;
        }
    }
    for study in &mut out.studies {
        if let StudyPlanReference::Missing(n) = study.plan {
            study.plan = match targets.get(&n) {
                Some(Target::Plan) => StudyPlanReference::Simple(n),
                Some(Target::Other | Target::Report) => StudyPlanReference::WrongKind(n),
                Some(Target::Ambiguous) => StudyPlanReference::Ambiguous(n),
                _ => StudyPlanReference::Missing(n),
            };
        }
        if let StudyInputs::ResultsIds { entries, .. } = &mut study.inputs {
            for entry in entries {
                if let StudyInput::Missing(n) = *entry {
                    *entry = match targets.get(&n) {
                        Some(Target::Report) => StudyInput::ResultSet(n),
                        Some(Target::Other | Target::Plan) => StudyInput::WrongKind(n),
                        Some(Target::Ambiguous) => StudyInput::Ambiguous(n),
                        _ => StudyInput::Missing(n),
                    };
                }
            }
        }
    }
    Ok(())
}
