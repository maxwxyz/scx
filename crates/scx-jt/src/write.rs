// Written for solidcorex. Apache-2.0.
//! [`write`]: parts, assemblies, instances, colours, names, units and one level of detail as a
//! JT file.
//!
//! Integers are stored as they are and no segment is packed, which the format allows (§10.2.1,
//! §4.1.3). The same input gives the same bytes: the identifiers a file needs are made from its
//! contents.

use scx_num::extent3d::Extent3d;
use scx_num::fmath;
use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_tess_model::Mesh;

use crate::bytes::ByteOrder;
use crate::element::{END, HEADER};
use crate::error::{JtError, Limit, MeshFault, Refusal};
use crate::file::{ENTRY_SIZE, SEGMENT_HEADER, SegmentKind, VERSION_END, VERSION_TEXT};
use crate::graph::{ALPHA, DIFFUSE};
use crate::guid::Guid;
use crate::hash;
use crate::kinds;
use crate::out::Out;
use crate::structure::{CHORD_KEY, Colour, NAME_KEY, SHOWN};
use crate::triangles::Triangles;
use crate::unit::{self, Unit};

/// The key a shape's segment is named under. The reference gives none.
const SHAPE_KEY: &str = "Shape";
/// The flags every property atom has (§5.5.1).
const ATOM_FLAGS: u32 = 0x4000_0000;
/// The attribute flag that says it is to be kept in a file.
const KEPT: u8 = 0x08;
/// A material that is seen through: blending on, its own colour by its alpha over what is
/// behind by the rest.
const SEEN_THROUGH: u16 = 0x10 | 6 << 6 | 7 << 11;

/// What to write: a list of parts and assemblies, each of which places only earlier ones. The
/// last is the whole.
#[derive(Clone, Debug, Default)]
pub struct Model<'a> {
    /// The parts and assemblies.
    pub components: Vec<NewComponent<'a>>,
}

/// A part or an assembly to write.
#[derive(Clone, Debug)]
pub struct NewComponent<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its colour, where it has one.
    pub colour: Option<Colour>,
    /// What it is made of.
    pub content: Content<'a>,
}

/// What a component to write is made of.
#[derive(Clone, Debug)]
pub enum Content<'a> {
    /// A part.
    Part {
        /// Its mesh, in millimetres. The triangles' normals and faces are written where the mesh
        /// has them; its edges are not.
        mesh: &'a Mesh,
        /// How far the mesh may be from the exact shape, where that is known.
        chord: Option<Length>,
    },
    /// An assembly of earlier components.
    Assembly(Vec<Instance<'a>>),
}

/// One placing of a component in an assembly to write.
#[derive(Clone, Debug)]
pub struct Instance<'a> {
    /// The instance's own name, where it has one.
    pub name: Option<&'a str>,
    /// The component: one before the assembly in [`Model::components`].
    pub component: usize,
    /// Where it is in the assembly, in millimetres.
    pub placement: Affine,
    /// A colour for all that is in it, over the components' own.
    pub colour: Option<Colour>,
}

/// How to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The unit the lengths in the file are in.
    pub unit: Unit,
    /// The order of the bytes of each value.
    pub order: ByteOrder,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            unit: Unit::Millimetre,
            order: ByteOrder::Little,
        }
    }
}

/// Write a model as a JT file of version 10.5.
///
/// Lengths go through `f32`, the only numbers the format has for points of a mesh.
///
/// # Errors
///
/// A [`Refusal`] for a model without components, an instance of a component that is not before
/// its assembly, a placement that is not finite or flattens space, or a mesh with a
/// [`MeshFault`]; [`Limit::Written`] for more than the format can count.
pub fn write(model: &Model<'_>, options: &Options) -> Result<Vec<u8>, JtError> {
    let mut scene = Scene::new(*options);
    for (number, component) in model.components.iter().enumerate() {
        scene.component(component).map_err(|source| {
            JtError::from(Refusal::Component {
                number,
                source: Box::new(source),
            })
        })?;
    }
    let whole = scene.done.last().copied().ok_or(Refusal::Empty)?;
    let name = model.components.last().map_or("", |c| c.name);
    let (graph, mut segments) = scene.finish(whole, name)?;
    let id = identifier(|seed| hash_of(&graph.bytes, seed));
    segments.insert(
        0,
        NewSegment {
            id,
            kind: SegmentKind::SceneGraph,
            data: graph,
        },
    );
    assemble(id, &segments, options.order)
}

/// A segment to write: its data comes after its header and compression fields.
struct NewSegment {
    id: Guid,
    kind: SegmentKind,
    data: Out,
}

/// An identifier made from the four hashes, by the seeds 1 to 4, of what it names.
fn identifier(hash: impl Fn(u32) -> u32) -> Guid {
    let [a, b, c, d] = [1, 2, 3, 4].map(hash);
    let [e, f, g, h] = c.to_le_bytes();
    let [i, j, k, l] = d.to_le_bytes();
    Guid(a, (b >> 16) as u16, b as u16, [e, f, g, h, i, j, k, l])
}

/// The hash of some bytes by a seed.
fn hash_of(data: &[u8], seed: u32) -> u32 {
    let (chunks, rest) = data.as_chunks::<4>();
    let mut words: Vec<u32> = chunks.iter().map(|&c| u32::from_le_bytes(c)).collect();
    let mut last = [0; 4];
    for (to, &from) in last.iter_mut().zip(rest) {
        *to = from;
    }
    words.push(u32::from_le_bytes(last));
    hash::words(&words, seed)
}

/// The whole file: header, contents, segments (§4.1).
fn assemble(graph: Guid, segments: &[NewSegment], order: ByteOrder) -> Result<Vec<u8>, JtError> {
    let mut out = Out::new(order);
    out.bytes = format!(
        "{:<width$}",
        "Version 10.5 scx",
        width = VERSION_TEXT - VERSION_END.len()
    )
    .into_bytes();
    out.bytes.extend_from_slice(VERSION_END);
    out.u8(match order {
        ByteOrder::Little => 0,
        ByteOrder::Big => 1,
    });
    out.i32(0);
    let contents = out.bytes.len() + 8 + Guid::SIZE;
    out.u64(contents as u64);
    out.guid(graph);

    let fields = |s: &NewSegment| if s.kind.can_be_packed() { 9 } else { 0 };
    out.count(segments.len())?;
    let mut offset = contents + 4 + ENTRY_SIZE * segments.len();
    for s in segments {
        let length = SEGMENT_HEADER + fields(s) + s.data.bytes.len();
        out.guid(s.id);
        out.u64(offset as u64);
        out.count(length)?;
        out.u32(s.kind.code() << 24);
        offset += length;
    }
    for s in segments {
        out.guid(s.id);
        out.u32(s.kind.code());
        out.count(SEGMENT_HEADER + fields(s) + s.data.bytes.len())?;
        if s.kind.can_be_packed() {
            // Not packed: the flag, the length with the algorithm's byte, and the algorithm.
            out.u32(0);
            out.count(s.data.bytes.len() + 1)?;
            out.u8(1);
        }
        out.bytes.extend_from_slice(&s.data.bytes);
    }
    Ok(out.bytes)
}

/// How much is in a component, everything it places counted as often as it is placed.
#[derive(Clone, Copy, Debug, Default)]
struct Amount {
    points: u64,
    nodes: u64,
    triangles: u64,
    /// In the file's unit.
    area: f64,
    /// In the file's unit.
    bounds: Option<Extent3d>,
}

impl Amount {
    fn add(&mut self, other: &Self) {
        self.points = self.points.saturating_add(other.points);
        self.nodes = self.nodes.saturating_add(other.nodes);
        self.triangles = self.triangles.saturating_add(other.triangles);
        self.area += other.area;
        self.bounds = match (self.bounds, other.bounds) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        };
    }

    /// The least and the most of each count, which are one.
    fn ranges(&self, out: &mut Out) {
        for n in [self.points, self.nodes, self.triangles] {
            let n = i32::try_from(n).unwrap_or(i32::MAX);
            out.i32(n);
            out.i32(n);
        }
    }
}

/// The corners of a box, `[0; 3]` twice for none.
fn corners(bounds: Option<Extent3d>) -> [f32; 6] {
    bounds.map_or([0.0; 6], |b| {
        let [low, high] = [b.min(), b.max()];
        [low.x, low.y, low.z, high.x, high.y, high.z].map(|x| x as f32)
    })
}

/// The scene graph being written.
struct Scene {
    options: Options,
    /// The nodes and attributes, then the property atoms: written one after the other.
    objects: Out,
    atoms: Out,
    /// Pairs of an object and its properties' atoms.
    table: Vec<(i32, Vec<[i32; 2]>)>,
    next: i32,
    /// Each component's node and amount.
    done: Vec<(i32, Amount)>,
    segments: Vec<NewSegment>,
}

/// The number of the scene graph's first object.
const ROOT: i32 = 1;

impl Scene {
    fn new(options: Options) -> Self {
        Self {
            options,
            objects: Out::new(options.order),
            atoms: Out::new(options.order),
            table: Vec::new(),
            next: ROOT + 1,
            done: Vec::new(),
            segments: Vec::new(),
        }
    }

    fn out(&self) -> Out {
        Out::new(self.options.order)
    }

    fn number(&mut self) -> Result<i32, JtError> {
        let id = self.next;
        self.next = id.checked_add(1).ok_or(Limit::Written)?;
        Ok(id)
    }

    // ---- Nodes ----

    /// The data every node starts with.
    fn node(&self, attributes: &[i32]) -> Result<Out, JtError> {
        let mut out = self.out();
        out.u8(1);
        out.u32(0);
        out.list(attributes)?;
        Ok(out)
    }

    /// The data every node with a list of children starts with.
    fn group(&self, attributes: &[i32], children: &[i32]) -> Result<Out, JtError> {
        let mut out = self.node(attributes)?;
        out.u8(1);
        out.list(children)?;
        Ok(out)
    }

    fn component(&mut self, c: &NewComponent<'_>) -> Result<(), JtError> {
        let id = self.number()?;
        let paint = c.colour.map(|c| self.paint(c, false)).transpose()?;
        let mut properties = vec![(NAME_KEY.to_owned(), Atom::Text(name_text(c.name, 0)))];
        let amount = match &c.content {
            Content::Part { mesh, chord } => {
                let name = self.options.unit.file_name().to_owned();
                properties.push((unit::KEY.to_owned(), Atom::Text(name)));
                if let Some(chord) = chord {
                    let chord = chord.mm() / self.options.unit.mm();
                    let key = format!("{CHORD_KEY}{SHOWN}");
                    properties.push((key, Atom::Text(chord.to_string())));
                }
                let (levels, amount) = self.shape(mesh)?;
                let mut data = self.group(paint.as_slice(), levels.as_slice())?;
                data.u8(1);
                data.u8(1);
                data.i32(0);
                element(&mut self.objects, kinds::PART, 1, id, &data)?;
                amount
            }
            Content::Assembly(instances) => {
                let mut amount = Amount::default();
                let mut children = Vec::new();
                for (i, instance) in instances.iter().enumerate() {
                    let (child, more) = self.instance(instance, i)?;
                    children.push(child);
                    amount.add(&more);
                }
                let mut data = self.group(paint.as_slice(), &children)?;
                data.u8(1);
                element(&mut self.objects, kinds::ASSEMBLY, 1, id, &data)?;
                amount
            }
        };
        self.properties(id, properties)?;
        let nodes = amount.nodes.saturating_add(1);
        self.done.push((id, Amount { nodes, ..amount }));
        Ok(())
    }

    /// The nodes from a part down to its shape, and the shape's segment; none for a mesh without
    /// triangles.
    fn shape(&mut self, mesh: &Mesh) -> Result<(Option<i32>, Amount), JtError> {
        let triangles = Triangles::new(mesh, self.options.unit)?;
        if triangles.len() == 0 {
            return Ok((None, Amount::default()));
        }
        let [low, high] = triangles.bounds;
        let point = |p: [f32; 3]| {
            let [x, y, z] = p.map(f64::from);
            Point3::new(x, y, z)
        };
        let mut amount = Amount {
            points: 3 * triangles.len() as u64,
            nodes: 1,
            triangles: triangles.len() as u64,
            area: triangles.area,
            bounds: Extent3d::from_corners(point(low), point(high)),
        };
        let [levels, group, shape] = [self.number()?, self.number()?, self.number()?];

        let mut data = self.group(&[], &[group])?;
        data.u8(1);
        data.u8(1);
        // No limits on the distance: the one level always counts. Then the shape's middle.
        data.count(0)?;
        for (l, h) in low.into_iter().zip(high) {
            data.f32(l / 2.0 + h / 2.0);
        }
        element(&mut self.objects, kinds::RANGE_LEVELS, 1, levels, &data)?;
        let data = self.group(&[], &[shape])?;
        element(&mut self.objects, kinds::GROUP, 1, group, &data)?;

        let mut data = self.node(&[])?;
        data.u8(1);
        data.f32s(&low);
        data.f32s(&high);
        data.f32(amount.area as f32);
        amount.ranges(&mut data);
        // The size in memory is not known; nothing is lost in packing.
        data.u32(0);
        data.f32(0.0);
        data.u8(1);
        data.u64(triangles.bindings());
        element(&mut self.objects, kinds::TRIANGLES, 2, shape, &data)?;

        let data = triangles.write(self.out())?;
        let place = u32::try_from(self.segments.len()).map_err(|_| Limit::Written)?;
        // By the shape's numbers, not its bytes, so that both byte orders give one identifier.
        let id = identifier(|seed| hash::words(&[place], triangles.hash(seed)));
        let kind = SegmentKind::Shape(Some(0));
        self.segments.push(NewSegment { id, kind, data });
        let late = Atom::Segment(id, kind);
        self.properties(shape, vec![(SHAPE_KEY.to_owned(), late)])?;
        // The shape, its group and its levels.
        amount.nodes = 3;
        Ok((Some(levels), amount))
    }

    fn instance(&mut self, i: &Instance<'_>, place: usize) -> Result<(i32, Amount), JtError> {
        let &(child, mut amount) = self
            .done
            .get(i.component)
            .ok_or(Refusal::LaterComponent(i.component))?;
        let id = self.number()?;
        let mut attributes = Vec::new();
        if let Some(colour) = i.colour {
            attributes.push(self.paint(colour, true)?);
        }
        let unit = self.options.unit.mm();
        let t = i.placement.translation_part() / unit;
        let axes = [
            i.placement.x_axis(),
            i.placement.y_axis(),
            i.placement.z_axis(),
        ];
        let [x, y, z] = axes;
        let volume = x.cross(y).dot(z);
        let map = Affine::from_axes(x, y, z, t.to_point());
        if !map.is_finite() || !volume.is_finite() || volume == 0.0 {
            return Err(Refusal::Transform.into());
        }
        if map != Affine::IDENTITY {
            attributes.push(self.transform(axes, t)?);
        }
        let mut data = self.node(&attributes)?;
        data.u8(1);
        data.i32(child);
        element(&mut self.objects, kinds::INSTANCE, 0, id, &data)?;
        if let Some(name) = i.name {
            let name = Atom::Text(name_text(name, place));
            self.properties(id, vec![(NAME_KEY.to_owned(), name)])?;
        }
        amount.nodes = amount.nodes.saturating_add(1);
        // Exact for a placement that scales all ways alike; the file's area is a hint to viewers.
        let scale = fmath::cbrt(volume.abs());
        amount.area *= scale * scale;
        if let Some(b) = amount.bounds {
            amount.bounds = Some(map.transformed_box(b).ok_or(Refusal::Transform)?);
        }
        Ok((id, amount))
    }

    // ---- Attributes ----

    /// The data every attribute starts with. Version 1 has no palette.
    fn attribute(&self, finals: u32) -> Out {
        let mut out = self.out();
        out.u8(1);
        out.u8(KEPT);
        out.u32(0);
        out.u32(finals);
        out.u8(1);
        out
    }

    /// A material of a colour. One that is `over` those below it is final, so that it holds.
    fn paint(&mut self, colour: Colour, over: bool) -> Result<i32, JtError> {
        let Colour {
            rgb: rgb @ [r, g, b],
            alpha,
        } = colour;
        if ![r, g, b, alpha].iter().all(|x| (0.0..=1.0).contains(x)) {
            return Err(Refusal::Colour.into());
        }
        let id = self.number()?;
        let mut data = self.attribute(if over { DIFFUSE | ALPHA } else { 0 });
        data.u16(if alpha < 1.0 { SEEN_THROUGH } else { 0 });
        // Ambient, diffuse, specular and emitted light; the last three are the shininess, the
        // reflectivity and the bumpiness.
        data.f32s(&rgb.map(|x| 0.25 * x));
        data.f32(1.0);
        data.f32s(&[r, g, b, alpha]);
        data.f32s(&[0.2, 0.2, 0.2, 1.0]);
        data.f32s(&[0.0, 0.0, 0.0, 1.0]);
        data.f32s(&[20.0, 0.0, 1.0]);
        element(&mut self.objects, kinds::MATERIAL, 3, id, &data)?;
        Ok(id)
    }

    /// A placement: the matrix's entries that differ from the identity's, for a point written as
    /// a row before it.
    fn transform(&mut self, [x, y, z]: [Vec3; 3], t: Vec3) -> Result<i32, JtError> {
        let id = self.number()?;
        let rows = [
            [x.x, x.y, x.z, 0.0],
            [y.x, y.y, y.z, 0.0],
            [z.x, z.y, z.z, 0.0],
            [t.x, t.y, t.z, 1.0],
        ];
        let mut mask = 0_u16;
        let mut values = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            for (j, &value) in row.iter().enumerate() {
                mask <<= 1;
                if value != f64::from(u8::from(i == j)) {
                    mask |= 1;
                    values.push(value);
                }
            }
        }
        let mut data = self.attribute(0);
        data.u16(mask);
        for value in values {
            data.f64(value);
        }
        element(&mut self.objects, kinds::TRANSFORM, 3, id, &data)?;
        Ok(id)
    }

    // ---- Properties ----

    fn atom(&mut self, atom: &Atom) -> Result<i32, JtError> {
        let id = self.number()?;
        let mut data = self.out();
        // The atoms' data is of version 2 (§11.6.1).
        data.u8(2);
        data.u32(ATOM_FLAGS);
        data.u8(2);
        let (kind, base) = match atom {
            Atom::Text(text) => {
                data.text(text)?;
                (kinds::TEXT_ATOM, 5)
            }
            Atom::Segment(segment, kind) => {
                data.guid(*segment);
                data.u32(kind.code());
                // The object in that segment, and a number that is at least 1.
                data.i32(1);
                data.i32(1);
                (kinds::LATE_ATOM, 8)
            }
        };
        element(&mut self.atoms, kind, base, id, &data)?;
        Ok(id)
    }

    fn properties(&mut self, object: i32, all: Vec<(String, Atom)>) -> Result<(), JtError> {
        let mut pairs = Vec::new();
        for (key, value) in all {
            pairs.push([self.atom(&Atom::Text(key))?, self.atom(&value)?]);
        }
        self.table.push((object, pairs));
        Ok(())
    }

    /// The scene graph's data, the root first, and the shapes' segments.
    fn finish(
        self,
        (whole, amount): (i32, Amount),
        name: &str,
    ) -> Result<(Out, Vec<NewSegment>), JtError> {
        let mut data = self.group(&[], &[whole])?;
        // The box is written.
        data.i32(1);
        data.text(&format!("{name}.jt"))?;
        data.f32s(&corners(amount.bounds));
        data.f32(amount.area as f32);
        amount.ranges(&mut data);

        let mut out = self.out();
        element(&mut out, kinds::PARTITION, 1, ROOT, &data)?;
        out.bytes.extend_from_slice(&self.objects.bytes);
        out.bytes.extend_from_slice(&self.atoms.bytes);
        element(&mut out, END, 255, 0, &self.out())?;
        out.i16(1);
        out.count(self.table.len())?;
        for (object, pairs) in &self.table {
            out.i32(*object);
            for &[key, value] in pairs {
                out.i32(key);
                out.i32(value);
            }
            out.i32(0);
        }
        Ok((out, self.segments))
    }
}

/// A property's key or value to write.
enum Atom {
    Text(String),
    Segment(Guid, SegmentKind),
}

/// A name as the format has it: with a version and an instance's number (§11.9.5).
fn name_text(name: &str, instance: usize) -> String {
    format!("{name};0;{instance}:")
}

/// Write one element: its length, which counts its data (`element::Counts::Data`), its header
/// and its data.
fn element(out: &mut Out, kind: Guid, base: u8, id: i32, data: &Out) -> Result<(), JtError> {
    const { assert!(HEADER == Guid::SIZE + 1 + 4) };
    out.count(data.bytes.len())?;
    out.guid(kind);
    out.u8(base);
    out.i32(id);
    out.bytes.extend_from_slice(&data.bytes);
    Ok(())
}

impl From<MeshFault> for JtError {
    fn from(fault: MeshFault) -> Self {
        Refusal::Mesh(fault).into()
    }
}
