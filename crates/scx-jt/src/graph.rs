// Written for solidcorex. Apache-2.0.
//! [`Graph`]: the scene graph's objects as the file gives them, before anything is
//! accumulated down it (§5).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use scx_num::hash::FixedState;
use scx_num::math::{Affine, det3};

use crate::bytes::Bytes;
use crate::element::Element;
use crate::error::{Finding, JtError, Refusal};
use crate::file::{Segment, SegmentKind};
use crate::guid::Guid;
use crate::kinds;
use crate::limits::Limits;

pub(crate) type Map<K, V> = HashMap<K, V, FixedState>;

/// The node flag that has a reader pass over the node and all below it.
const IGNORED_NODE: u32 = 1;
/// The attribute flag that has it take effect below a final one.
const FORCED: u8 = 0x02;
/// The attribute flag that has it take no effect.
const IGNORED_ATTRIBUTE: u8 = 0x04;
/// The bit of a material's diffuse colour among its inhibit and final flags.
pub(crate) const DIFFUSE: u32 = 1 << 6;
/// The bit of a material's diffuse alpha.
pub(crate) const ALPHA: u32 = 1 << 7;

/// What a shape node draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ShapeKind {
    /// Triangles.
    Triangles,
    /// Polygons.
    Polygons,
    /// Polylines.
    Polylines,
    /// Points.
    Points,
    /// Boxes, cylinders, balls and the like, by their sizes.
    Primitives,
    /// Nothing.
    Empty,
    /// Not said.
    Other,
}

/// A node's own kind.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum NodeKind {
    /// The root, or another file by its relative path.
    Partition(String),
    Group,
    Instance,
    Part,
    Assembly,
    /// The children are levels of detail.
    Levels,
    /// At most one child counts.
    Switch(u32),
    /// A shape and the box around it, in the part's unit.
    Shape(ShapeKind, [[f32; 3]; 2]),
    Base,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    pub(crate) ignored: bool,
    pub(crate) attributes: Vec<i32>,
    pub(crate) children: Vec<i32>,
}

/// A material's colour and how it accumulates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Material {
    pub(crate) rgb: Option<[f32; 3]>,
    pub(crate) alpha: Option<f32>,
    pub(crate) rgb_final: bool,
    pub(crate) alpha_final: bool,
    pub(crate) forced: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Attribute {
    /// The placement below its parent, lengths in the file's unit.
    Transform(Affine),
    Material(Material),
    /// Marked to take no effect.
    Ignored,
}

/// A date and time as a property gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    /// The year.
    pub year: i16,
    /// The month as the file numbers it: 0 is January.
    pub month: i16,
    /// The day of the month, from 1.
    pub day: i16,
    /// The hour.
    pub hour: i16,
    /// The minute.
    pub minute: i16,
    /// The second.
    pub second: i16,
}

impl Date {
    fn read(at: &mut Bytes<'_>) -> Result<Self, JtError> {
        Ok(Self {
            year: at.i16()?,
            month: at.i16()?,
            day: at.i16()?,
            hour: at.i16()?,
            minute: at.i16()?,
            second: at.i16()?,
        })
    }
}

/// A property's value.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// No value.
    Empty,
    /// A text, shared where the file shares it.
    Text(Arc<str>),
    /// A whole number.
    Integer(i32),
    /// A number.
    Float(f32),
    /// Four numbers.
    Vector([f32; 4]),
    /// A date and time.
    Date(Date),
    /// The number of another object.
    Reference(i32),
    /// Data in a segment of its own.
    Segment {
        /// The segment.
        id: Guid,
        /// What it holds.
        kind: SegmentKind,
    },
}

/// Keys and values.
pub(crate) type Pairs = Vec<(Arc<str>, Value)>;

/// The scene graph's objects by their numbers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Graph {
    pub(crate) root: i32,
    pub(crate) nodes: Map<i32, Node>,
    pub(crate) attributes: Map<i32, Attribute>,
    atoms: Map<i32, Value>,
    /// Each object's properties: pairs of a key's and a value's atom.
    table: Map<i32, Vec<(i32, i32)>>,
    /// Objects of a type this crate does not read.
    skipped: Map<i32, Guid>,
}

impl Graph {
    /// The objects of a scene graph segment. Types not read are reported once each.
    pub(crate) fn read(
        segment: &Segment<'_>,
        limits: &Limits,
        findings: &mut Vec<Finding>,
    ) -> Result<Self, JtError> {
        let (elements, table) = Element::lists(segment.bytes(), limits, table)?;
        let mut graph = Self {
            table,
            ..Self::default()
        };
        let mut skipped: BTreeMap<Guid, usize> = BTreeMap::new();
        for (i, e) in elements.iter().enumerate() {
            let read = graph.object(e).map_err(|source| {
                JtError::from(Refusal::Object {
                    id: e.id,
                    source: Box::new(source),
                })
            })?;
            if !read {
                *skipped.entry(e.type_id).or_default() += 1;
                graph.skipped.insert(e.id, e.type_id);
            }
            if i == 0 {
                graph.root = e.id;
            }
        }
        if !graph.nodes.contains_key(&graph.root) {
            return Err(Refusal::NoRoot.into());
        }
        findings.extend(
            skipped
                .into_iter()
                .map(|(type_id, count)| Finding::ObjectsNotRead { type_id, count }),
        );
        Ok(graph)
    }

    /// Whether the file has an object of this number that this crate does not read.
    pub(crate) fn is_skipped(&self, id: i32) -> bool {
        self.skipped.contains_key(&id)
    }

    /// Read one object; `false` for a type not read.
    fn object(&mut self, e: &Element<'_>) -> Result<bool, JtError> {
        let mut at = e.data;
        let known = self.nodes.contains_key(&e.id)
            || self.attributes.contains_key(&e.id)
            || self.atoms.contains_key(&e.id)
            || self.skipped.contains_key(&e.id);
        if known {
            return Err(Refusal::ObjectTwice.into());
        }
        if let Some(node) = node(e.type_id, &mut at)? {
            self.nodes.insert(e.id, node);
        } else if let Some(attribute) = attribute(e.type_id, &mut at)? {
            self.attributes.insert(e.id, attribute);
        } else if let Some(value) = atom(e.type_id, &mut at)? {
            self.atoms.insert(e.id, value);
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// An object's properties whose key is a text and whose value was read, in the table's
    /// order.
    pub(crate) fn properties(&self, id: i32) -> impl Iterator<Item = (&Arc<str>, &Value)> {
        self.table
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| match self.atoms.get(key)? {
                Value::Text(key) => Some((key, self.atoms.get(value)?)),
                _ => None,
            })
    }
}

/// The property table, when it takes the bytes whole (§5.6).
fn table(mut at: Bytes<'_>) -> Option<Map<i32, Vec<(i32, i32)>>> {
    at.i16().ok()?;
    let count = at.count(8).ok()?;
    let mut out: Map<i32, Vec<(i32, i32)>> = Map::default();
    for _ in 0..count {
        let pairs = out.entry(at.i32().ok()?).or_default();
        loop {
            let key = at.i32().ok()?;
            if key == 0 {
                break;
            }
            pairs.push((key, at.i32().ok()?));
        }
    }
    (at.left() == 0).then_some(out)
}

/// The node an element holds; `None` for another type (§5.3).
fn node(type_id: Guid, at: &mut Bytes<'_>) -> Result<Option<Node>, JtError> {
    let shape = match type_id {
        kinds::TRIANGLES => Some(ShapeKind::Triangles),
        kinds::POLYGONS => Some(ShapeKind::Polygons),
        kinds::POLYLINES => Some(ShapeKind::Polylines),
        kinds::POINTS => Some(ShapeKind::Points),
        kinds::PRIMITIVES => Some(ShapeKind::Primitives),
        kinds::NULL_SHAPE => Some(ShapeKind::Empty),
        kinds::BASE_SHAPE | kinds::VERTEX_SHAPE => Some(ShapeKind::Other),
        _ => None,
    };
    let other = matches!(
        type_id,
        kinds::BASE_NODE
            | kinds::PARTITION
            | kinds::GROUP
            | kinds::INSTANCE
            | kinds::LEVELS
            | kinds::RANGE_LEVELS
            | kinds::SWITCH
            | kinds::PART
            | kinds::ASSEMBLY
    );
    if shape.is_none() && !other {
        return Ok(None);
    }
    at.u8()?;
    let ignored = at.u32()? & IGNORED_NODE != 0;
    let count = at.count(4)?;
    let attributes = at.many(count, 4, Bytes::i32)?;
    let mut children = Vec::new();
    let kind = if let Some(shape) = shape {
        at.u8()?;
        NodeKind::Shape(shape, [at.f32s()?, at.f32s()?])
    } else if type_id == kinds::BASE_NODE {
        NodeKind::Base
    } else {
        at.u8()?;
        if type_id == kinds::INSTANCE {
            children.push(at.i32()?);
            NodeKind::Instance
        } else {
            let count = at.count(4)?;
            children = at.many(count, 4, Bytes::i32)?;
            match type_id {
                kinds::PARTITION => {
                    at.i32()?;
                    NodeKind::Partition(at.text()?)
                }
                kinds::LEVELS | kinds::RANGE_LEVELS => NodeKind::Levels,
                kinds::SWITCH => {
                    at.u8()?;
                    NodeKind::Switch(at.u32()?)
                }
                kinds::PART => NodeKind::Part,
                kinds::ASSEMBLY => NodeKind::Assembly,
                _ => NodeKind::Group,
            }
        }
    };
    Ok(Some(Node {
        kind,
        ignored,
        attributes,
        children,
    }))
}

/// The attribute an element holds; `None` for a type not read (§5.4).
fn attribute(type_id: Guid, at: &mut Bytes<'_>) -> Result<Option<Attribute>, JtError> {
    if !matches!(type_id, kinds::MATERIAL | kinds::TRANSFORM) {
        return Ok(None);
    }
    at.u8()?;
    let state = at.u8()?;
    let (inhibited, finals) = (at.u32()?, at.u32()?);
    at.u8()?;
    let read = if type_id == kinds::TRANSFORM {
        Attribute::Transform(transform(at)?)
    } else {
        at.u16()?;
        // The ambient colour stands before the diffuse one.
        at.f32s::<4>()?;
        let [r, g, b, a] = at.f32s()?;
        Attribute::Material(Material {
            rgb: (inhibited & DIFFUSE == 0).then_some([r, g, b]),
            alpha: (inhibited & ALPHA == 0).then_some(a),
            rgb_final: finals & DIFFUSE != 0,
            alpha_final: finals & ALPHA != 0,
            forced: state & FORCED != 0,
        })
    };
    Ok(Some(if state & IGNORED_ATTRIBUTE == 0 {
        read
    } else {
        Attribute::Ignored
    }))
}

/// A placement: the entries that differ from the identity's, row by row, for a point written
/// as a row before the matrix (§5.4.7).
fn transform(at: &mut Bytes<'_>) -> Result<Affine, JtError> {
    let mask = at.u16()?;
    let mut rows = [[0.0; 4]; 4];
    let mut bit = 1_u16 << 15;
    for (i, row) in rows.iter_mut().enumerate() {
        for (j, x) in row.iter_mut().enumerate() {
            *x = if mask & bit != 0 {
                at.f64()?
            } else if i == j {
                1.0
            } else {
                0.0
            };
            bit >>= 1;
        }
    }
    let map = Affine::try_from(rows).map_err(|_| Refusal::Transform)?;
    let [x, y, z, _] = rows;
    let volume = det3(&[x, y, z]);
    if !map.is_finite() || !volume.is_finite() || volume == 0.0 {
        return Err(Refusal::Transform.into());
    }
    Ok(map)
}

/// The value a property atom holds; `None` for another type (§5.5).
fn atom(type_id: Guid, at: &mut Bytes<'_>) -> Result<Option<Value>, JtError> {
    let known = matches!(
        type_id,
        kinds::BASE_ATOM
            | kinds::TEXT_ATOM
            | kinds::INTEGER_ATOM
            | kinds::FLOAT_ATOM
            | kinds::REFERENCE_ATOM
            | kinds::DATE_ATOM
            | kinds::LATE_ATOM
            | kinds::VECTOR_ATOM
    );
    if !known {
        return Ok(None);
    }
    at.u8()?;
    at.u32()?;
    if type_id == kinds::BASE_ATOM {
        return Ok(Some(Value::Empty));
    }
    at.u8()?;
    Ok(Some(match type_id {
        kinds::TEXT_ATOM => Value::Text(at.text()?.into()),
        kinds::INTEGER_ATOM => Value::Integer(at.i32()?),
        kinds::FLOAT_ATOM => Value::Float(at.f32()?),
        kinds::REFERENCE_ATOM => Value::Reference(at.i32()?),
        kinds::DATE_ATOM => Value::Date(Date::read(at)?),
        kinds::VECTOR_ATOM => Value::Vector(at.f32s()?),
        _ => Value::Segment {
            id: at.guid()?,
            kind: SegmentKind::from_code(at.u32()?),
        },
    }))
}

/// The properties a segment of properties holds; `None` for one that holds something else
/// (§8.2).
pub(crate) fn late_properties(segment: &Segment<'_>) -> Result<Option<Pairs>, JtError> {
    let element = Element::only(segment.bytes())?;
    if element.type_id != kinds::PROPERTIES {
        return Ok(None);
    }
    let mut at = element.data;
    at.u8()?;
    let mut out = Vec::new();
    loop {
        let key = at.text()?;
        if key.is_empty() {
            return Ok(Some(out));
        }
        let value = match at.u8()? {
            1 => Value::Text(at.text()?.into()),
            2 => Value::Integer(at.i32()?),
            3 => Value::Float(at.f32()?),
            4 => Value::Date(Date::read(&mut at)?),
            0 => Value::Empty,
            _ => return Err(Refusal::PropertyType.into()),
        };
        out.push((key.into(), value));
    }
}
