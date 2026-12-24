// Written for solidcorex. Apache-2.0.
//! The writer.

use crate::chars::{forbidden, is_ncname, split_qname};
use crate::error::WriteError;
use crate::name::{Fault, Name, Scope, first_repeated};

/// Writes one document as UTF-8, element by element.
///
/// The output depends on the calls alone, so the same calls give the same bytes. What is
/// written is well-formed and reads back as the same names, values and text; an indented document
/// has white space besides, in elements given no text. A refused call adds nothing of its own to
/// the document.
///
/// ```
/// use scx_xml::Writer;
///
/// let mut w = Writer::new();
/// w.start("a")?;
/// w.namespace("", "urn:x")?;
/// w.attribute("b", "1 < 2")?;
/// w.leaf("c", "x⌀")?;
/// w.end()?;
/// assert_eq!(
///     w.finish()?,
///     "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
///      <a xmlns=\"urn:x\" b=\"1 &lt; 2\"><c>x⌀</c></a>\n"
/// );
/// # Ok::<(), scx_xml::WriteError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Writer {
    out: String,
    indented: bool,
    /// The elements whose start tags are written.
    open: Vec<Open>,
    /// The declarations of the elements in `open`.
    scope: Scope<'static>,
    /// The start tag still taking attributes.
    tag: Option<Tag>,
    root_seen: bool,
}

#[derive(Clone, Debug)]
struct Open {
    name: String,
    /// Holds text, so white space added to it would change it.
    text: bool,
    /// Where the lines added to it start in the output: they go again when it is given text.
    lines: Vec<usize>,
}

#[derive(Clone, Debug)]
struct Tag {
    name: String,
    /// Prefixes (empty: the default namespace) and what they are bound to.
    namespaces: Vec<(String, String)>,
    attributes: Vec<(String, String)>,
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Writer {
    /// A writer that adds no white space between tags.
    #[must_use]
    pub fn new() -> Self {
        Self {
            out: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n".to_string(),
            indented: false,
            open: Vec::new(),
            scope: Scope::default(),
            tag: None,
            root_seen: false,
        }
    }

    /// A writer that puts each element on its own line, two spaces deeper than its parent.
    /// An element given text, before or after its children, gets no white space of its own.
    #[must_use]
    pub fn indented() -> Self {
        Self {
            indented: true,
            ..Self::new()
        }
    }

    /// Opens an element. `name` is written as given; its prefix must be declared here or on an
    /// element around it, which is checked when the start tag is complete, at the next call that
    /// is not [`Writer::attribute`] or [`Writer::namespace`].
    pub fn start(&mut self, name: &str) -> Result<(), WriteError> {
        if split_qname(name).is_none() {
            return Err(WriteError::InvalidName(name.to_string()));
        }
        if self.root_seen && self.tag.is_none() && self.open.is_empty() {
            return Err(WriteError::OutsideRoot);
        }
        self.complete_tag(false)?;
        self.root_seen = true;
        self.tag = Some(Tag {
            name: name.to_string(),
            namespaces: Vec::new(),
            attributes: Vec::new(),
        });
        Ok(())
    }

    /// Declares a namespace on the element just opened: `prefix` bound to `uri`. An empty prefix
    /// is the default namespace, which an empty `uri` ends. A tag's declarations are written
    /// before its attributes.
    pub fn namespace(&mut self, prefix: &str, uri: &str) -> Result<(), WriteError> {
        let Some(tag) = &mut self.tag else {
            return Err(WriteError::NoStartTag);
        };
        if !prefix.is_empty() && !is_ncname(prefix) {
            return Err(WriteError::InvalidName(prefix.to_string()));
        }
        check(uri)?;
        // A scope of its own: the constraints on one declaration do not depend on the others.
        Scope::default()
            .declare(prefix.into(), uri.into())
            .map_err(|fault| refused(fault, prefix, prefix))?;
        if tag.namespaces.iter().any(|(p, _)| p == prefix) {
            return Err(refused(Fault::Duplicate, prefix, &declaration(prefix)));
        }
        tag.namespaces.push((prefix.to_string(), uri.to_string()));
        Ok(())
    }

    /// Gives the element just opened an attribute. `name` is written as given;
    /// [`Writer::namespace`] writes the declarations.
    pub fn attribute(&mut self, name: &str, value: &str) -> Result<(), WriteError> {
        let Some(tag) = &mut self.tag else {
            return Err(WriteError::NoStartTag);
        };
        match split_qname(name) {
            None | Some((None, "xmlns") | (Some("xmlns"), _)) => {
                return Err(WriteError::InvalidName(name.to_string()));
            }
            Some(_) => {}
        }
        check(value)?;
        if tag.attributes.iter().any(|(n, _)| n == name) {
            return Err(WriteError::DuplicateAttribute(name.to_string()));
        }
        tag.attributes.push((name.to_string(), value.to_string()));
        Ok(())
    }

    /// Writes text into the innermost open element.
    pub fn text(&mut self, text: &str) -> Result<(), WriteError> {
        check(text)?;
        if self.tag.is_none() && self.open.is_empty() {
            return Err(WriteError::OutsideRoot);
        }
        if text.is_empty() {
            return Ok(());
        }
        self.complete_tag(false)?;
        let line = self.line();
        if let Some(open) = self.open.last_mut() {
            open.text = true;
            remove(&mut self.out, &std::mem::take(&mut open.lines), line.len());
        }
        escape(&mut self.out, text, false);
        Ok(())
    }

    /// Closes the innermost open element. One with nothing in it is written `<a/>`.
    pub fn end(&mut self) -> Result<(), WriteError> {
        if self.tag.is_some() {
            return self.complete_tag(true);
        }
        let Some(open) = self.open.pop() else {
            return Err(WriteError::OutsideRoot);
        };
        self.scope.close();
        if !open.lines.is_empty() {
            self.out.push_str(&self.line());
        }
        self.out.push_str("</");
        self.out.push_str(&open.name);
        self.out.push('>');
        Ok(())
    }

    /// Writes an element that holds only `text`.
    pub fn leaf(&mut self, name: &str, text: &str) -> Result<(), WriteError> {
        check(text)?;
        let root_seen = self.root_seen;
        self.start(name)?;
        let written = self.text(text).and_then(|()| self.end());
        if written.is_err() {
            // Only the name can still be at fault, before anything of the element is written.
            self.tag = None;
            self.root_seen = root_seen;
        }
        written
    }

    /// The document, ended with a line feed.
    pub fn finish(mut self) -> Result<String, WriteError> {
        let unclosed = self.open.len() + usize::from(self.tag.is_some());
        if unclosed > 0 {
            return Err(WriteError::Unclosed(unclosed));
        }
        if !self.root_seen {
            return Err(WriteError::NoRoot);
        }
        self.out.push('\n');
        Ok(self.out)
    }

    /// Writes the start tag that was taking attributes, if there is one, as an `empty` element
    /// or an open one.
    fn complete_tag(&mut self, empty: bool) -> Result<(), WriteError> {
        let Some(tag) = &self.tag else {
            return Ok(());
        };
        self.scope.open();
        if let Err(e) = declare(&mut self.scope, tag) {
            self.scope.close();
            return Err(e);
        }
        let Some(tag) = self.tag.take() else {
            return Ok(());
        };
        let line = self.line();
        if self.indented
            && let Some(parent) = self.open.last_mut()
            && !parent.text
        {
            parent.lines.push(self.out.len());
            self.out.push_str(&line);
        }
        self.out.push('<');
        self.out.push_str(&tag.name);
        for (prefix, uri) in &tag.namespaces {
            self.pair(&declaration(prefix), uri);
        }
        for (name, value) in &tag.attributes {
            self.pair(name, value);
        }
        if empty {
            self.scope.close();
            self.out.push_str("/>");
        } else {
            self.out.push('>');
            self.open.push(Open {
                name: tag.name,
                text: false,
                lines: Vec::new(),
            });
        }
        Ok(())
    }

    fn pair(&mut self, name: &str, value: &str) {
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        escape(&mut self.out, value, true);
        self.out.push('"');
    }

    /// The line end and indentation before a tag inside the elements in `open`.
    fn line(&self) -> String {
        if self.indented {
            format!("\n{}", "  ".repeat(self.open.len()))
        } else {
            String::new()
        }
    }
}

/// Takes the `len` bytes at each of `starts`, which ascend, out of `out`.
fn remove(out: &mut String, starts: &[usize], len: usize) {
    let Some(&first) = starts.first() else {
        return;
    };
    let tail = out.split_off(first);
    let mut from = 0;
    for start in starts {
        let start = start - first;
        out.push_str(tail.get(from..start).unwrap_or_default());
        from = start + len;
    }
    out.push_str(tail.get(from..).unwrap_or_default());
}

/// Enters `tag`'s declarations in `scope` and checks its names against them.
fn declare(scope: &mut Scope<'static>, tag: &Tag) -> Result<(), WriteError> {
    for (prefix, uri) in &tag.namespaces {
        scope
            .declare(prefix.clone().into(), uri.clone().into())
            .map_err(|fault| refused(fault, prefix, prefix))?;
    }
    let resolved = |raw: &str, element: bool| -> Result<(), WriteError> {
        resolve(scope, raw, element).map(|_| ())
    };
    resolved(&tag.name, true)?;
    let mut names = Vec::with_capacity(tag.attributes.len());
    for (raw, _) in &tag.attributes {
        names.push(resolve(scope, raw, false)?);
    }
    let names: Vec<&Name<'_>> = names.iter().collect();
    match first_repeated(&names).and_then(|i| tag.attributes.get(i)) {
        Some((raw, _)) => Err(WriteError::DuplicateAttribute(raw.clone())),
        None => Ok(()),
    }
}

fn resolve<'v>(
    scope: &Scope<'static>,
    raw: &'v str,
    element: bool,
) -> Result<Name<'v>, WriteError> {
    let split = split_qname(raw).ok_or_else(|| WriteError::InvalidName(raw.to_string()))?;
    scope
        .name(split, element)
        .map_err(|fault| refused(fault, split.0.unwrap_or_default(), raw))
}

/// The attribute that declares `prefix`.
fn declaration(prefix: &str) -> String {
    if prefix.is_empty() {
        "xmlns".to_string()
    } else {
        format!("xmlns:{prefix}")
    }
}

fn refused(fault: Fault, prefix: &str, raw: &str) -> WriteError {
    match fault {
        Fault::Reserved => WriteError::ReservedNamespace,
        Fault::Empty => WriteError::EmptyNamespace(prefix.to_string()),
        Fault::Duplicate => WriteError::DuplicateAttribute(raw.to_string()),
        Fault::Undeclared => WriteError::UndeclaredPrefix(prefix.to_string()),
    }
}

fn check(s: &str) -> Result<(), WriteError> {
    forbidden(s).map_or(Ok(()), |(_, c)| Err(WriteError::InvalidCharacter(c)))
}

/// Writes `s` so that it reads back as it is: a carriage return would come back as a line feed
/// (§2.11), and in an attribute's value a tab or line feed as a space (§3.3.3).
fn escape(out: &mut String, s: &str, value: bool) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            // Always, so that no `]]>` comes about in text (§2.4).
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            '"' if value => out.push_str("&quot;"),
            '\t' if value => out.push_str("&#9;"),
            '\n' if value => out.push_str("&#10;"),
            c => out.push(c),
        }
    }
}
