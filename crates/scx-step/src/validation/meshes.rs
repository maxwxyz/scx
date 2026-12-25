// Written for solidcorex. Apache-2.0.
//! What a file states of its tessellated shapes, against the meshes read from them (the CAx-IF
//! practice for 3D tessellated geometry 1.1, section 8).
//!
//! A `tessellated validation property` is of a part (its `PRODUCT_DEFINITION_SHAPE`) or of a
//! `SHAPE_ASPECT` that names some of its tessellated items. It has a value in an item of these
//! names, one or several in a representation:
//! - of triangles: `number of facets` (an `INTEGER_REPRESENTATION_ITEM`), `tessellated surface
//!   area`, `tessellated surface centre point`;
//! - of polylines: `number of segments`, `tessellated curve length`, `tessellated curve centre
//!   point`;
//! - of points: `tessellated point set centre point`;
//! - of all of these: two `bounding box corner point`s.
//!
//! The area and the length are sums over the triangles and segments, and the centres the means
//! of theirs by area and by length. Triangles with no area and segments with no length count as
//! found (sections 8.4.1.1 and 8.4.2.1), and the reader keeps them.
//!
//! A part's values are of its main shape. Where that has nothing a value could be of, they are of
//! the one alternative shape that has.
//!
//! A total is compared only where all of a shape is there: not where a mesh of it did not read, a
//! mapped item was left out of it ([`ProductTree::lacking`]) or a limit ended the walk
//! ([`ProductTree::meshes_cut`]), as the rest could agree with the file by chance.

use std::collections::BTreeMap;

use scx_num::extent3d::{Extent3d, Hull3d};
use scx_num::math::Affine;
use scx_num::vector3d::{Point3, Vec3};

use super::assembly::Placed;
use super::outcome::{Kind, Value, Why};
use super::{Figure, Judged, Limits, centre, counted, diagonal, judged_box, scalar};
use crate::products::{LackingShape, ProductTree, World};
use crate::tessellated::{ImportedMesh, MAX_CORNERS, MAX_TRIANGLES, PlacedMesh, TessellatedMesh};

/// The name every tessellated validation property carries.
pub(crate) const NAME: &str = "tessellated validation property";

/// The most triangles, corners and points measured where a part has them through a map (a mapped
/// item, or another length unit): as many as a file has, four times over. Those a part has as
/// they were read are measured once each.
const MAX_MAPPED: usize = 4 * (MAX_TRIANGLES + MAX_CORNERS);

/// What triangles, polylines and points add up to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sizes {
    /// How many triangles there are.
    pub facets: u64,
    /// Their area.
    pub area: f64,
    /// Their centres weighted by area, not yet divided.
    by_area: Vec3,
    /// How many segments there are.
    segments: u64,
    /// Their length.
    length: f64,
    /// Their centres weighted by length, not yet divided.
    by_length: Vec3,
    /// How many points there are.
    points: f64,
    /// Their sum.
    by_point: Vec3,
    /// The box about all.
    hull: Hull3d,
    /// The box about those the file does not hide.
    shown: Hull3d,
}

impl Sizes {
    /// Nothing.
    pub(crate) const NONE: Self = Self {
        facets: 0,
        area: 0.0,
        by_area: Vec3::ZERO,
        segments: 0,
        length: 0.0,
        by_length: Vec3::ZERO,
        points: 0.0,
        by_point: Vec3::ZERO,
        hull: Hull3d::EMPTY,
        shown: Hull3d::EMPTY,
    };

    /// Those of `triangles` on `positions`.
    pub(crate) fn of_triangles<'t>(
        positions: &[Point3],
        triangles: impl IntoIterator<Item = &'t [u32; 3]>,
    ) -> Self {
        let mut out = Self::NONE;
        for t in triangles {
            out.triangle(t.map(|i| positions.get(i as usize).copied()));
        }
        out.shown = out.hull;
        out
    }

    /// Those of `mesh`, its points moved by `map`; `hidden`: the file hides it.
    fn of_mesh(mesh: &TessellatedMesh, hidden: bool, map: impl Fn(Point3) -> Point3) -> Self {
        let at = |i: u32| mesh.positions.get(i as usize).map(|p| map(*p));
        let mut out = Self::NONE;
        for t in &mesh.triangles {
            out.triangle(t.map(at));
        }
        for c in &mesh.curves {
            for ends in c.points.windows(2) {
                if let &[a, b] = ends {
                    out.segment([at(a), at(b)]);
                }
            }
        }
        for p in mesh.points.iter().flat_map(|p| &p.points) {
            if let Some(p) = at(*p) {
                out.points += 1.0;
                out.by_point += p - Point3::ORIGIN;
                out.hull.add(p);
            }
        }
        if !hidden {
            out.shown = out.hull;
        }
        out
    }

    fn triangle(&mut self, corners: [Option<Point3>; 3]) {
        // A mesh names only points it has, so none is passed over.
        let [Some(a), Some(b), Some(c)] = corners else {
            return;
        };
        let area = (b - a).cross(c - a).length() / 2.0;
        let sum = (a - Point3::ORIGIN) + (b - Point3::ORIGIN) + (c - Point3::ORIGIN);
        self.facets += 1;
        self.area += area;
        self.by_area += sum * (area / 3.0);
        for p in [a, b, c] {
            self.hull.add(p);
        }
    }

    fn segment(&mut self, ends: [Option<Point3>; 2]) {
        let [Some(a), Some(b)] = ends else {
            return;
        };
        let length = (b - a).length();
        self.segments += 1;
        self.length += length;
        self.by_length += ((a - Point3::ORIGIN) + (b - Point3::ORIGIN)) * (length / 2.0);
        for p in [a, b] {
            self.hull.add(p);
        }
    }

    /// These and `more`.
    pub(crate) fn and(&self, more: &Self) -> Self {
        Self {
            facets: self.facets.saturating_add(more.facets),
            area: self.area + more.area,
            by_area: self.by_area + more.by_area,
            segments: self.segments.saturating_add(more.segments),
            length: self.length + more.length,
            by_length: self.by_length + more.by_length,
            points: self.points + more.points,
            by_point: self.by_point + more.by_point,
            hull: self.hull.union(more.hull),
            shown: self.shown.union(more.shown),
        }
    }

    /// The centre of the area; `None` for no area.
    pub(crate) fn centre(&self) -> Option<[f64; 3]> {
        (self.area > 0.0).then(|| (self.by_area * (1.0 / self.area)).to_array())
    }

    /// The box about what the file does not hide.
    pub(crate) fn shown(&self) -> Option<Extent3d> {
        self.shown.finish()
    }

    /// Whether there is something a value of `kind` could be of.
    fn has(&self, kind: Kind) -> bool {
        match kind {
            Kind::Facets | Kind::MeshArea | Kind::MeshCentre => self.facets > 0,
            Kind::Segments | Kind::CurveLength | Kind::CurveCentre => self.segments > 0,
            Kind::PointsCentre => self.points > 0.0,
            // A box is about what the file does not hide.
            _ => self.shown().is_some(),
        }
    }

    /// The file's figure against these.
    fn judged(&self, (kind, stated): Figure, limits: &Limits) -> Judged {
        let number = |stated: f64, found: f64| {
            if found.is_finite() {
                scalar(stated, found, limits.mesh)
            } else {
                Judged::Skipped(Why::NoSize)
            }
        };
        let point = |stated: [f64; 3], weighted: Vec3, w: f64| {
            let size = self.hull.finish().map_or(0.0, diagonal);
            centre(stated, weighted.to_array(), w, size, limits.mesh_point)
        };
        match (kind, stated) {
            (Kind::Facets, Value::Count(n)) => counted(n, self.facets),
            (Kind::MeshArea, Value::Number(a)) => number(a, self.area),
            (Kind::MeshCentre, Value::Point(c)) => point(c, self.by_area, self.area),
            (Kind::Segments, Value::Count(n)) => counted(n, self.segments),
            (Kind::CurveLength, Value::Number(l)) => number(l, self.length),
            (Kind::CurveCentre, Value::Point(c)) => point(c, self.by_length, self.length),
            (Kind::PointsCentre, Value::Point(c)) => point(c, self.by_point, self.points),
            (Kind::MeshBox, Value::Box(stated)) => match self.shown() {
                Some(found) => judged_box(stated, found, limits.mesh_point),
                None => Judged::Skipped(Why::NoSize),
            },
            _ => Judged::Skipped(Why::Unsupported),
        }
    }
}

/// What the meshes of a part's shapes add up to.
struct Shapes {
    main: Result<Sizes, Why>,
    /// Those of each alternative that has one.
    alternatives: Vec<Result<Sizes, Why>>,
}

impl Shapes {
    /// The sizes a value of `kind` is of.
    fn sizes(&self, kind: Kind) -> Result<Sizes, Why> {
        // One that could not be measured may have something the value is of.
        let has = |s: &Result<Sizes, Why>| s.as_ref().map_or(true, |s| s.has(kind));
        if has(&self.main) {
            return self.main;
        }
        let mut others = self.alternatives.iter().filter(|s| has(s));
        match (others.next(), others.next()) {
            (None, _) => Ok(Sizes::NONE),
            (Some(one), None) => *one,
            (Some(_), Some(_)) => Err(Why::Alternatives),
        }
    }
}

/// The meshes a caller read, by what a file states values of.
pub(super) struct Meshes<'a> {
    read: BTreeMap<u64, &'a ImportedMesh>,
    /// Those of each instance.
    placed: BTreeMap<usize, Vec<&'a PlacedMesh>>,
    /// The shapes of each instance that the tree lacks something of.
    lacking: BTreeMap<usize, Vec<&'a LackingShape>>,
    /// What each mesh asked for adds up to, as it was read.
    own: BTreeMap<u64, Result<Sizes, Why>>,
    /// What those of each part asked for do.
    parts: BTreeMap<u64, Shapes>,
    /// What is left of [`MAX_MAPPED`].
    left: usize,
}

impl<'a> Meshes<'a> {
    pub(super) fn new(meshes: &'a [ImportedMesh], tree: Option<&'a ProductTree>) -> Self {
        let mut placed: BTreeMap<usize, Vec<&PlacedMesh>> = BTreeMap::new();
        for p in tree.into_iter().flat_map(|tree| &tree.meshes) {
            placed.entry(p.instance).or_default().push(p);
        }
        let mut lacking: BTreeMap<usize, Vec<&LackingShape>> = BTreeMap::new();
        for shape in tree.into_iter().flat_map(|tree| &tree.lacking) {
            lacking.entry(shape.instance).or_default().push(shape);
        }
        Self {
            read: meshes.iter().map(|m| (m.entity, m)).collect(),
            placed,
            lacking,
            own: BTreeMap::new(),
            parts: BTreeMap::new(),
            left: MAX_MAPPED,
        }
    }

    /// What mesh `#item` adds up to as it was read.
    fn own(&mut self, item: u64) -> Result<Sizes, Why> {
        let mesh = self.read.get(&item);
        *self.own.entry(item).or_insert_with(|| {
            let m = mesh.ok_or(Why::Mesh { item })?;
            let mesh = m.mesh.as_ref().map_err(|_| Why::Mesh { item })?;
            Ok(Sizes::of_mesh(mesh, m.invisible, |p| p))
        })
    }

    /// What the meshes `items` add up to as they were read.
    pub(super) fn named(&mut self, items: impl IntoIterator<Item = u64>) -> Result<Sizes, Why> {
        items
            .into_iter()
            .try_fold(Sizes::NONE, |sum, item| Ok(sum.and(&self.own(item)?)))
    }

    /// What the placed mesh `p` adds up to in the frame of its instance, which is at `at`.
    fn moved(&mut self, p: &PlacedMesh, at: &World) -> Result<Sizes, Why> {
        let unread = Why::Mesh { item: p.mesh };
        let m = *self.read.get(&p.mesh).ok_or(unread)?;
        // An instance with no place gives none to what is in it, whatever maps it there: only what
        // its own representation lists, in the units it was read in, is known to be as it was read.
        let own = p.mapped_by.is_empty() && p.representation == m.representation;
        if own || (at.placed().is_some() && p.world == *at) {
            return self.own(p.mesh);
        }
        let local = at
            .placed()
            .and_then(Affine::inverse)
            .zip(p.world.placed())
            .map(|(back, world)| back * *world)
            .ok_or(unread)?;
        let mesh = m.mesh.as_ref().map_err(|_| unread)?;
        let corners = mesh.curves.iter().map(|c| c.points.len());
        let points = mesh.points.iter().map(|p| p.points.len());
        let size = mesh.triangles.len() + corners.sum::<usize>() + points.sum::<usize>();
        self.left = self.left.checked_sub(size).ok_or(Why::TooMany)?;
        Ok(Sizes::of_mesh(mesh, m.invisible, |p| local.apply(p)))
    }

    /// Whether a triangle of the part of definition `#definition` was read: its file states their
    /// values then, also where another of its meshes did not read.
    pub(super) fn has_facets(&self, placed: &Placed<'a>, definition: u64) -> bool {
        let Some((instance, false)) = placed.part(definition) else {
            return false;
        };
        let mut meshes = self.placed.get(&instance).into_iter().flatten();
        meshes.any(|p| {
            let read = self.read.get(&p.mesh).map(|m| m.mesh.as_ref());
            matches!(read, Some(Ok(mesh)) if !mesh.triangles.is_empty())
        })
    }

    /// What the tessellated shapes of definition `#definition` add up to, those a value of
    /// `kind` is of.
    pub(super) fn part(
        &mut self,
        placed: &Placed<'a>,
        definition: u64,
        kind: Kind,
    ) -> Result<Sizes, Why> {
        let (instance, assembly) = placed.part(definition).ok_or(Why::NotRead)?;
        if assembly {
            return Err(Why::Assembly);
        }
        if let Some(shapes) = self.parts.get(&definition) {
            return shapes.sizes(kind);
        }
        let tree = placed.tree();
        let at = tree.instances.get(instance).ok_or(Why::NotRead)?.world;
        if tree.meshes_cut.is_some_and(|first| instance >= first) {
            return Err(Why::TooMany);
        }
        let mut main = Ok(Sizes::NONE);
        // By the representation that is the alternative: one can have several.
        let mut alternatives: BTreeMap<u64, Result<Sizes, Why>> = BTreeMap::new();
        for shape in self.lacking.get(&instance).into_iter().flatten() {
            // The others alone would be a total of less than the file has.
            let lacks = Err(Why::Mesh { item: shape.item });
            match shape.alternative {
                Some(root) => {
                    alternatives.insert(root, lacks);
                }
                None => main = lacks,
            }
        }
        for p in self.placed.get(&instance).cloned().unwrap_or_default() {
            let shape = tree.shapes.get(p.shape).filter(|s| s.alternative);
            let sum = match shape {
                Some(s) => alternatives.entry(s.root).or_insert(Ok(Sizes::NONE)),
                None => &mut main,
            };
            if let Ok(before) = *sum {
                *sum = self.moved(p, &at).map(|one| before.and(&one));
            }
        }
        let shapes = Shapes {
            main,
            alternatives: alternatives.into_values().collect(),
        };
        let sizes = shapes.sizes(kind);
        self.parts.insert(definition, shapes);
        sizes
    }
}

/// The file's figure against what the meshes it is of add up to.
pub(super) fn judged(stated: Figure, found: Result<Sizes, Why>, limits: &Limits) -> Judged {
    match found {
        Ok(found) => found.judged(stated, limits),
        Err(why) => Judged::Skipped(why),
    }
}
