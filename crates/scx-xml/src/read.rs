// Written for solidcorex. Apache-2.0.
//! The pull reader: one document's text as a stream of events.

use std::borrow::Cow;

use crate::chars::{forbidden, is_char, is_name_char, is_name_start, is_space, split_qname};
use crate::error::{Limit, Position, Refusal, Unsupported, XmlError};
use crate::name::{Fault, Name, Scope, first_repeated};

/// What a reader refuses beyond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// The deepest nesting: the root element is at depth 1.
    pub depth: usize,
    /// The most attributes of one element, its namespace declarations among them.
    pub attributes: usize,
    /// The longest name of an element, attribute, entity, instruction or namespace, in bytes of
    /// UTF-8, its prefix included.
    pub name: usize,
    /// The most nodes of the document: elements, attributes, namespace declarations, runs of
    /// text, comments and processing instructions together.
    pub nodes: usize,
}

impl Default for Limits {
    /// 256 deep, 256 attributes, names of 1024 bytes, 2²⁴ (about 16.8 million) nodes.
    fn default() -> Self {
        Self {
            depth: 256,
            attributes: 256,
            name: 1024,
            nodes: 1 << 24,
        }
    }
}

impl Limits {
    /// These limits with elements nested up to `depth`.
    #[must_use]
    pub const fn with_depth(self, depth: usize) -> Self {
        Self { depth, ..self }
    }

    /// These limits with up to `attributes` on an element.
    #[must_use]
    pub const fn with_attributes(self, attributes: usize) -> Self {
        Self { attributes, ..self }
    }

    /// These limits with names of up to `name` bytes.
    #[must_use]
    pub const fn with_name(self, name: usize) -> Self {
        Self { name, ..self }
    }

    /// These limits with up to `nodes` in the document.
    #[must_use]
    pub const fn with_nodes(self, nodes: usize) -> Self {
        Self { nodes, ..self }
    }
}

/// One step through a document.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event<'a> {
    /// A start tag, or the start of an empty-element tag.
    Start(Element<'a>),
    /// An end tag. An empty-element tag gives one too, right after its start.
    End(End<'a>),
    /// Text inside the root element.
    Text(Text<'a>),
    /// A processing instruction.
    Instruction(Instruction<'a>),
}

impl Event<'_> {
    /// Where the event starts in the document.
    #[must_use]
    pub const fn position(&self) -> Position {
        match self {
            Self::Start(e) => e.position,
            Self::End(e) => e.position,
            Self::Text(t) => t.position,
            Self::Instruction(i) => i.position,
        }
    }
}

/// A start tag.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Element<'a> {
    /// The element's name.
    pub name: Name<'a>,
    /// Its attributes in document order, without the namespace declarations.
    pub attributes: Vec<Attribute<'a>>,
    /// Where the tag starts.
    pub position: Position,
}

impl Element<'_> {
    /// The value of the attribute `local` in `namespace` (`None` for a name without a prefix).
    #[must_use]
    pub fn attribute(&self, namespace: Option<&str>, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|a| a.name.is(namespace, local))
            .map(|a| a.value.as_ref())
    }
}

/// An attribute.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Attribute<'a> {
    /// The attribute's name. One without a prefix is in no namespace.
    pub name: Name<'a>,
    /// Its value: references replaced, and each line end and tab a space (§3.3.3).
    pub value: Cow<'a, str>,
    /// Where its name starts.
    pub position: Position,
}

/// An end tag.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct End<'a> {
    /// The name of the element that ends.
    pub name: Name<'a>,
    /// Where the end tag starts; for an empty-element tag, where that tag does.
    pub position: Position,
}

/// All the text between two tags or instructions. References are replaced, CDATA sections
/// joined in, comments left out and line ends made line feeds (§2.11). Never empty; white space
/// alone is text too.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Text<'a> {
    /// The text.
    pub text: Cow<'a, str>,
    /// Where it starts.
    pub position: Position,
}

impl Text<'_> {
    /// Whether the text is only white space (§2.3), as between the tags of an indented document.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.text.chars().all(is_space)
    }
}

/// A processing instruction (§2.6).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Instruction<'a> {
    /// The application it is for.
    pub target: &'a str,
    /// What it says, from the first character that is not white space.
    pub data: Cow<'a, str>,
    /// Where it starts.
    pub position: Position,
}

/// An open element.
#[derive(Clone, Debug)]
struct Open<'a> {
    /// The name as the start tag writes it, which the end tag must repeat.
    raw: &'a str,
    name: Name<'a>,
}

/// What a `<` begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Markup {
    Start,
    End,
    Comment,
    Section,
    Instruction,
}

/// Reads one document's text, event by event.
///
/// The events borrow the text, not the reader, so a caller can keep them.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    text: &'a str,
    /// The offset of the next character to read.
    at: usize,
    /// The last offset whose position was asked for, and that position: positions are counted
    /// on from here.
    counted: (usize, Position),
    limits: Limits,
    nodes: usize,
    open: Vec<Open<'a>>,
    scope: Scope<'a>,
    /// Whether the start of the document (a byte order mark, the XML declaration) is read.
    begun: bool,
    root_seen: bool,
    /// The last event started an empty element, here: its end comes next.
    empty: Option<Position>,
    failed: Option<XmlError>,
}

impl<'a> Reader<'a> {
    /// A reader of `text` with the default [`Limits`]. [`decode`](crate::decode) makes the text
    /// of a file's bytes.
    ///
    /// The text is taken as decoded: the encoding its declaration names is not compared with
    /// anything.
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        Self::with_limits(text, Limits::default())
    }

    /// A reader of `text` that refuses what is beyond `limits`.
    #[must_use]
    pub fn with_limits(text: &'a str, limits: Limits) -> Self {
        let at = if text.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            text,
            at,
            counted: (at, Position::START),
            limits,
            nodes: 0,
            open: Vec::new(),
            scope: Scope::default(),
            begun: false,
            root_seen: false,
            empty: None,
            failed: None,
        }
    }

    /// The next event, or `None` after the whole document.
    ///
    /// After an error every further call gives the same error.
    pub fn next_event(&mut self) -> Result<Option<Event<'a>>, XmlError> {
        if let Some(e) = &self.failed {
            return Err(e.clone());
        }
        let event = self.read();
        if let Err(e) = &event {
            self.failed = Some(e.clone());
        }
        event
    }

    /// Reads on to the end of the innermost open element, its end tag included. Right after a
    /// [`Event::Start`], that skips the element. What is skipped is checked and counted like the
    /// rest.
    pub fn skip_element(&mut self) -> Result<(), XmlError> {
        let depth = self.depth();
        while depth > 0 && self.depth() >= depth {
            self.next_event()?;
        }
        Ok(())
    }

    /// How many elements are open. A [`Event::Start`] counts its own element, a [`Event::End`]
    /// no longer does.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.open.len()
    }

    /// The name that a value such as `xsi:type`'s writes, by the declarations in scope (those of
    /// the innermost open element); a value without a prefix is in the default namespace. White
    /// space around it is ignored. `None` when it is no qualified name or its prefix is not
    /// declared.
    #[must_use]
    pub fn resolve<'v>(&self, value: &'v str) -> Option<Name<'v>>
    where
        'a: 'v,
    {
        self.scope.value_name(value.trim_matches(is_space))
    }

    // ---- positions and refusals ----

    fn rest(&self) -> &'a str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// The position of the character at `offset`.
    fn position(&mut self, offset: usize) -> Position {
        // Only an error looks back, once.
        let (from, start) = if offset < self.counted.0 {
            (0, Position::START)
        } else {
            self.counted
        };
        let position = advance(self.text, from, offset, start);
        self.counted = (offset, position);
        position
    }

    fn refuse<T>(&mut self, offset: usize, cause: Refusal) -> Result<T, XmlError> {
        let at = self.position(offset);
        Err(XmlError::Refused { at, cause })
    }

    /// The document ends inside something.
    fn ended<T>(&mut self) -> Result<T, XmlError> {
        self.refuse(self.text.len(), Refusal::UnexpectedEnd)
    }

    fn exhaust<T>(&mut self, offset: usize, cause: Limit) -> Result<T, XmlError> {
        let at = self.position(offset);
        Err(XmlError::Exhausted { at, cause })
    }

    /// Counts one more node, at `offset`.
    fn count(&mut self, offset: usize) -> Result<(), XmlError> {
        if self.nodes >= self.limits.nodes {
            return self.exhaust(offset, Limit::Nodes(self.limits.nodes));
        }
        self.nodes += 1;
        Ok(())
    }

    /// Checks that `run`, which starts at the reader's place, holds only characters a document
    /// may.
    fn check(&mut self, run: &str) -> Result<(), XmlError> {
        match forbidden(run) {
            None => Ok(()),
            Some((i, c)) => self.refuse(self.at + i, Refusal::InvalidCharacter(c)),
        }
    }

    // ---- tokens ----

    /// Skips white space; whether there was any.
    fn spaces(&mut self) -> bool {
        let rest = self.rest();
        let skipped = rest.len() - rest.trim_start_matches(is_space).len();
        self.at += skipped;
        skipped > 0
    }

    /// Reads `token`, called `what` in the refusal.
    fn expect(&mut self, token: &str, what: &'static str) -> Result<(), XmlError> {
        let rest = self.rest();
        if rest.starts_with(token) {
            self.at += token.len();
            Ok(())
        } else if token.starts_with(rest) {
            self.ended()
        } else {
            self.refuse(self.at, Refusal::Expected(what))
        }
    }

    /// Reads up to `token` and over it; what came before it.
    fn until(&mut self, token: &str) -> Result<&'a str, XmlError> {
        let rest = self.rest();
        let Some(run) = rest.find(token).and_then(|end| rest.get(..end)) else {
            self.check(rest)?;
            return self.ended();
        };
        self.check(run)?;
        self.at += run.len() + token.len();
        Ok(run)
    }

    /// `Name` (§2.3), up to the length limit.
    fn name(&mut self) -> Result<&'a str, XmlError> {
        let rest = self.rest();
        if rest.is_empty() {
            return self.ended();
        }
        if !rest.starts_with(is_name_start) {
            return self.refuse(self.at, Refusal::InvalidName);
        }
        let mut len = 0;
        for c in rest.chars().take_while(|&c| is_name_char(c)) {
            len += c.len_utf8();
            if len > self.limits.name {
                return self.exhaust(self.at, Limit::NameLength(self.limits.name));
            }
        }
        if len == rest.len() {
            // No document ends in a name: this one is cut off, so it is not judged.
            return self.ended();
        }
        self.at += len;
        Ok(rest.get(..len).unwrap_or_default())
    }

    /// `QName` (NS §4): as written, and split at its colon.
    fn qualified_name(&mut self) -> Result<(&'a str, SplitName<'a>), XmlError> {
        let from = self.at;
        let raw = self.name()?;
        match split_qname(raw) {
            Some(split) => Ok((raw, split)),
            None => self.refuse(from, Refusal::InvalidName),
        }
    }

    /// A reference (§4.1), at its `&`: the character it stands for.
    fn reference(&mut self) -> Result<Cow<'a, str>, XmlError> {
        let from = self.at;
        self.at += 1;
        if !self.rest().starts_with('#') {
            let name = self.name()?;
            self.expect(";", "; after an entity's name")?;
            return match name {
                "lt" => Ok("<".into()),
                "gt" => Ok(">".into()),
                "amp" => Ok("&".into()),
                "apos" => Ok("'".into()),
                "quot" => Ok("\"".into()),
                _ => self.refuse(from, Refusal::UndeclaredEntity(name.to_string())),
            };
        }
        self.at += 1;
        let radix = if self.rest().starts_with('x') {
            self.at += 1;
            16
        } else {
            10
        };
        let mut code = 0_u32;
        let mut digits = 0;
        for d in self.rest().chars().map_while(|c| c.to_digit(radix)) {
            // Past the last character it only has to stay there.
            code = code.saturating_mul(radix).saturating_add(d);
            digits += 1;
        }
        self.at += digits;
        if self.rest().is_empty() {
            return self.ended();
        }
        if digits == 0 || !self.rest().starts_with(';') {
            return self.refuse(from, Refusal::InvalidReference);
        }
        self.at += 1;
        match char::from_u32(code) {
            Some(c) if is_char(c) => Ok(c.to_string().into()),
            Some(c) => self.refuse(from, Refusal::InvalidCharacter(c)),
            None => self.refuse(from, Refusal::InvalidReference),
        }
    }

    /// `AttValue` (§2.3), normalised as §3.3.3 says for an attribute without a declared type.
    fn value(&mut self) -> Result<Cow<'a, str>, XmlError> {
        let quote = match self.rest().chars().next() {
            Some(q @ ('"' | '\'')) => q,
            Some(_) => return self.refuse(self.at, Refusal::Expected("a quoted value")),
            None => return self.ended(),
        };
        self.at += 1;
        let mut out = Cow::Borrowed("");
        loop {
            let rest = self.rest();
            let stop = |c| c == quote || matches!(c, '<' | '&' | '\t' | '\n' | '\r');
            let run = rest.split(stop).next().unwrap_or_default();
            self.check(run)?;
            append(&mut out, run);
            self.at += run.len();
            match self.rest().chars().next() {
                None => return self.ended(),
                Some('<') => return self.refuse(self.at, Refusal::LessThanInValue),
                Some('&') => append_owned(&mut out, &self.reference()?),
                Some(c) if c == quote => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(_) => {
                    self.at += if self.rest().starts_with("\r\n") {
                        2
                    } else {
                        1
                    };
                    append(&mut out, " ");
                }
            }
        }
    }

    // ---- the document ----

    fn read(&mut self) -> Result<Option<Event<'a>>, XmlError> {
        if !self.begun {
            self.begun = true;
            self.declaration()?;
        }
        if let Some(position) = self.empty.take() {
            return Ok(self.close(position));
        }
        if self.open.is_empty() {
            self.outside()
        } else {
            self.content().map(Some)
        }
    }

    /// What the `<` at the reader's place begins.
    fn markup(&mut self) -> Result<Markup, XmlError> {
        const COMMENT: &str = "<!--";
        const SECTION: &str = "<![CDATA[";
        const DOCUMENT_TYPE: &str = "<!DOCTYPE";
        let rest = self.rest();
        if rest.starts_with("</") {
            return Ok(Markup::End);
        }
        if rest.starts_with("<?") {
            return Ok(Markup::Instruction);
        }
        if rest == "<" {
            return self.ended();
        }
        if !rest.starts_with("<!") {
            return Ok(Markup::Start);
        }
        if rest.starts_with(COMMENT) {
            return Ok(Markup::Comment);
        }
        if rest.starts_with(SECTION) {
            return Ok(Markup::Section);
        }
        if rest.starts_with(DOCUMENT_TYPE) {
            let at = self.position(self.at);
            let cause = Unsupported::DocumentType;
            return Err(XmlError::Unsupported { at, cause });
        }
        if [COMMENT, SECTION, DOCUMENT_TYPE]
            .iter()
            .any(|token| token.starts_with(rest))
        {
            return self.ended();
        }
        self.refuse(self.at, Refusal::Expected("a comment or a CDATA section"))
    }

    /// `XMLDecl` (§2.8), if the document starts with one.
    fn declaration(&mut self) -> Result<(), XmlError> {
        self.xml_declaration().map(|_| ())
    }

    /// [`Self::declaration`]; the encoding it names and where.
    pub(crate) fn xml_declaration(&mut self) -> Result<Option<(&'a str, Position)>, XmlError> {
        const OPENING: &str = "<?xml";
        let Some(after) = self.rest().strip_prefix(OPENING) else {
            return Ok(None);
        };
        if !after.starts_with(is_space) {
            // An instruction such as `<?xml-stylesheet`.
            return Ok(None);
        }
        self.at += OPENING.len();
        self.spaces();
        let from = self.at;
        let Some((version, _)) = self.pseudo_attribute("version")? else {
            return self.refuse(from, Refusal::Expected("the version of XML"));
        };
        // Any 1.x is read as 1.0 (§2.8).
        let minor = version.strip_prefix("1.").unwrap_or_default();
        if minor.is_empty() || !minor.bytes().all(|b| b.is_ascii_digit()) {
            return self.refuse(from, Refusal::Expected("version 1.0"));
        }
        let mut spaced = self.spaces();
        let mut encoding = None;
        let from = self.at;
        if spaced && let Some((name, position)) = self.pseudo_attribute("encoding")? {
            let known = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
            if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || !name.bytes().all(known) {
                return self.refuse(from, Refusal::Expected("the name of an encoding"));
            }
            encoding = Some((name, position));
            spaced = self.spaces();
        }
        let from = self.at;
        if spaced && let Some((value, _)) = self.pseudo_attribute("standalone")? {
            if !matches!(value, "yes" | "no") {
                return self.refuse(from, Refusal::Expected("yes or no"));
            }
            self.spaces();
        }
        self.expect("?>", "?> to end the XML declaration")?;
        Ok(encoding)
    }

    /// `name="value"` in the XML declaration, if `name` comes next: the value, and where the
    /// name is.
    fn pseudo_attribute(&mut self, name: &str) -> Result<Option<(&'a str, Position)>, XmlError> {
        if name.starts_with(self.rest()) {
            return self.ended();
        }
        if !self.rest().starts_with(name) {
            return Ok(None);
        }
        let position = self.position(self.at);
        self.at += name.len();
        self.equals()?;
        let token = if self.rest().starts_with('\'') {
            "'"
        } else {
            "\""
        };
        self.expect(token, "a quoted value")?;
        Ok(Some((self.until(token)?, position)))
    }

    /// `Eq` (§2.8).
    fn equals(&mut self) -> Result<(), XmlError> {
        self.spaces();
        self.expect("=", "= after an attribute's name")?;
        self.spaces();
        Ok(())
    }

    /// Before and after the root element: white space, comments and instructions.
    fn outside(&mut self) -> Result<Option<Event<'a>>, XmlError> {
        loop {
            self.spaces();
            if self.rest().is_empty() {
                if self.root_seen {
                    return Ok(None);
                }
                return self.refuse(self.at, Refusal::NoRoot);
            }
            if !self.rest().starts_with('<') {
                return self.refuse(self.at, Refusal::OutsideRoot);
            }
            match self.markup()? {
                Markup::Comment => self.comment()?,
                Markup::Instruction => return self.instruction().map(Some),
                Markup::Start if !self.root_seen => return self.start_tag().map(Some),
                _ => return self.refuse(self.at, Refusal::OutsideRoot),
            }
        }
    }

    /// `content` (§3.1), up to the next event.
    fn content(&mut self) -> Result<Event<'a>, XmlError> {
        let mut text = Cow::Borrowed("");
        // Where the text starts, once there is any.
        let mut from: Option<(usize, Position)> = None;
        loop {
            let rest = self.rest();
            let at = self.at;
            let Some(first) = rest.chars().next() else {
                return self.ended();
            };
            match first {
                '<' => match self.markup()? {
                    Markup::Comment => {
                        self.comment()?;
                        continue;
                    }
                    Markup::Section => {
                        self.at += "<![CDATA[".len();
                        let run = self.until("]]>")?;
                        append_lines(&mut text, run);
                    }
                    other => {
                        if let Some((offset, position)) = from {
                            self.count(offset)?;
                            return Ok(Event::Text(Text { text, position }));
                        }
                        return match other {
                            Markup::Instruction => self.instruction(),
                            Markup::End => self.end_tag(),
                            _ => self.start_tag(),
                        };
                    }
                },
                '&' => append_owned(&mut text, &self.reference()?),
                _ => {
                    let run = rest.split(['<', '&']).next().unwrap_or_default();
                    let end = run.find("]]>");
                    self.check(run.get(..end.unwrap_or(run.len())).unwrap_or_default())?;
                    if let Some(end) = end {
                        return self.refuse(at + end, Refusal::SectionEndInText);
                    }
                    append_lines(&mut text, run);
                    self.at += run.len();
                }
            }
            if from.is_none() && !text.is_empty() {
                from = Some((at, self.position(at)));
            }
        }
    }

    /// `Comment` (§2.5), left out of the events.
    fn comment(&mut self) -> Result<(), XmlError> {
        self.count(self.at)?;
        self.at += "<!--".len();
        self.until("--")?;
        if self.rest().is_empty() {
            return self.ended();
        }
        if !self.rest().starts_with('>') {
            return self.refuse(self.at - "--".len(), Refusal::HyphensInComment);
        }
        self.at += 1;
        Ok(())
    }

    /// `PI` (§2.6).
    fn instruction(&mut self) -> Result<Event<'a>, XmlError> {
        let position = self.position(self.at);
        self.count(self.at)?;
        self.at += "<?".len();
        let from = self.at;
        let target = self.name()?;
        if target.eq_ignore_ascii_case("xml") {
            return self.refuse(from, Refusal::ReservedTarget);
        }
        if target.contains(':') {
            return self.refuse(from, Refusal::InvalidName);
        }
        let mut data = Cow::Borrowed("");
        if self.spaces() {
            append_lines(&mut data, self.until("?>")?);
        } else {
            self.expect("?>", "?> or white space after an instruction's name")?;
        }
        Ok(Event::Instruction(Instruction {
            target,
            data,
            position,
        }))
    }

    /// `STag` or `EmptyElemTag` (§3.1).
    fn start_tag(&mut self) -> Result<Event<'a>, XmlError> {
        let from = self.at;
        let position = self.position(from);
        if self.open.len() >= self.limits.depth {
            return self.exhaust(from, Limit::Depth(self.limits.depth));
        }
        self.count(from)?;
        self.at += 1;
        let (raw, split) = self.qualified_name()?;
        self.scope.open();
        // The declarations of a tag hold for its own name and for attributes before them, so
        // the names wait for the end of the tag.
        let mut found: Vec<Found<'a>> = Vec::new();
        let mut given = 0;
        let empty = loop {
            let spaced = self.spaces();
            let rest = self.rest();
            if rest.starts_with('>') {
                self.at += 1;
                break false;
            }
            if rest.starts_with('/') {
                self.expect("/>", "/> to end the tag")?;
                break true;
            }
            if rest.is_empty() {
                return self.ended();
            }
            if !spaced {
                return self.refuse(self.at, Refusal::Expected("white space, > or />"));
            }
            if given >= self.limits.attributes {
                return self.exhaust(self.at, Limit::Attributes(self.limits.attributes));
            }
            given += 1;
            self.count(self.at)?;
            let position = self.position(self.at);
            let (raw, split) = self.qualified_name()?;
            self.equals()?;
            let value_at = self.at;
            let value = self.value()?;
            let prefix = match split {
                (None, "xmlns") => "",
                (Some("xmlns"), prefix) => prefix,
                _ => {
                    found.push(Found {
                        raw,
                        split,
                        value,
                        position,
                    });
                    continue;
                }
            };
            if value.len() > self.limits.name {
                return self.exhaust(value_at, Limit::NameLength(self.limits.name));
            }
            self.scope
                .declare(prefix.into(), value)
                .map_err(|fault| refused(position, fault, prefix, raw))?;
        };
        let name = self.resolved(split, true, position)?;
        let mut attributes = Vec::with_capacity(found.len());
        let mut raws = Vec::with_capacity(found.len());
        for f in found {
            attributes.push(Attribute {
                name: self.resolved(f.split, false, f.position)?,
                value: f.value,
                position: f.position,
            });
            raws.push(f.raw);
        }
        let names: Vec<&Name<'_>> = attributes.iter().map(|a| &a.name).collect();
        if let Some(i) = first_repeated(&names)
            && let (Some(a), Some(raw)) = (attributes.get(i), raws.get(i))
        {
            return Err(refused(a.position, Fault::Duplicate, "", raw));
        }
        self.open.push(Open {
            raw,
            name: name.clone(),
        });
        self.root_seen = true;
        self.empty = empty.then_some(position);
        Ok(Event::Start(Element {
            name,
            attributes,
            position,
        }))
    }

    /// The name `split` writes at `position`.
    fn resolved(
        &self,
        split: SplitName<'a>,
        default_applies: bool,
        position: Position,
    ) -> Result<Name<'a>, XmlError> {
        self.scope
            .name(split, default_applies)
            .map_err(|fault| refused(position, fault, split.0.unwrap_or_default(), split.1))
    }

    /// `ETag` (§3.1).
    fn end_tag(&mut self) -> Result<Event<'a>, XmlError> {
        let from = self.at;
        let position = self.position(from);
        self.at += "</".len();
        let found = self.name()?;
        self.spaces();
        self.expect(">", "> to end the tag")?;
        match self.open.last().map(|o| o.raw) {
            Some(open) if open != found => {
                let (open, found) = (open.to_string(), found.to_string());
                self.refuse(from, Refusal::MismatchedEnd { open, found })
            }
            _ => match self.close(position) {
                Some(event) => Ok(event),
                // Not met: content is read only inside an element.
                None => self.refuse(from, Refusal::OutsideRoot),
            },
        }
    }

    /// Ends the innermost open element.
    fn close(&mut self, position: Position) -> Option<Event<'a>> {
        self.scope.close();
        let name = self.open.pop()?.name;
        Some(Event::End(End { name, position }))
    }
}

/// A qualified name split at its colon.
type SplitName<'a> = (Option<&'a str>, &'a str);

/// An attribute whose name is not resolved yet.
struct Found<'a> {
    raw: &'a str,
    split: SplitName<'a>,
    value: Cow<'a, str>,
    position: Position,
}

/// The refusal of a name or declaration with `prefix`, written `raw`.
fn refused(at: Position, fault: Fault, prefix: &str, raw: &str) -> XmlError {
    let cause = match fault {
        Fault::Reserved => Refusal::ReservedNamespace,
        Fault::Empty => Refusal::EmptyNamespace(prefix.to_string()),
        Fault::Duplicate => Refusal::DuplicateAttribute(raw.to_string()),
        Fault::Undeclared => Refusal::UndeclaredPrefix(prefix.to_string()),
    };
    XmlError::Refused { at, cause }
}

/// The position of the character at offset `to` of `text`, counted on from `start` at `from`.
pub(crate) fn advance(text: &str, from: usize, to: usize, start: Position) -> Position {
    let Position {
        mut line,
        mut column,
    } = start;
    let mut chars = text.get(from..to).unwrap_or_default().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // A byte order mark is no character of the document (§4.3.3).
            '\u{FEFF}' if (line, column) == (1, 1) => {}
            // The first half of one line end.
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
    }
    Position { line, column }
}

/// Appends `run` to `out`, which stays borrowed while it is one piece of the document.
fn append<'a>(out: &mut Cow<'a, str>, run: &'a str) {
    if out.is_empty() {
        *out = Cow::Borrowed(run);
    } else if !run.is_empty() {
        out.to_mut().push_str(run);
    }
}

/// Appends the text of a reference.
fn append_owned(out: &mut Cow<'_, str>, text: &str) {
    out.to_mut().push_str(text);
}

/// Appends `run` with its line ends made line feeds (§2.11).
fn append_lines<'a>(out: &mut Cow<'a, str>, run: &'a str) {
    let mut rest = run;
    while let Some((line, after)) = rest.split_once('\r') {
        append(out, line);
        append(out, "\n");
        rest = after.strip_prefix('\n').unwrap_or(after);
    }
    append(out, rest);
}
