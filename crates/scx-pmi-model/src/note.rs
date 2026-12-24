// Written for solidcorex (docs/research/100-step-pmi.md). Apache-2.0.
//! Text notes: what a drawing says in words, on the part, a feature of it or another record.

use crate::part::Record;

/// A text note (CAx-IF recommended practice 4.1 §7.4, `semantic text`): text a person reads and
/// a system keeps editable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note<I> {
    /// Its lines, at least one, in order. A line may itself hold line breaks: some systems keep
    /// a whole note in one.
    pub lines: Vec<Line>,
    /// What it is on.
    pub on: NoteOn<I>,
}

/// One line of a note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The name of the variable that holds it in its system; may be empty.
    pub name: String,
    /// Its text, as given.
    pub text: String,
}

/// What a note is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteOn<I> {
    /// The whole part, such as its general notes.
    Part,
    /// A feature: its items, at least one.
    Items(Vec<I>),
    /// Another record of the same part. A note on a frame of a composite tolerance is on that
    /// tolerance. Never a note.
    Record(Record),
}

impl<I> Note<I> {
    /// A note of `text`, one unnamed line for each of its lines.
    #[must_use]
    pub fn new(text: &str, on: NoteOn<I>) -> Self {
        Self {
            lines: text
                .split('\n')
                .map(|line| Line {
                    name: String::new(),
                    text: line.to_owned(),
                })
                .collect(),
            on,
        }
    }

    /// Its text: the lines, a line break between two.
    #[must_use]
    pub fn text(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|l| l.text.as_str()).collect();
        lines.join("\n")
    }
}
