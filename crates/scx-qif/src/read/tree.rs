// Written for solidcorex. Apache-2.0.
//! The elements of a document, those a reader asks for, as a flat list.

use std::borrow::Cow;
use std::collections::BTreeMap;

use scx_xml::{Attribute, Event, Limits, Position, Reader};

use super::error::{Malformed, ReadError};
use crate::NAMESPACE;
use crate::uuid::Uuid;

/// The most elements a reader keeps of one document. The largest of the DMSC's sample models,
/// 3 MB, has under a hundred thousand.
pub const MAX_ELEMENTS: usize = 1 << 22;

struct Node<'a> {
    name: &'a str,
    given: Vec<Attribute<'a>>,
    text: Cow<'a, str>,
    at: Position,
    /// The first child and the next sibling, by index; 0, the root's, for none.
    first: usize,
    next: usize,
}

/// A document's elements in document order, the root first.
pub(crate) struct Tree<'a> {
    nodes: Vec<Node<'a>>,
}

/// An element of a [`Tree`].
#[derive(Clone, Copy)]
pub(crate) struct At<'t, 'a> {
    tree: &'t Tree<'a>,
    index: usize,
}

impl<'a> Tree<'a> {
    /// The elements of `text` that `keep` wants, asked with the names of an element's parent
    /// and its own; the root is asked for as a child of `""`. What is not wanted is passed over
    /// with everything in it, and so is any element of another namespace.
    ///
    /// # Errors
    ///
    /// [`ReadError::NotQif`] for another root, [`ReadError::Version`] for a version other than
    /// 3, and what the XML is refused for.
    pub fn read(
        text: &'a str,
        mut keep: impl FnMut(&str, &str) -> bool,
    ) -> Result<Self, ReadError> {
        let mut reader = Reader::with_limits(text, Limits::default());
        let mut nodes: Vec<Node<'a>> = Vec::new();
        // The open elements, each with its last child.
        let mut open: Vec<(usize, usize)> = Vec::new();
        while let Some(event) = reader.next_event()? {
            match event {
                Event::Start(e) => {
                    let ours = e.name.namespace() == Some(NAMESPACE);
                    let name = e.name.local();
                    let parent = open.last().and_then(|o| nodes.get(o.0));
                    match parent {
                        None => {
                            if !ours || name != "QIFDocument" {
                                return Err(ReadError::NotQif);
                            }
                            version(e.attribute(None, "versionQIF"))?;
                        }
                        Some(p) if !ours || !keep(p.name, name) => {
                            reader.skip_element()?;
                            continue;
                        }
                        Some(_) => {}
                    }
                    if nodes.len() >= MAX_ELEMENTS {
                        return Err(ReadError::TooManyElements);
                    }
                    let index = nodes.len();
                    if let Some((parent, last)) = open.last_mut() {
                        let (from, after) = if *last == 0 {
                            (*parent, false)
                        } else {
                            (*last, true)
                        };
                        if let Some(n) = nodes.get_mut(from) {
                            *(if after { &mut n.next } else { &mut n.first }) = index;
                        }
                        *last = index;
                    }
                    nodes.push(Node {
                        name,
                        given: e.attributes,
                        text: Cow::Borrowed(""),
                        at: e.position,
                        first: 0,
                        next: 0,
                    });
                    open.push((index, 0));
                }
                Event::Text(t) if !t.is_blank() => {
                    if let Some(n) = open.last().and_then(|o| nodes.get_mut(o.0)) {
                        if n.text.is_empty() {
                            n.text = t.text;
                        } else {
                            n.text.to_mut().push_str(&t.text);
                        }
                    }
                }
                Event::End(_) => {
                    open.pop();
                }
                _ => {}
            }
        }
        if nodes.is_empty() {
            return Err(ReadError::NotQif);
        }
        Ok(Self { nodes })
    }

    pub const fn root(&self) -> At<'_, 'a> {
        At {
            tree: self,
            index: 0,
        }
    }

    /// Every element with a number, by it.
    pub fn by_id(&self) -> Result<BTreeMap<u32, At<'_, 'a>>, ReadError> {
        let mut out = BTreeMap::new();
        for index in 0..self.nodes.len() {
            let at = At { tree: self, index };
            if at.given("id").is_some() && out.insert(at.id()?, at).is_some() {
                return Err(at.wrong(Malformed::RepeatedId));
            }
        }
        Ok(out)
    }
}

/// `versionQIF`: any 3 is read by the schemas of 3.0, whose elements later ones keep.
fn version(v: Option<&str>) -> Result<(), ReadError> {
    match v.map(str::trim) {
        Some(v) if v == "3" || v.starts_with("3.") => Ok(()),
        v => Err(ReadError::Version(v.unwrap_or_default().to_owned())),
    }
}

impl<'t, 'a> At<'t, 'a> {
    fn node(self) -> Option<&'t Node<'a>> {
        self.tree.nodes.get(self.index)
    }

    pub fn name(self) -> &'t str {
        self.node().map_or("", |n| n.name)
    }

    /// Its own text without white space round it.
    pub fn text(self) -> &'t str {
        self.node().map_or("", |n| n.text.trim())
    }

    pub fn given(self, name: &str) -> Option<&'t str> {
        self.node()?
            .given
            .iter()
            .find(|a| a.name.is(None, name))
            .map(|a| a.value.trim())
    }

    pub fn children(self) -> impl Iterator<Item = At<'t, 'a>> {
        let tree = self.tree;
        let mut next = self.node().map_or(0, |n| n.first);
        std::iter::from_fn(move || {
            let index = next;
            if index == 0 {
                return None;
            }
            next = tree.nodes.get(index).map_or(0, |n| n.next);
            Some(At { tree, index })
        })
    }

    pub fn child(self, name: &str) -> Option<At<'t, 'a>> {
        self.children().find(|c| c.name() == name)
    }

    /// The first element at `path`, each the first of its name in the one before.
    pub fn find(self, path: &[&str]) -> Option<At<'t, 'a>> {
        path.iter().try_fold(self, |at, name| at.child(name))
    }

    pub fn wrong(self, what: Malformed) -> ReadError {
        ReadError::Malformed {
            at: self.node().map_or(Position::START, |n| n.at),
            what,
        }
    }

    /// Its number (`QIFIdType`).
    pub fn id(self) -> Result<u32, ReadError> {
        self.given("id")
            .and_then(id)
            .ok_or_else(|| self.wrong(Malformed::Id))
    }

    /// The identifier it holds.
    pub fn uuid(self) -> Result<Uuid, ReadError> {
        Uuid::new(self.text()).map_err(|_| self.wrong(Malformed::Uuid))
    }
}

/// The number `text` writes as an id (`[1-9][0-9]*`, 32 bits).
pub(crate) fn id(text: &str) -> Option<u32> {
    let plain = text.bytes().all(|c| c.is_ascii_digit()) && !text.starts_with('0');
    text.parse().ok().filter(|_| plain)
}

/// The number `text` writes, finite. The schemas have `xs:decimal` or `xs:double`; neither
/// `INF` nor `NaN` is a measure.
pub(crate) fn number(text: &str) -> Option<f64> {
    let plain = text
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E'));
    if !plain {
        return None;
    }
    text.parse().ok().filter(|x: &f64| x.is_finite())
}
