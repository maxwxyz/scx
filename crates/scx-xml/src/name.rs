// Written for solidcorex. Apache-2.0.
//! Names resolved to their namespaces, and the declarations in scope (NS §3 to §6).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::chars::split_qname;

/// The namespace the prefix `xml` is always bound to (NS §3).
pub const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// The namespace of the declarations themselves, which nothing may be bound to (NS §3).
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";

/// A namespace name, cheap to clone: every element and attribute in scope carries it.
#[derive(Clone, Debug)]
enum Uri<'a> {
    Borrowed(&'a str),
    Shared(Arc<str>),
}

impl Uri<'_> {
    fn as_str(&self) -> &str {
        match self {
            Self::Borrowed(s) => s,
            Self::Shared(s) => s,
        }
    }
}

impl<'a> From<Cow<'a, str>> for Uri<'a> {
    fn from(s: Cow<'a, str>) -> Self {
        match s {
            Cow::Borrowed(s) => Self::Borrowed(s),
            Cow::Owned(s) => Self::Shared(s.into()),
        }
    }
}

/// The name of an element or attribute.
///
/// Two names are equal when their namespaces and local names are: the prefix is only how the
/// document writes it.
#[derive(Clone, Debug)]
pub struct Name<'a> {
    namespace: Option<Uri<'a>>,
    prefix: Option<&'a str>,
    local: &'a str,
}

impl<'a> Name<'a> {
    /// The namespace name, or `None` for a name in no namespace.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_ref().map(Uri::as_str)
    }

    /// The prefix the document writes, if any.
    #[must_use]
    pub const fn prefix(&self) -> Option<&'a str> {
        self.prefix
    }

    /// The local name: the part after the colon.
    #[must_use]
    pub const fn local(&self) -> &'a str {
        self.local
    }

    /// Whether this is the name `local` in `namespace`.
    #[must_use]
    pub fn is(&self, namespace: Option<&str>, local: &str) -> bool {
        self.local == local && self.namespace() == namespace
    }

    /// What two equal names share, in an order.
    pub(crate) fn key(&self) -> (Option<&str>, &str) {
        (self.namespace(), self.local)
    }
}

impl PartialEq for Name<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Name<'_> {}

/// Why a declaration or a name is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    Reserved,
    Empty,
    Duplicate,
    Undeclared,
}

/// A binding and the depth of the element that declares it.
type Binding<'a> = (usize, Uri<'a>);

/// The namespace declarations in scope. A lookup costs the logarithm of their number, however
/// deep the document is.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope<'a> {
    /// Per prefix (empty: the default namespace) its bindings, the innermost last.
    bound: BTreeMap<Cow<'a, str>, Vec<Binding<'a>>>,
    /// Per open element, the prefixes it declares.
    elements: Vec<Vec<Cow<'a, str>>>,
}

impl<'a> Scope<'a> {
    /// Enters an element.
    pub(crate) fn open(&mut self) {
        self.elements.push(Vec::new());
    }

    /// Leaves the innermost element and drops what it declares.
    pub(crate) fn close(&mut self) {
        for prefix in self.elements.pop().unwrap_or_default() {
            if let Some(bindings) = self.bound.get_mut(&prefix) {
                bindings.pop();
                if bindings.is_empty() {
                    self.bound.remove(&prefix);
                }
            }
        }
    }

    /// Binds `prefix` (empty: the default namespace) on the innermost element.
    pub(crate) fn declare(&mut self, prefix: Cow<'a, str>, uri: Cow<'a, str>) -> Result<(), Fault> {
        if prefix == "xmlns"
            || uri == XMLNS_NAMESPACE
            || (prefix == "xml") != (uri == XML_NAMESPACE)
        {
            return Err(Fault::Reserved);
        }
        if uri.is_empty() && !prefix.is_empty() {
            return Err(Fault::Empty);
        }
        let depth = self.elements.len();
        let bindings = self.bound.entry(prefix.clone()).or_default();
        if bindings.last().is_some_and(|(d, _)| *d == depth) {
            return Err(Fault::Duplicate);
        }
        bindings.push((depth, uri.into()));
        if let Some(declared) = self.elements.last_mut() {
            declared.push(prefix);
        }
        Ok(())
    }

    /// The name `prefix:local`. The default namespace applies to an element's name and not to
    /// an attribute's (NS §6.2).
    pub(crate) fn name<'v>(
        &self,
        (prefix, local): (Option<&'v str>, &'v str),
        default_applies: bool,
    ) -> Result<Name<'v>, Fault>
    where
        'a: 'v,
    {
        let bound = |p: &str| {
            let (_, uri) = self.bound.get(p)?.last()?;
            Some(uri.clone())
        };
        let namespace = match prefix {
            Some("xml") => Some(Uri::Borrowed(XML_NAMESPACE)),
            Some(p) => Some(bound(p).ok_or(Fault::Undeclared)?),
            None if default_applies => bound("").filter(|uri| !uri.as_str().is_empty()),
            None => None,
        };
        Ok(Name {
            namespace,
            prefix,
            local,
        })
    }

    /// The name a value such as `xsi:type` writes, if it is a qualified name and its prefix is
    /// bound. The default namespace applies.
    pub(crate) fn value_name<'v>(&self, value: &'v str) -> Option<Name<'v>>
    where
        'a: 'v,
    {
        self.name(split_qname(value)?, true).ok()
    }
}

/// The first of `names` that an earlier one equals.
pub(crate) fn first_repeated(names: &[&Name<'_>]) -> Option<usize> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    let key = |i: &usize| names.get(*i).map(|n| n.key());
    order.sort_by(|a, b| key(a).cmp(&key(b)));
    order
        .windows(2)
        .filter_map(|w| match w {
            [a, b] if key(a) == key(b) => Some(*b),
            _ => None,
        })
        .min()
}
