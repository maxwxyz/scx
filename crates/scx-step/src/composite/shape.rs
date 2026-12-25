// Written for solidcorex. Apache-2.0.
//! The shapes of plies, cores and laminate tables (the practice's sections 3.1.1 and 3.1.2.3
//! to 3.1.2.6), each with its geometry as the file gives it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use scx_p21::exchange::{Exchange, Instance, Param};
use scx_p21::part42::geom::{Curve, P3, Placement, Surface};
use scx_p21::part42::read::Reader;
use scx_p21::product::body_kind;
use scx_p21::units::Units;
use scx_p21::{DataSection, P21Error};

use super::graph::{aspect as aspect_of, items, plain, representation, text};
use super::orientation::item_name;
use super::unit::{angle, length, sizes};
use super::{Unread, UnreadKind};
use crate::skeleton::{self, wrong};
use crate::units::{self, Resolved};
use crate::{ImportedBody, ReadOptions};

/// The most instances copied, over one read, to read curves written as complex instances.
const MAX_COPIED: usize = 1_000_000;

/// What a shape shows, by the name of its `SHAPE_ASPECT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShapeKind {
    /// The ply as laid (`laid ply shape`).
    Laid,
    /// The ply cut flat (`flat pattern ply shape`).
    FlatPattern,
    /// The ply projected on a surface (`... projected surface ply shape`).
    OnSurface,
    /// The ply projected on a plane (`... projected view ply shape`).
    OnView,
    /// The surface a ply lies on (`basis surface`, `face surface`).
    BasisSurface,
    /// A ply's outer edge (`outer edge`, `outer bound`, `defining boundary`).
    OuterEdge,
    /// A ply's holes (`cutouts`, `inner bounds`).
    Cutouts,
    /// The surface a table's first layer lies on (`base surface`).
    BaseSurface,
    /// The surface over a table's last layer (`resulting surface`).
    ResultingSurface,
    /// Any other: [`Shape::name`] has its name. A whole shape with no aspect is one.
    Other,
}

/// One shape of a ply, a core or a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// The `SHAPE_ASPECT` (entity id); `None` for the whole shape of the product definition.
    pub aspect: Option<u64>,
    /// The aspect's name, or the representation's where there is no aspect.
    pub name: String,
    /// The aspect's description: of a surface ply shape, which surface it is on.
    pub description: String,
    /// What the name says it is.
    pub kind: ShapeKind,
    /// The name says it is a manufacturing shape, not the nominal one.
    pub manufacturing: bool,
    /// Its representation (entity id).
    pub representation: u64,
    /// Its solids and sheets, planned as [`read`](crate::read) plans a part's: build them with
    /// [`build_body`](crate::build_body).
    pub bodies: Vec<Arc<ImportedBody>>,
    /// Its surfaces outside those bodies, each with its entity id.
    pub surfaces: Vec<(u64, Arc<Surface>)>,
    /// Its curves outside those bodies.
    pub curves: Vec<Arc<Outline>>,
    /// Its points (mm).
    pub points: Vec<P3>,
    /// Its placements (mm): the frame of a flat pattern among them.
    pub placements: Vec<Placement>,
    /// Its directions, as written.
    pub directions: Vec<P3>,
    /// The length it states (mm): the offset of a surface ply shape, the height of a core's
    /// bevelled sheet.
    pub length: Option<f64>,
    /// The angle it states (radians): the bevel of a core's sheet.
    pub angle: Option<f64>,
}

/// The surface a table's first layer lies on.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseSurface {
    /// The surface (entity id).
    pub entity: u64,
    /// The surface.
    pub surface: Arc<Surface>,
    /// The side the material is on, as a direction in the part (as written, not normalised).
    pub side: Option<P3>,
}

/// A curve, or a composite curve as the curves it is joined from.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The curve (entity id).
    pub entity: u64,
    /// Its segments, in order; one for a curve that is not a composite.
    pub segments: Vec<Segment>,
}

/// One curve of an [`Outline`].
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    /// The curve, in millimetres.
    pub curve: Arc<Curve>,
    /// Whether the outline runs along it in its own sense.
    pub same_sense: bool,
}

type Context = Option<u64>;
type Result<T> = core::result::Result<T, P21Error>;

/// Reads geometry in the units of each representation's context, each entity once.
pub(super) struct Geometry<'a> {
    ex: &'a Exchange,
    opts: &'a ReadOptions,
    readers: BTreeMap<Context, Option<Reader<'a>>>,
    outlines: BTreeMap<(Context, u64), Result<Arc<Outline>>>,
    bodies: BTreeMap<(Context, u64), Result<Vec<Arc<ImportedBody>>>>,
    copied: usize,
}

impl<'a> Geometry<'a> {
    pub fn new(ex: &'a Exchange, opts: &'a ReadOptions) -> Self {
        Self {
            ex,
            opts,
            readers: BTreeMap::new(),
            outlines: BTreeMap::new(),
            bodies: BTreeMap::new(),
            copied: 0,
        }
    }

    /// The reader in `context`'s units, or the fault of a context that does not say them.
    fn reader(&mut self, context: Context) -> Result<&mut Reader<'a>> {
        let (ex, assume) = (self.ex, self.opts.assume_units);
        self.readers
            .entry(context)
            .or_insert_with(|| Some(Reader::new(ex, resolved(ex, context, assume)?.units)))
            .as_mut()
            .ok_or_else(|| {
                let id = context.unwrap_or_default();
                match ex.get(id) {
                    Some(e) => wrong(e, id, "a context with a length and a plane angle unit"),
                    None => skeleton::fail(id, scx_p21::error::EntityCause::Missing),
                }
            })
    }

    fn get(&self, id: u64) -> Result<&'a Instance> {
        skeleton::get(self.ex, id)
    }

    pub fn placement(&mut self, context: Context, id: u64) -> Result<Placement> {
        let e = self.get(id)?;
        if !e.is_complex() {
            return self.reader(context)?.placement(id);
        }
        let units = self.reader(context)?.units();
        let copy = self.standalone(id, e)?;
        Reader::new(&copy, units).placement(id)
    }

    fn surface(&mut self, context: Context, id: u64) -> Result<Arc<Surface>> {
        self.reader(context)?.surface(id)
    }

    pub fn outline(&mut self, context: Context, id: u64) -> Result<Arc<Outline>> {
        if let Some(o) = self.outlines.get(&(context, id)) {
            return o.clone();
        }
        let o = self.read_outline(context, id).map(Arc::new);
        self.outlines.insert((context, id), o.clone());
        o
    }

    fn read_outline(&mut self, context: Context, id: u64) -> Result<Outline> {
        let e = self.get(id)?;
        let composite = COMPOSITES.iter().find_map(|n| e.record(n));
        let segments = if let Some(p) = composite {
            let listed = skeleton::refs(id, p, usize::from(!e.is_complex()))?;
            let mut segments = Vec::with_capacity(listed.len());
            for s in listed {
                let e = self.get(s)?;
                let p = e
                    .record("COMPOSITE_CURVE_SEGMENT")
                    .or_else(|| e.record("REPARAMETRISED_COMPOSITE_CURVE_SEGMENT"))
                    .ok_or_else(|| wrong(e, s, "COMPOSITE_CURVE_SEGMENT"))?;
                let curve = skeleton::reference(s, p, 2)?;
                segments.push(Segment {
                    same_sense: skeleton::boolean(s, p, 1)?,
                    curve: self.reader(context)?.curve(curve)?,
                });
            }
            segments
        } else {
            let spline = e.has("B_SPLINE_CURVE");
            let curve = if e.is_complex() && !spline {
                let units = self.reader(context)?.units();
                let copy = self.standalone(id, e)?;
                Reader::new(&copy, units).curve(id)?
            } else {
                self.reader(context)?.curve(id)?
            };
            vec![Segment {
                curve,
                same_sense: true,
            }]
        };
        Ok(Outline {
            entity: id,
            segments,
        })
    }

    /// What `#id` stands on, as an exchange of its own with `#id` (the complex instance `e`) as
    /// the simple instance the geometry reader takes: a basis direction is a placement or a
    /// curve with one record more.
    fn standalone(&mut self, id: u64, e: &'a Instance) -> Result<Exchange> {
        let simple = simple(e).ok_or_else(|| wrong(e, id, "a placement or a curve"))?;
        let mut instances = BTreeMap::new();
        let mut next = Vec::new();
        refer(&simple, &mut next);
        instances.insert(id, simple);
        while let Some(at) = next.pop() {
            if instances.contains_key(&at) {
                continue;
            }
            let Some(e) = self.ex.get(at) else { continue };
            self.copied += 1;
            if self.copied > MAX_COPIED {
                return Err(scx_p21::Limit::TooManyInstances {
                    id,
                    limit: MAX_COPIED,
                }
                .into());
            }
            refer(e, &mut next);
            instances.insert(at, e.clone());
        }
        let mut copy = Exchange::default();
        let (section, _) = DataSection::new(None, instances.into_iter().collect());
        copy.sections.push(section);
        Ok(copy)
    }

    fn body(&mut self, rep: u64, context: Context, id: u64) -> Result<Vec<Arc<ImportedBody>>> {
        if let Some(b) = self.bodies.get(&(context, id)) {
            return b.clone();
        }
        let b = self.read_body(rep, context, id);
        self.bodies.insert((context, id), b.clone());
        b
    }

    fn read_body(&mut self, rep: u64, context: Context, id: u64) -> Result<Vec<Arc<ImportedBody>>> {
        let e = self.get(id)?;
        let kind = body_kind(e.name()).ok_or_else(|| wrong(e, id, "a body"))?;
        self.reader(context)?;
        let resolved = resolved(self.ex, context, self.opts.assume_units)
            .ok_or_else(|| wrong(e, id, "a body with units"))?;
        let plan = skeleton::body(self.ex, id, kind, self.opts.closed_models)?;
        let name = text(e.params(), 0);
        Ok(skeleton::pieces(plan)
            .into_iter()
            .map(|(kind, shells)| {
                Arc::new(ImportedBody {
                    entity: id,
                    name: name.to_owned(),
                    kind,
                    representation: Some(rep),
                    context: resolved,
                    shells,
                    proved_to: self.opts.proved_to,
                })
            })
            .collect())
    }

    /// The shape representation `rep` gives, of the aspect `aspect`, with the items of `more`
    /// (representations of the same shape). Every item is counted against `links`; past it the
    /// shape ends there, and `unread` says so of its representation.
    pub fn shape(
        &mut self,
        aspect: Option<u64>,
        rep: u64,
        more: &[u64],
        links: &mut Links,
        unread: &mut Unsaid,
    ) -> Option<Shape> {
        let e = self.ex.get(rep)?;
        let p = representation(e)?;
        let of = aspect.and_then(|a| aspect_of(self.ex, self.ex.get(a)?));
        let name = of.map_or_else(|| text(p, 0), |a| text(a, 0));
        let (kind, manufacturing) = if of.is_some() {
            shape_kind(name)
        } else {
            (ShapeKind::Other, false)
        };
        let mut shape = Shape {
            aspect,
            name: name.to_owned(),
            description: of.map_or("", |a| text(a, 1)).to_owned(),
            kind,
            manufacturing,
            representation: rep,
            bodies: Vec::new(),
            surfaces: Vec::new(),
            curves: Vec::new(),
            points: Vec::new(),
            placements: Vec::new(),
            directions: Vec::new(),
            length: None,
            angle: None,
        };
        for &rep in core::iter::once(&rep).chain(more) {
            let Some(e) = self.ex.get(rep) else { continue };
            let context = representation(e)
                .and_then(|p| p.get(2))
                .and_then(Param::as_ref_id);
            for item in items(e) {
                if !links.one() {
                    unread.say(rep, UnreadKind::TooMany);
                    return Some(shape);
                }
                let set = self.ex.get(item).and_then(|e| {
                    e.record("GEOMETRIC_SET")
                        .or_else(|| e.record("GEOMETRIC_CURVE_SET"))
                        .filter(|p| !p.is_empty())
                        .and_then(|p| p.last()?.as_list())
                });
                let Some(set) = set else {
                    self.item(rep, context, item, &mut shape, unread);
                    continue;
                };
                for element in set.iter().filter_map(Param::as_ref_id) {
                    if !links.one() {
                        unread.say(rep, UnreadKind::TooMany);
                        return Some(shape);
                    }
                    self.item(rep, context, element, &mut shape, unread);
                }
            }
        }
        Some(shape)
    }

    fn item(&mut self, rep: u64, context: Context, id: u64, to: &mut Shape, unread: &mut Unsaid) {
        if let Err(what) = self.add(rep, context, id, to) {
            unread.say(id, what);
        }
    }

    /// Adds item `#id` to `to`, or says why not.
    fn add(
        &mut self,
        rep: u64,
        context: Context,
        id: u64,
        to: &mut Shape,
    ) -> core::result::Result<(), UnreadKind> {
        let bad = UnreadKind::of;
        let e = self.get(id).map_err(bad)?;
        if body_kind(e.name()).is_some() {
            to.bodies.extend(self.body(rep, context, id).map_err(bad)?);
        } else if e.has("AXIS2_PLACEMENT_3D") {
            to.placements
                .push(self.placement(context, id).map_err(bad)?);
        } else if e.has("CARTESIAN_POINT") {
            to.points.push(
                self.reader(context)
                    .and_then(|r| r.point(id))
                    .map_err(bad)?,
            );
        } else if e.has("DIRECTION") {
            to.directions.push(
                self.reader(context)
                    .and_then(|r| r.direction(id))
                    .map_err(bad)?,
            );
        } else if e.has("MEASURE_REPRESENTATION_ITEM") {
            let (length, angle) = (length(self.ex, e), angle(self.ex, e));
            if matches!(length, Some(Err(_))) || matches!(angle, Some(Err(_))) {
                return Err(UnreadKind::Unit);
            }
            to.length = to.length.or_else(|| length?.ok());
            to.angle = to.angle.or_else(|| angle?.ok());
        } else if is_surface(e) {
            to.surfaces
                .push((id, self.surface(context, id).map_err(bad)?));
        } else if is_curve(e) {
            to.curves.push(self.outline(context, id).map_err(bad)?);
        } else {
            return Err(UnreadKind::Item(e.name().to_owned()));
        }
        Ok(())
    }
}

/// The units and uncertainty of `context`, in the sizes its units state. [`units::resolve`]
/// takes a unit of no stated size for its base and one whose factor it does not read for
/// missing, which the caller's assumption then fills: here the first is no unit, and the second
/// is the file's own.
fn resolved(ex: &Exchange, context: Context, assume: Option<Units>) -> Option<Resolved> {
    let [length, angle] = match context {
        Some(c) => sizes(ex, c).ok()?,
        None => [None; 2],
    };
    let own = Units {
        len: length.or_else(|| assume.map(|a| a.len)).unwrap_or(f64::NAN),
        ang: angle.or_else(|| assume.map(|a| a.ang)).unwrap_or(f64::NAN),
    };
    if !units::assumable(own) {
        return None;
    }
    let mut r = units::resolve(ex, context, Some(own)).ok()?;
    r.units = own;
    r.assumed.length = length.is_none();
    r.assumed.angle = angle.is_none();
    Some(r)
}

/// How many links one read may still follow ([`super::MAX_LINKS`]).
pub(super) struct Links(pub usize);

impl Links {
    /// Takes one; false where none is left.
    pub fn one(&mut self) -> bool {
        let left = self.0 > 0;
        self.0 = self.0.saturating_sub(1);
        left
    }
}

/// What was not read, each entity said once for each kind.
#[derive(Default)]
pub(super) struct Unsaid {
    pub unread: Vec<Unread>,
    said: BTreeSet<(u64, &'static str)>,
}

impl Unsaid {
    pub fn say(&mut self, entity: u64, what: UnreadKind) {
        if self.said.insert((entity, what.name())) {
            self.unread.push(Unread { entity, what });
        }
    }
}

/// The composite curves whose segments are read.
const COMPOSITES: [&str; 4] = [
    "COMPOSITE_CURVE",
    "COMPOSITE_CURVE_ON_SURFACE",
    "BOUNDARY_CURVE",
    "OUTER_BOUNDARY_CURVE",
];

fn is_surface(e: &Instance) -> bool {
    e.records().iter().any(|r| {
        let n = r.name.as_str();
        n == "PLANE"
            || n.ends_with("SURFACE")
            || n.starts_with("SURFACE_OF")
            || n.starts_with("B_SPLINE_SURFACE")
    })
}

fn is_curve(e: &Instance) -> bool {
    e.records().iter().any(|r| {
        let n = r.name.as_str();
        n.contains("CURVE")
            || matches!(
                n,
                "LINE" | "CIRCLE" | "ELLIPSE" | "HYPERBOLA" | "PARABOLA" | "POLYLINE"
            )
    })
}

/// The kind an aspect's name says, and whether it is a manufacturing shape.
fn shape_kind(name: &str) -> (ShapeKind, bool) {
    let name = plain(name);
    let (name, manufacturing) = match name.strip_prefix("manufacturing ") {
        Some(rest) => (rest, true),
        None => (name.as_str(), false),
    };
    let kind = match name {
        "laid ply shape" => ShapeKind::Laid,
        "flat pattern ply shape" => ShapeKind::FlatPattern,
        "basis surface" | "face surface" => ShapeKind::BasisSurface,
        "outer edge" | "outer bound" | "defining boundary" => ShapeKind::OuterEdge,
        "cutouts" | "cutout" | "inner bounds" | "innerbounds" => ShapeKind::Cutouts,
        "base surface" => ShapeKind::BaseSurface,
        "resulting surface" => ShapeKind::ResultingSurface,
        n if n.ends_with("surface ply shape") => ShapeKind::OnSurface,
        n if n.ends_with("view ply shape") => ShapeKind::OnView,
        _ => ShapeKind::Other,
    };
    (kind, manufacturing)
}

/// The placements and curves read from complex instances, each with the supertype whose attributes
/// come before its own.
pub(crate) const CARRIERS: [(&str, Option<&str>); 10] = [
    ("AXIS2_PLACEMENT_3D", Some("PLACEMENT")),
    ("CIRCLE", Some("CONIC")),
    ("ELLIPSE", Some("CONIC")),
    ("HYPERBOLA", Some("CONIC")),
    ("PARABOLA", Some("CONIC")),
    ("LINE", None),
    ("POLYLINE", None),
    ("TRIMMED_CURVE", None),
    ("SURFACE_CURVE", None),
    ("OFFSET_CURVE_3D", None),
];

/// The placement or curve a complex instance is, as a simple instance: its own attributes after
/// those it inherits.
fn simple(e: &Instance) -> Option<Instance> {
    let name = Param::Str(item_name(e).to_owned());
    for (kind, inherits) in CARRIERS {
        let Some(own) = e.record(kind) else { continue };
        let mut params = vec![name];
        if let Some(from) = inherits {
            params.extend_from_slice(e.record(from)?);
        }
        params.extend_from_slice(own);
        return Some(Instance::simple(kind, params));
    }
    None
}

/// Adds every entity `e` refers to to `to`.
fn refer(e: &Instance, to: &mut Vec<u64>) {
    let mut params: Vec<&Param> = e.records().iter().flat_map(|r| &r.params).collect();
    while let Some(p) = params.pop() {
        match p {
            Param::Ref(id) => to.push(*id),
            Param::List(l) => params.extend(l),
            Param::Typed { value, .. } => params.push(value),
            _ => {}
        }
    }
}
