// Written for solidcorex. Apache-2.0.
//! [`Nodes`]: the nodes of a neutral binary XT stream (§F.3.1, §F.3.2).
//!
//! The reference describes the nodes of one schema. A stream of a schema near it either has
//! the same nodes, or carries what differs from a base schema that the reference does not give:
//! then a field that is new is described in full, and one that stayed is only counted. The
//! fields that stayed are taken from the reference's layout, in its order, and a node kind for
//! which the two do not add up is refused.

use std::borrow::Cow;
use std::sync::Arc;

use crate::bytes::{ByteOrder, Bytes};
use crate::error::{JtError, Limit, Refusal, Unsupported};
use crate::exact::layout::{Count, Field, Layout, Type, kind, layout};
use crate::graph::Map;
use crate::limits::Limits;

/// The kind that ends the stream.
const END: u16 = 1;
/// The number that stands for no number.
const NULL: f64 = -3.14158e13;

/// A field's values.
#[derive(Clone, Debug, PartialEq)]
enum Values {
    Whole(i64),
    Wholes(Vec<i64>),
    Reals(Vec<f64>),
}

/// One node.
#[derive(Clone, Debug)]
pub(super) struct Node {
    /// Its number in the stream.
    pub(super) index: u32,
    /// Its kind.
    pub(super) kind: u16,
    layout: Arc<Layout>,
    values: Vec<Values>,
}

impl Node {
    /// The refusal of a stream for what is wrong with this node.
    pub(super) fn fault(&self) -> JtError {
        Refusal::Node(self.index).into()
    }

    fn get(&self, name: &str) -> Result<&Values, JtError> {
        let at = self.layout.iter().position(|f| f.name == name);
        at.and_then(|i| self.values.get(i))
            .ok_or_else(|| self.fault())
    }

    /// A whole number, a character or a logical.
    pub(super) fn whole(&self, name: &str) -> Result<i64, JtError> {
        match self.get(name)? {
            Values::Whole(x) => Ok(*x),
            _ => Err(self.fault()),
        }
    }

    /// The number of another node; `None` for none.
    pub(super) fn pointer(&self, name: &str) -> Result<Option<u32>, JtError> {
        Ok(to_pointer(self.whole(name)?))
    }

    /// An array of whole numbers.
    pub(super) fn wholes(&self, name: &str) -> Result<&[i64], JtError> {
        match self.get(name)? {
            Values::Wholes(x) => Ok(x),
            _ => Err(self.fault()),
        }
    }

    /// An array of numbers.
    pub(super) fn reals(&self, name: &str) -> Result<&[f64], JtError> {
        match self.get(name)? {
            Values::Reals(x) => Ok(x),
            _ => Err(self.fault()),
        }
    }

    /// A number, which has to be finite.
    pub(super) fn real(&self, name: &str) -> Result<f64, JtError> {
        match self.reals(name)? {
            [x] if x.is_finite() => Ok(*x),
            _ => Err(self.fault()),
        }
    }

    /// A number that may be left out.
    pub(super) fn real_or_none(&self, name: &str) -> Result<Option<f64>, JtError> {
        let x = self.real(name)?;
        Ok((x != NULL).then_some(x))
    }

    /// A position or a direction, which has to be finite.
    pub(super) fn vector(&self, name: &str) -> Result<[f64; 3], JtError> {
        match self.reals(name)? {
            &[x, y, z] if x.is_finite() && y.is_finite() && z.is_finite() => Ok([x, y, z]),
            _ => Err(self.fault()),
        }
    }

    /// Whether a sense is with (`+`) or against (`-`).
    pub(super) fn is_with(&self, name: &str) -> Result<bool, JtError> {
        match u8::try_from(self.whole(name)?) {
            Ok(b'+') => Ok(true),
            Ok(b'-') => Ok(false),
            _ => Err(self.fault()),
        }
    }
}

/// A pointer read as a whole number.
pub(super) fn to_pointer(x: i64) -> Option<u32> {
    u32::try_from(x).ok().filter(|&x| x != 0)
}

/// The nodes of a stream by their numbers, those the reader looks into.
#[derive(Clone, Debug)]
pub(super) struct Nodes {
    by_index: Map<u32, Node>,
}

impl Nodes {
    /// Read a stream.
    pub(super) fn read(data: &[u8], limits: &Limits) -> Result<Self, JtError> {
        let mut at = Bytes::new(data, ByteOrder::Big);
        if at.array()? != *b"PS\0\0" {
            return Err(Unsupported::Encoding.into());
        }
        let length = at.u16()?;
        at.take(length.into())?;
        let start = at.at();
        let length = usize::try_from(at.u32()?).map_err(|_| Refusal::Count {
            at: start,
            count: i64::MAX,
        })?;
        let schema = String::from_utf8_lossy(at.take(length)?).into_owned();
        // `SCH_`, the version and the schema's number; then a base schema's, where the stream
        // carries what differs from it.
        let own = schema.split('_').count() > 3;
        // Then the number of integers each node has for its application, and with a base schema
        // the count of node kinds. The reference does not say which stands first: with none of
        // the integers, which is all that is read, a zero says so.
        let mut ahead = at;
        if ahead.u32()? == 0 {
            at = ahead;
            if own {
                at.u16()?;
            }
        } else if own && at.u16()? != 0 && at.u32()? == 0 {
            // Read.
        } else {
            return Err(Unsupported::UserFields.into());
        }
        Self::all_of(at, own, limits).map_err(|e| match e {
            // A stream of another schema runs out of step with the layouts.
            JtError::Refused(_) if !own && !schema.ends_with("_32101") => {
                Unsupported::Schema.into()
            }
            e => e,
        })
    }

    /// The nodes from the first to the end's mark.
    fn all_of(mut at: Bytes<'_>, own: bool, limits: &Limits) -> Result<Self, JtError> {
        let mut layouts: Map<u16, Arc<Layout>> = Map::default();
        let mut by_index: Map<u32, Node> = Map::default();
        let mut count = 0_usize;
        loop {
            let start = at.at();
            let kind = at.u16()?;
            if kind == END {
                // An index of zero, as a pointer has it.
                return if at.u16()? == 1 {
                    Ok(Self { by_index })
                } else {
                    Err(Refusal::NodeKind { at: start, kind }.into())
                };
            }
            count += 1;
            if count > limits.elements {
                return Err(Limit::Elements.into());
            }
            let layout = if let Some(known) = layouts.get(&kind) {
                Arc::clone(known)
            } else {
                let read = if own {
                    own_layout(&mut at, kind)?
                } else {
                    layout(kind).ok_or(Refusal::NodeKind { at: start, kind })?
                };
                let read = Arc::new(read);
                layouts.insert(kind, Arc::clone(&read));
                read
            };
            let stated = if layout.iter().any(|f| f.count == Count::Stated) {
                at.count(1)?
            } else {
                0
            };
            let index = pointer(&mut at)?;
            let kept = kind::is_kept(kind);
            let mut values = Vec::new();
            for field in layout.iter() {
                let read = value(&mut at, field, stated, kept)?;
                values.extend(read);
            }
            if kept {
                let index = u32::try_from(index)
                    .ok()
                    .filter(|&i| i != 0)
                    .ok_or(Refusal::NodeKind { at: start, kind })?;
                let node = Node {
                    index,
                    kind,
                    layout,
                    values,
                };
                if by_index.insert(index, node).is_some() {
                    return Err(Refusal::Node(index).into());
                }
            }
        }
    }

    /// A node of one of some kinds.
    pub(super) fn node(&self, index: u32, kinds: &[u16]) -> Result<&Node, JtError> {
        self.by_index
            .get(&index)
            .filter(|n| kinds.contains(&n.kind))
            .ok_or_else(|| Refusal::Node(index).into())
    }

    /// The node a field names, of one of some kinds; `None` where the field names none.
    pub(super) fn follow(
        &self,
        from: &Node,
        name: &str,
        kinds: &[u16],
    ) -> Result<Option<&Node>, JtError> {
        from.pointer(name)?.map(|i| self.node(i, kinds)).transpose()
    }

    /// As [`Nodes::follow`], for a field that has to name a node.
    pub(super) fn need(&self, from: &Node, name: &str, kinds: &[u16]) -> Result<&Node, JtError> {
        self.follow(from, name, kinds)?.ok_or_else(|| from.fault())
    }

    /// The nodes of one kind, in no order.
    pub(super) fn all(&self, kind: u16) -> impl Iterator<Item = &Node> {
        self.by_index.values().filter(move |n| n.kind == kind)
    }

    /// How many nodes there are.
    pub(super) fn len(&self) -> usize {
        self.by_index.len()
    }
}

/// A node's number: small ones as one short, one more than the number; larger ones as the
/// remainder and the quotient by 32767, the first negated.
fn pointer(at: &mut Bytes<'_>) -> Result<i64, JtError> {
    let first = i64::from(at.i16()?);
    Ok(if first < 0 {
        i64::from(at.i16()?) * 32767 - first - 1
    } else {
        first - 1
    })
}

/// A field's values; `None` where they are not kept.
fn value(
    at: &mut Bytes<'_>,
    field: &Field,
    stated: usize,
    kept: bool,
) -> Result<Option<Values>, JtError> {
    let n = match field.count {
        Count::Fixed(n) => n,
        Count::Stated => stated,
    };
    if !kept && field.of != Type::Pointer {
        at.take(n.saturating_mul(field.of.size()))?;
        return Ok(None);
    }
    let single = field.count == Count::Fixed(1);
    let wholes = |at: &mut Bytes<'_>, read: fn(&mut Bytes<'_>) -> Result<i64, JtError>| {
        if single {
            Ok(Values::Whole(read(at)?))
        } else {
            at.many(n, field.of.size(), read).map(Values::Wholes)
        }
    };
    let read = match field.of {
        Type::Byte => wholes(at, |at| at.u8().map(i64::from)),
        Type::Short => wholes(at, |at| at.i16().map(i64::from)),
        Type::Int => wholes(at, |at| at.i32().map(i64::from)),
        Type::Pointer => wholes(at, pointer),
        Type::Reals(m) => at
            .many(n.saturating_mul(m), 8, Bytes::f64)
            .map(Values::Reals),
    }?;
    Ok(kept.then_some(read))
}

/// The layout of a node kind as the stream describes it at its first node.
fn own_layout(at: &mut Bytes<'_>, kind: u16) -> Result<Layout, JtError> {
    let unsupported = || JtError::from(Unsupported::Schema);
    let count = at.u8()?;
    if count == 0xff {
        // As in the base schema, and so in the reference's where that has the kind.
        return layout(kind).ok_or_else(unsupported);
    }
    let count = usize::from(count);
    let mut ahead = *at;
    let next = ahead.u8()?;
    if !matches!(next, b'C' | b'D' | b'I' | b'A' | b'Z') {
        // A kind the base schema does not have: a name and a description, then every field.
        short_text(at)?;
        short_text(at)?;
        return (0..count)
            .filter_map(|_| described(at).transpose())
            .collect();
    }
    // What becomes of the base schema's fields. `None` is one that stays.
    let mut script: Vec<Option<Option<Field>>> = Vec::new();
    loop {
        match at.u8()? {
            b'C' => script.push(None),
            b'D' => {}
            b'I' | b'A' => script.push(Some(described(at)?)),
            b'Z' => break,
            _ => return Err(unsupported()),
        }
        if script.len() > count {
            return Err(unsupported());
        }
    }
    if script.len() != count {
        return Err(unsupported());
    }
    let named: Vec<Cow<'static, str>> = script
        .iter()
        .flatten()
        .flatten()
        .map(|f| f.name.clone())
        .collect();
    let mut stays = layout(kind)
        .ok_or_else(unsupported)?
        .into_iter()
        .filter(|f| !named.contains(&f.name));
    let mut out = Vec::new();
    for step in script {
        match step {
            None => out.push(stays.next().ok_or_else(unsupported)?),
            Some(new) => out.extend(new),
        }
    }
    if stays.next().is_some() {
        return Err(unsupported());
    }
    Ok(out)
}

/// A field the stream describes; `None` for one it says is not in the nodes.
fn described(at: &mut Bytes<'_>) -> Result<Option<Field>, JtError> {
    let name = short_text(at)?;
    let points = at.i16()? != 0;
    let count = pointer(at)?;
    let of = if points {
        Type::Pointer
    } else {
        Type::of(&short_text(at)?).ok_or(Unsupported::Schema)?
    };
    let count = match count {
        0 => Count::Fixed(1),
        1 => Count::Stated,
        n => Count::Fixed(usize::try_from(n).map_err(|_| Unsupported::Schema)?),
    };
    let there = count != Count::Stated || at.u8()? != 0;
    Ok(there.then_some(Field {
        name: Cow::Owned(name),
        of,
        count,
    }))
}

/// A text after its length in one byte.
fn short_text(at: &mut Bytes<'_>) -> Result<String, JtError> {
    let length = at.u8()?;
    Ok(String::from_utf8_lossy(at.take(length.into())?).into_owned())
}
