// Written for solidcorex (docs/research/100-step-pmi.md); moved from scx-step's `pmi.rs`. Apache-2.0.
//! The records of one part together, and carrying them from one kind of item to another.

use crate::datum::Datum;
use crate::dimension::{Dimension, Measured};
use crate::general::General;
use crate::note::{Note, NoteOn};
use crate::standard::Standard;
use crate::target::{Target, TargetKind};
use crate::tolerance::Tolerance;

/// The semantic PMI of one part.
#[derive(Clone, Debug, PartialEq)]
pub struct Pmi<I> {
    /// The dimensioning standard, written and read with the part's records.
    pub standard: Option<Standard>,
    /// Its datums.
    pub datums: Vec<Datum<I>>,
    /// Its dimensions.
    pub dimensions: Vec<Dimension<I>>,
    /// Its geometric tolerances.
    pub tolerances: Vec<Tolerance<I>>,
    /// Its datum targets.
    pub targets: Vec<Target<I>>,
    /// Its text notes.
    pub notes: Vec<Note<I>>,
    /// The general tolerances of its dimensions.
    pub general: Vec<General>,
    /// The geometric tolerances of the whole part (all over): as [`Self::tolerances`], but with
    /// no items.
    pub overall: Vec<Tolerance<I>>,
}

impl<I> Default for Pmi<I> {
    fn default() -> Self {
        Self {
            standard: None,
            datums: Vec::new(),
            dimensions: Vec::new(),
            tolerances: Vec::new(),
            targets: Vec::new(),
            notes: Vec::new(),
            general: Vec::new(),
            overall: Vec::new(),
        }
    }
}

/// One record of a [`Pmi`], by its index in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Record {
    /// A datum.
    Datum(usize),
    /// A dimension.
    Dimension(usize),
    /// A tolerance.
    Tolerance(usize),
    /// A datum target.
    Target(usize),
    /// A text note.
    Note(usize),
    /// A general tolerance.
    General(usize),
    /// A geometric tolerance of the whole part.
    Overall(usize),
}

impl<I> Pmi<I> {
    /// Whether it has no record (a standard alone is not written).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.datums.is_empty()
            && self.dimensions.is_empty()
            && self.tolerances.is_empty()
            && self.targets.is_empty()
            && self.notes.is_empty()
            && self.general.is_empty()
            && self.overall.is_empty()
    }

    /// Each record with each item replaced by what `f` makes of it (none, one or several);
    /// a record with an item `f` refuses is left out, listed with the first refusal, and so is
    /// a note on such a record, with the record's refusal. A note on a record keeps to it where
    /// its index moves; one on a record there is none of stays as it is, for the writer to
    /// refuse. The standard is kept.
    pub fn map<J, X: Clone>(
        &self,
        mut f: impl FnMut(&I) -> Result<Vec<J>, X>,
    ) -> (Pmi<J>, Vec<(Record, X)>) {
        let mut out = Pmi {
            standard: self.standard,
            general: self.general.clone(),
            ..Pmi::default()
        };
        let mut left = Vec::new();
        let mut all = |items: &[I]| -> Result<Vec<J>, X> {
            let mut v = Vec::new();
            for i in items {
                v.extend(f(i)?);
            }
            Ok(v)
        };
        for (k, d) in self.datums.iter().enumerate() {
            match all(&d.items) {
                Ok(items) => out.datums.push(Datum {
                    letters: d.letters.clone(),
                    items,
                }),
                Err(x) => left.push((Record::Datum(k), x)),
            }
        }
        for (k, d) in self.dimensions.iter().enumerate() {
            let measured = match &d.measured {
                Measured::Size { size, items } => {
                    all(items).map(|items| Measured::Size { size: *size, items })
                }
                Measured::Pattern { size, features } => features
                    .iter()
                    .map(|f| all(f))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|features| Measured::Pattern {
                        size: *size,
                        features,
                    }),
                Measured::Distance { location, from, to } => all(from).and_then(|from| {
                    Ok(Measured::Distance {
                        location: *location,
                        from,
                        to: all(to)?,
                    })
                }),
                Measured::Angle { from, to } => {
                    all(from).and_then(|from| Ok(Measured::Angle { from, to: all(to)? }))
                }
            };
            match measured {
                Ok(measured) => out.dimensions.push(Dimension {
                    measured,
                    value: d.value,
                    limits: d.limits.clone(),
                    qualifier: d.qualifier,
                    datum: d.datum.clone(),
                }),
                Err(x) => left.push((Record::Dimension(k), x)),
            }
        }
        for (k, t) in self.tolerances.iter().enumerate() {
            match t.map(&mut all) {
                Ok(t) => out.tolerances.push(t),
                Err(x) => left.push((Record::Tolerance(k), x)),
            }
        }
        for (k, t) in self.targets.iter().enumerate() {
            let kind = match &t.kind {
                TargetKind::Placed {
                    shape,
                    at,
                    on,
                    movable,
                } => all(on).map(|on| TargetKind::Placed {
                    shape: *shape,
                    at: *at,
                    on,
                    movable: *movable,
                }),
                TargetKind::Area(items) => all(items).map(TargetKind::Area),
                TargetKind::Curve(items) => all(items).map(TargetKind::Curve),
            };
            match kind {
                Ok(kind) => out.targets.push(Target {
                    datum: t.datum.clone(),
                    id: t.id.clone(),
                    kind,
                }),
                Err(x) => left.push((Record::Target(k), x)),
            }
        }
        for (k, t) in self.overall.iter().enumerate() {
            match t.map(&mut all) {
                Ok(t) => out.overall.push(t),
                Err(x) => left.push((Record::Overall(k), x)),
            }
        }
        let moved = Moved::new(&left);
        for (k, n) in self.notes.iter().enumerate() {
            let on = match &n.on {
                NoteOn::Part => Ok(NoteOn::Part),
                NoteOn::Items(items) => all(items).map(NoteOn::Items),
                NoteOn::Record(r) => moved.to(*r).map(NoteOn::Record),
            };
            match on {
                Ok(on) => out.notes.push(Note {
                    lines: n.lines.clone(),
                    on,
                }),
                Err(x) => left.push((Record::Note(k), x)),
            }
        }
        (out, left)
    }
}

/// Where the records of a [`Pmi`] go when some are left out: those, in their order.
struct Moved<X>(Vec<(Record, X)>);

impl<X: Clone> Moved<X> {
    /// Without those of `left`.
    fn new(left: &[(Record, X)]) -> Self {
        let mut left = left.to_vec();
        left.sort_by_key(|l| l.0);
        Self(left)
    }

    /// How many left out are before `record`.
    fn before(&self, record: Record) -> usize {
        self.0.partition_point(|l| l.0 < record)
    }

    /// Where `record` goes, or why it was left out.
    fn to(&self, record: Record) -> Result<Record, X> {
        let at = self.before(record);
        if let Some((_, x)) = self.0.get(at).filter(|l| l.0 == record) {
            return Err(x.clone());
        }
        let gone = |first: Record| at - self.before(first);
        Ok(match record {
            Record::Datum(k) => Record::Datum(k - gone(Record::Datum(0))),
            Record::Dimension(k) => Record::Dimension(k - gone(Record::Dimension(0))),
            Record::Tolerance(k) => Record::Tolerance(k - gone(Record::Tolerance(0))),
            Record::Target(k) => Record::Target(k - gone(Record::Target(0))),
            Record::Overall(k) => Record::Overall(k - gone(Record::Overall(0))),
            Record::Note(_) | Record::General(_) => record,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::Note;

    /// A note keeps to its record where records before it are left out, goes with the record's
    /// own refusal where that one is, and a note on items goes by them.
    #[test]
    fn a_note_follows_its_record() {
        let datum = |letters: &str, item: u8| Datum {
            letters: letters.to_owned(),
            items: vec![item],
        };
        let pmi = Pmi {
            datums: vec![datum("A", 1), datum("B", 2), datum("C", 3)],
            notes: vec![
                Note::new("part", NoteOn::Part),
                Note::new("on A", NoteOn::Record(Record::Datum(0))),
                Note::new("on B", NoteOn::Record(Record::Datum(1))),
                Note::new("on C", NoteOn::Record(Record::Datum(2))),
                Note::new("on 2", NoteOn::Items(vec![2])),
                Note::new("on 3", NoteOn::Items(vec![3])),
            ],
            ..Pmi::default()
        };
        let (got, left) = pmi.map(|&i| if i == 2 { Err(i) } else { Ok(vec![i, i + 10]) });
        assert_eq!(
            left,
            [
                (Record::Datum(1), 2),
                (Record::Note(2), 2),
                (Record::Note(4), 2)
            ]
        );
        let notes: Vec<_> = got.notes.iter().map(|n| (n.text(), n.on.clone())).collect();
        assert_eq!(
            notes,
            [
                ("part".to_owned(), NoteOn::Part),
                ("on A".to_owned(), NoteOn::Record(Record::Datum(0))),
                ("on C".to_owned(), NoteOn::Record(Record::Datum(1))),
                ("on 3".to_owned(), NoteOn::Items(vec![3, 13])),
            ]
        );
    }

    /// Notes count by what they are on, and are no PMI elements (RP 4.1 §7.4.3, §10.1.1).
    #[test]
    fn notes_are_counted_by_what_they_are_on() {
        let pmi = Pmi {
            datums: vec![Datum {
                letters: "A".to_owned(),
                items: vec![0],
            }],
            notes: vec![
                Note::new("a\nb", NoteOn::Part),
                Note::new("c", NoteOn::Items(vec![0])),
                Note::new("d", NoteOn::Items(vec![0])),
                Note::new("e", NoteOn::Record(Record::Datum(0))),
            ],
            ..Pmi::default()
        };
        assert_eq!(pmi.note_counts().map(|c| c.1), [4, 1, 2, 1]);
        assert_eq!(pmi.counts()[0].1, 1);
        assert_eq!(pmi.notes[0].lines.len(), 2);
        assert_eq!(pmi.notes[0].text(), "a\nb");
    }
}
