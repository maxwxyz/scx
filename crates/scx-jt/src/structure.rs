// Written for solidcorex. Apache-2.0.
//! [`Structure`]: a file's parts and assemblies and where each is placed, with names, colours,
//! units and properties accumulated down the scene graph.
//!
//! A part drawn many times is one [`Component`] and many [`Occurrence`]s. Placements and boxes
//! are in millimetres. A placement's lengths are in the unit in effect at the node that holds
//! it; where no node at or above it names one, in the unit named first below it, since the
//! reference has the unit stand once on each part. A length with no unit at all is kept as the
//! file gives it, and [`Finding::NoUnit`] says so.

use std::collections::BTreeSet;
use std::sync::Arc;

use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};

use crate::error::{Finding, JtError, Limit, Refusal};
use crate::file::{Entry, File, SegmentKind};
use crate::graph::{Attribute, Graph, Map, Material, NodeKind, Pairs, late_properties};
pub use crate::graph::{Date, ShapeKind, Value};
use crate::guid::Guid;
use crate::limits::Limits;
use crate::unit::{self, Unit};

/// The property that names a node.
pub(crate) const NAME_KEY: &str = "JT_PROP_NAME";
/// The property that states the chord tolerance of each level of detail.
pub(crate) const CHORD_KEY: &str = "Chordal";
/// What a key ends in when a viewer should show the property.
pub(crate) const SHOWN: &str = "::";

/// A colour as the file gives it, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour {
    /// Red, green and blue.
    pub rgb: [f32; 3],
    /// The opacity: 1 is opaque.
    pub alpha: f32,
}

/// A property of a part, an assembly or an instance.
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// The key as the file gives it: one that ends in `::` is for a viewer to show.
    pub key: Arc<str>,
    /// The value.
    pub value: Value,
}

impl Property {
    /// The key without the mark that has a viewer show the property.
    #[must_use]
    pub fn plain_key(&self) -> &str {
        self.key.strip_suffix(SHOWN).unwrap_or(&self.key)
    }

    /// Whether a viewer should show the property.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.key.ends_with(SHOWN)
    }
}

/// What a component is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComponentKind {
    /// A part.
    Part,
    /// An assembly.
    Assembly,
    /// Another file, by its path from this one.
    External(String),
}

/// A shape of a component at one level of detail.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// What it draws.
    pub kind: ShapeKind,
    /// Its level of detail: 0 is the finest.
    pub level: u32,
    /// The segment its points are in.
    pub segment: Option<Guid>,
    /// Its placement in the component, in millimetres.
    pub placement: Affine,
    /// The corners of the box around it as the file gives them, in the component's unit and
    /// before its placement.
    pub bounds: [[f32; 3]; 2],
    /// The materials between the component's node and the shape.
    materials: Vec<Material>,
}

/// A part, an assembly or a reference to another file, once however often it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    /// What it is.
    pub kind: ComponentKind,
    /// Its name.
    pub name: Option<Arc<str>>,
    /// The unit its shapes' coordinates are in; `None` where the file names none.
    pub unit: Option<Unit>,
    /// Its shapes at every level of detail.
    pub shapes: Vec<Shape>,
    /// The other segments its node names: exact shapes, PMI and the like.
    pub segments: Vec<(Guid, SegmentKind)>,
    /// The chord tolerance each level of detail states, in millimetres, the finest first.
    pub chord: Vec<f64>,
    /// Its properties, those in a segment of their own included.
    pub properties: Vec<Property>,
}

/// One placing of a component.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    /// The occurrence it is in: an earlier one.
    pub parent: Option<usize>,
    /// The component, among [`Structure::components`].
    pub component: usize,
    /// The instance's own name.
    pub name: Option<Arc<str>>,
    /// Where it is in the whole, in millimetres.
    pub placement: Affine,
    /// The colour in effect on it.
    pub colour: Option<Colour>,
    paint: Paint,
}

/// What a file holds, as parts and assemblies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    /// The parts, assemblies and references to other files, in the order they are met.
    pub components: Vec<Component>,
    /// Their placings, each after the one it is in.
    pub occurrences: Vec<Occurrence>,
    /// The segments that were not read, in the contents' order.
    pub not_read: Vec<Entry>,
    /// What the read noticed.
    pub findings: Vec<Finding>,
}

/// The colour in effect on the way down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Paint {
    rgb: Option<[f32; 3]>,
    alpha: Option<f32>,
    rgb_final: bool,
    alpha_final: bool,
}

impl Paint {
    /// With one more material: it replaces what is there, unless that is final and the material
    /// is not forced (§11.10).
    fn with(mut self, m: &Material) -> Self {
        if !self.rgb_final || m.forced {
            self.rgb = m.rgb.or(self.rgb);
        }
        if !self.alpha_final || m.forced {
            self.alpha = m.alpha.or(self.alpha);
        }
        self.rgb_final |= m.rgb_final;
        self.alpha_final |= m.alpha_final;
        self
    }

    fn colour(self) -> Option<Colour> {
        Some(Colour {
            rgb: self.rgb?,
            alpha: self.alpha.unwrap_or(1.0),
        })
    }
}

impl Structure {
    /// Read a file's structure.
    ///
    /// # Errors
    ///
    /// What [`File::segment`] refuses for the scene graph, and a [`Refusal`] for a scene graph
    /// with an object that is cut off, stands twice or places a node by a map that is not
    /// regular. A part of the graph that names a missing object, holds itself, or lies past the
    /// limits on depth and visits is left out and named in [`Structure::findings`].
    pub fn read(file: &File<'_>, limits: &Limits) -> Result<Self, JtError> {
        let entry = *file.scene_graph_entry()?;
        let mut findings = file.findings.clone();
        let segment = file.segment(entry.id, limits)?;
        let graph = Graph::read(&segment, limits, &mut findings)?;
        let mut reading = Reading {
            file,
            limits,
            graph: &graph,
            out: Self {
                findings,
                ..Self::default()
            },
            described: Map::default(),
            below: Map::default(),
            components: Map::default(),
            read: BTreeSet::from([entry.id]),
            left: limits.visits,
            stopped: false,
            late: limits.unpacked,
            on_path: BTreeSet::new(),
            told: BTreeSet::new(),
        };
        reading.visit(graph.root, &Way::default(), 0);
        let Reading { mut out, read, .. } = reading;
        out.not_read = file
            .contents
            .iter()
            .filter(|e| !read.contains(&e.id))
            .copied()
            .collect();
        Ok(out)
    }

    /// The colour of a shape in one of its component's occurrences.
    #[must_use]
    pub fn colour(&self, occurrence: &Occurrence, shape: &Shape) -> Option<Colour> {
        shape
            .materials
            .iter()
            .fold(occurrence.paint, Paint::with)
            .colour()
    }
}

/// What a node's properties say, read once.
#[derive(Clone, Debug, Default)]
struct Described {
    name: Option<Arc<str>>,
    unit: Option<Unit>,
    properties: Vec<Property>,
    segments: Vec<(Guid, SegmentKind)>,
}

/// What is in effect at a node.
#[derive(Clone, Debug, Default)]
struct Way {
    /// The placement: in the component inside one, in the whole outside.
    placement: Affine,
    paint: Paint,
    unit: Option<Unit>,
    /// The nearest instance's name.
    name: Option<Arc<str>>,
    /// The occurrence the node is in, and whether its component takes shapes from this pass.
    inside: Option<Inside>,
    level: u32,
    levelled: bool,
}

#[derive(Clone, Debug)]
struct Inside {
    occurrence: usize,
    component: usize,
    /// The component is met for the first time.
    first: bool,
    /// The occurrence's own placement: `Way::placement` starts again below it.
    placement: Affine,
    materials: Vec<Material>,
}

struct Reading<'f, 'a> {
    file: &'f File<'a>,
    limits: &'f Limits,
    graph: &'f Graph,
    out: Structure,
    described: Map<i32, Arc<Described>>,
    /// The first unit named at or below a node.
    below: Map<i32, Option<Unit>>,
    /// The component of a node in a unit.
    components: Map<(i32, Option<Unit>), usize>,
    /// The segments read.
    read: BTreeSet<Guid>,
    /// The visits left.
    left: usize,
    /// The visits ran out.
    stopped: bool,
    /// The bytes that may still be read from segments of properties: nodes may share one, and
    /// each reads it again.
    late: usize,
    on_path: BTreeSet<i32>,
    /// The objects a finding already names.
    told: BTreeSet<i32>,
}

impl Reading<'_, '_> {
    /// Note once that an object could not be used.
    fn tell(&mut self, id: i32, cause: impl Into<JtError>) {
        if self.told.insert(id) {
            self.out.findings.push(Finding::LeftOut {
                id,
                cause: cause.into(),
            });
        }
    }

    /// Read what stands at and below a node.
    fn visit(&mut self, id: i32, way: &Way, depth: usize) {
        let graph = self.graph;
        let Some(node) = graph.nodes.get(&id) else {
            if !graph.is_skipped(id) {
                self.tell(id, Refusal::NoObject);
            }
            return;
        };
        if node.ignored {
            return;
        }
        if self.on_path.contains(&id) {
            return self.tell(id, Refusal::Cycle);
        }
        if depth >= self.limits.depth {
            return self.tell(id, Limit::Depth);
        }
        let cost = 1 + node.attributes.len();
        if self.left < cost {
            self.stopped = true;
            return self.tell(graph.root, Limit::Visits);
        }
        self.left -= cost;

        let about = self.described(id);
        let mut way = way.clone();
        way.unit = about.unit.or(way.unit);
        self.attributes(id, &node.attributes, &mut way);
        let mut children = node.children.as_slice();
        match &node.kind {
            NodeKind::Instance => way.name = about.name.clone().or(way.name),
            NodeKind::Part => self.enter(id, ComponentKind::Part, &about, &mut way),
            NodeKind::Assembly => self.enter(id, ComponentKind::Assembly, &about, &mut way),
            NodeKind::Partition(path) if depth > 0 && children.is_empty() => {
                self.enter(id, ComponentKind::External(path.clone()), &about, &mut way);
            }
            NodeKind::Switch(chosen) => {
                let chosen = usize::try_from(*chosen)
                    .ok()
                    .and_then(|i| children.get(i..)?.get(..1));
                children = chosen.unwrap_or_default();
            }
            NodeKind::Shape(kind, bounds) => {
                if way.inside.is_none() {
                    self.enter(id, ComponentKind::Part, &about, &mut way);
                }
                self.shape(*kind, *bounds, &about, &way);
            }
            NodeKind::Partition(_) | NodeKind::Group | NodeKind::Levels | NodeKind::Base => {}
        }
        self.on_path.insert(id);
        let levels = node.kind == NodeKind::Levels && !way.levelled;
        way.levelled |= levels;
        for (i, &child) in children.iter().enumerate() {
            if self.stopped {
                break;
            }
            if levels {
                way.level = u32::try_from(i).unwrap_or(u32::MAX);
            }
            self.visit(child, &way, depth + 1);
        }
        self.on_path.remove(&id);
    }

    /// Accumulate a node's attributes in their order.
    fn attributes(&mut self, node: i32, ids: &[i32], way: &mut Way) {
        let graph = self.graph;
        for id in ids {
            match graph.attributes.get(id) {
                Some(Attribute::Transform(map)) => {
                    let unit = way.unit.or_else(|| self.unit_below(node, 0));
                    let mm = unit.map_or(1.0, Unit::mm);
                    let map = Affine::from_axes(
                        map.x_axis(),
                        map.y_axis(),
                        map.z_axis(),
                        (map.translation_part() * mm).to_point(),
                    );
                    way.placement = way.placement * map;
                }
                Some(Attribute::Material(m)) => {
                    way.paint = way.paint.with(m);
                    if let Some(inside) = &mut way.inside
                        && inside.first
                    {
                        inside.materials.push(*m);
                    }
                }
                Some(Attribute::Ignored) => {}
                None if graph.is_skipped(*id) => {}
                None => self.tell(*id, Refusal::NoObject),
            }
        }
    }

    /// The first unit named at or below a node.
    fn unit_below(&mut self, id: i32, depth: usize) -> Option<Unit> {
        if let Some(&known) = self.below.get(&id) {
            return known;
        }
        if depth >= self.limits.depth {
            return None;
        }
        // What a node that holds itself finds on its way round.
        self.below.insert(id, None);
        let graph = self.graph;
        let mut found = self.described(id).unit;
        for &child in graph.nodes.get(&id).map_or(&[][..], |n| &n.children) {
            if found.is_some() {
                break;
            }
            found = self.unit_below(child, depth + 1);
        }
        self.below.insert(id, found);
        found
    }

    /// What a node's properties say, its segments of properties read.
    fn described(&mut self, id: i32) -> Arc<Described> {
        if let Some(known) = self.described.get(&id) {
            return Arc::clone(known);
        }
        let mut out = Described::default();
        let graph = self.graph;
        for (key, value) in graph.properties(id) {
            if let Value::Segment { id: segment, kind } = value {
                if *kind == SegmentKind::MetaData
                    && let Some(more) = self.late(id, *segment)
                {
                    out.properties
                        .extend(more.into_iter().map(|(key, value)| Property { key, value }));
                } else {
                    out.segments.push((*segment, *kind));
                }
            } else {
                out.properties.push(Property {
                    key: Arc::clone(key),
                    value: value.clone(),
                });
            }
        }
        out.unit = self.unit_of(&out.properties);
        out.name = text_of(&out.properties, NAME_KEY)
            .map(name_part)
            .or_else(|| text_of(&out.properties, "Name"))
            .or_else(|| text_of(&out.properties, "CAD_PART_NAME"))
            .filter(|name| !name.is_empty())
            .map(Arc::from);
        let out = Arc::new(out);
        self.described.insert(id, Arc::clone(&out));
        out
    }

    /// The unit the properties name, a name that is no unit's noted.
    fn unit_of(&mut self, properties: &[Property]) -> Option<Unit> {
        // One note in the reference drops the key's last letter.
        let named = text_of(properties, unit::KEY)
            .or_else(|| text_of(properties, unit::KEY.trim_end_matches('S')))?;
        let unit = Unit::from_file_name(named);
        if unit.is_none() {
            let finding = Finding::UnknownUnit(named.to_owned());
            if !self.out.findings.contains(&finding) {
                self.out.findings.push(finding);
            }
        }
        unit
    }

    /// The properties in a segment of their own; `None` for a segment that holds something else
    /// or cannot be read, which stays among those not read.
    fn late(&mut self, node: i32, segment: Guid) -> Option<Pairs> {
        let read = self.file.segment(segment, self.limits).and_then(|s| {
            self.late = self.late.checked_sub(s.data.len()).ok_or(Limit::Unpacked)?;
            late_properties(&s)
        });
        match read {
            Ok(Some(properties)) => {
                self.read.insert(segment);
                Some(properties)
            }
            Ok(None) => None,
            Err(cause) => {
                self.tell(node, cause);
                None
            }
        }
    }

    /// Place a node's component, and go on inside it.
    fn enter(&mut self, id: i32, kind: ComponentKind, about: &Described, way: &mut Way) {
        let key = (id, way.unit);
        let known = self.components.get(&key).copied();
        let component = known.unwrap_or(self.out.components.len());
        if known.is_none() {
            self.components.insert(key, component);
            let mm = way.unit.map_or(1.0, Unit::mm);
            let chord = text_of(&about.properties, CHORD_KEY).map_or_else(Vec::new, |t| {
                t.split_whitespace()
                    .map_while(|x| x.parse::<f64>().ok().filter(|x| x.is_finite()))
                    .map(|x| x * mm)
                    .collect()
            });
            self.out.components.push(Component {
                kind,
                name: about.name.clone(),
                unit: way.unit,
                shapes: Vec::new(),
                segments: about.segments.clone(),
                chord,
                properties: about.properties.clone(),
            });
        }
        let outer = way.inside.as_ref();
        let placement = outer.map_or(way.placement, |o| o.placement * way.placement);
        self.out.occurrences.push(Occurrence {
            parent: outer.map(|o| o.occurrence),
            component,
            name: way.name.take(),
            placement,
            colour: way.paint.colour(),
            paint: way.paint,
        });
        way.inside = Some(Inside {
            occurrence: self.out.occurrences.len() - 1,
            component,
            first: known.is_none(),
            placement,
            materials: Vec::new(),
        });
        way.placement = Affine::IDENTITY;
        way.level = 0;
        way.levelled = false;
    }

    /// Add a shape to the component it is in, when that is met for the first time.
    fn shape(&mut self, kind: ShapeKind, bounds: [[f32; 3]; 2], about: &Described, way: &Way) {
        let Some(inside) = way.inside.as_ref().filter(|i| i.first) else {
            return;
        };
        let number = inside.component;
        let segment = about
            .segments
            .iter()
            .find(|(_, k)| matches!(k, SegmentKind::Shape(_)))
            .map(|&(id, _)| id);
        let Some(component) = self.out.components.get_mut(number) else {
            return;
        };
        if component.shapes.is_empty() && component.unit.is_none() {
            self.out.findings.push(Finding::NoUnit(number));
        }
        component.shapes.push(Shape {
            kind,
            level: way.level,
            segment,
            placement: way.placement,
            bounds,
            materials: inside.materials.clone(),
        });
    }
}

/// The text of a property.
fn text_of<'p>(properties: &'p [Property], key: &str) -> Option<&'p str> {
    properties.iter().find_map(|p| match &p.value {
        Value::Text(text) if p.plain_key() == key => Some(&**text),
        _ => None,
    })
}

/// The name in a part's, assembly's or instance's name text, which adds a version and an
/// instance number, `name;0;1:` (§11.9.5). A text of another form is the name whole.
fn name_part(text: &str) -> &str {
    let number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    text.strip_suffix(':')
        .and_then(|t| t.rsplit_once(';'))
        .filter(|(_, n)| number(n))
        .and_then(|(t, _)| t.rsplit_once(';'))
        .filter(|(_, n)| number(n))
        .map_or(text, |(name, _)| name)
}

impl Component {
    /// The corners of a box around its shapes at the finest level, in millimetres, from the
    /// boxes the file states; `None` for a component without shapes.
    #[must_use]
    pub fn stated_box(&self) -> Option<[Point3; 2]> {
        let mm = self.unit.map_or(1.0, Unit::mm);
        let mut out: Option<[Point3; 2]> = None;
        for shape in self.shapes.iter().filter(|s| s.level == 0) {
            let [a, b] = shape.bounds;
            for corner in 0..8_u8 {
                let pick = |i: usize| {
                    let from = if corner >> i & 1 == 0 { &a } else { &b };
                    f64::from(from.get(i).copied().unwrap_or_default()) * mm
                };
                let p = shape
                    .placement
                    .apply(Point3::new(pick(0), pick(1), pick(2)));
                let [low, high] = out.unwrap_or([p, p]);
                let low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
                let high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
                out = Some([low.to_point(), high.to_point()]);
            }
        }
        out
    }
}
