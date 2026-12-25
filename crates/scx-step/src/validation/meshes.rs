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

use super::assembly::{Placed, rounding};
use super::outcome::{Kind, Value, Why};
use super::sums::{Long, norm};
use super::{Figure, Judged, Limits, corners, counted, diagonal, judged_box, near, scalar};
use crate::products::{LackingShape, ProductTree, World};
use crate::tessellated::{ImportedMesh, MAX_CORNERS, MAX_TRIANGLES, PlacedMesh, TessellatedMesh};

/// The name every tessellated validation property carries.
pub(crate) const NAME: &str = "tessellated validation property";

/// The most triangles, corners and points measured where a part has them through a map (a mapped
/// item, or another length unit): as many as a file has, four times over. Those a part has as
/// they were read are measured once each.
const MAX_MAPPED: usize = 4 * (MAX_TRIANGLES + MAX_CORNERS);

/// What triangles, polylines and points add up to, and how far that may be off by rounding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sizes {
    /// How many triangles there are.
    pub facets: u64,
    /// Their area.
    area: Long,
    /// Their centres weighted by area, not yet divided.
    by_area: [Long; 3],
    /// The squares of the two sides each triangle is measured by, summed: its area's rounding goes
    /// by them, however thin it is.
    sides: f64,
    /// How many segments there are.
    segments: u64,
    /// Their length.
    length: Long,
    /// Their centres weighted by length, not yet divided.
    by_length: [Long; 3],
    /// How many points there are.
    points: u64,
    /// Their sum.
    by_point: [Long; 3],
    /// The box about all.
    hull: Hull3d,
    /// The box about those the file does not hide.
    shown: Hull3d,
    /// How far a point may be from its place in the shape by all of them alike, mm.
    moved: f64,
    /// And by itself, mm.
    each: f64,
    /// How far a side may be off by the turn and scale of all, as a part of its length.
    turn: f64,
}

/// A number and how far it may be off.
type Known = (f64, f64);

#[allow(clippy::cast_precision_loss)] // counts of what was read or is written, far below 2^53
const fn number(n: u64) -> f64 {
    n as f64
}

/// The length of `v`: the plain one where its squares are numbers that say something.
fn length(v: Vec3) -> f64 {
    let plain = v.length();
    if plain > 1e-150 && plain < f64::INFINITY {
        plain
    } else {
        norm(v.to_array())
    }
}

fn add(sums: &mut [Long; 3], v: Vec3) {
    for (sum, x) in sums.iter_mut().zip(v.to_array()) {
        sum.add(x);
    }
}

fn both(mut a: [Long; 3], b: [Long; 3]) -> [Long; 3] {
    for (a, b) in a.iter_mut().zip(b) {
        a.and(b);
    }
    a
}

impl Sizes {
    /// Nothing.
    pub(crate) const NONE: Self = Self {
        facets: 0,
        area: Long::ZERO,
        by_area: [Long::ZERO; 3],
        sides: 0.0,
        segments: 0,
        length: Long::ZERO,
        by_length: [Long::ZERO; 3],
        points: 0,
        by_point: [Long::ZERO; 3],
        hull: Hull3d::EMPTY,
        shown: Hull3d::EMPTY,
        moved: 0.0,
        each: 0.0,
        turn: 0.0,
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
                out.points += 1;
                add(&mut out.by_point, p - Point3::ORIGIN);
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
        let (u, v) = (b - a, c - a);
        let area = length(u.cross(v)) / 2.0;
        let sum = (a - Point3::ORIGIN) + (b - Point3::ORIGIN) + (c - Point3::ORIGIN);
        self.facets += 1;
        self.area.add(area);
        self.sides += u.dot(u) + v.dot(v);
        add(&mut self.by_area, sum * (area / 3.0));
        for p in [a, b, c] {
            self.hull.add(p);
        }
    }

    fn segment(&mut self, ends: [Option<Point3>; 2]) {
        let [Some(a), Some(b)] = ends else {
            return;
        };
        let length = length(b - a);
        self.segments += 1;
        self.length.add(length);
        let sum = (a - Point3::ORIGIN) + (b - Point3::ORIGIN);
        add(&mut self.by_length, sum * (length / 2.0));
        for p in [a, b] {
            self.hull.add(p);
        }
    }

    /// These and `more`.
    pub(crate) fn and(&self, more: &Self) -> Self {
        let sum = |mut a: Long, b: Long| {
            a.and(b);
            a
        };
        Self {
            facets: self.facets.saturating_add(more.facets),
            area: sum(self.area, more.area),
            by_area: both(self.by_area, more.by_area),
            sides: self.sides + more.sides,
            segments: self.segments.saturating_add(more.segments),
            length: sum(self.length, more.length),
            by_length: both(self.by_length, more.by_length),
            points: self.points.saturating_add(more.points),
            by_point: both(self.by_point, more.by_point),
            hull: self.hull.union(more.hull),
            shown: self.shown.union(more.shown),
            moved: self.moved.max(more.moved),
            each: self.each.max(more.each),
            turn: self.turn.max(more.turn),
        }
    }

    /// The area. Eight last places of the sides' squares are more than the differences, the
    /// product and its length take; `turn` counts for each of the two, by half. A corner that is `each` off takes `each` times the two sides,
    /// and all sides together are at most the root of twice their squares and their number.
    pub(crate) fn area(&self) -> Known {
        let sides = (2.0 * self.sides).sqrt() * number(self.facets).sqrt();
        let error = (8.0 * f64::EPSILON + self.turn) * self.sides + self.each * sides;
        (self.area.value(), error)
    }

    /// The length of the curves.
    fn curves(&self) -> Known {
        let length = self.length.value();
        let error =
            (8.0 * f64::EPSILON + self.turn) * length + 2.0 * self.each * number(self.segments);
        (length, error)
    }

    /// The mean of `weighted` by the `weight` it was added up with. What a weight is off moves the
    /// mean by its part of the weight times how large the whole is; the products, their sum and
    /// the division take less than eight last places of the farthest point.
    fn mean(&self, weighted: [Long; 3], (weight, off): Known) -> Option<([f64; 3], f64)> {
        let at = weighted.map(|x| x.value() / weight);
        let hull = self.hull.finish()?;
        let [low, high] = corners(hull);
        let far = norm(low).max(norm(high));
        // Below none of it is known.
        let share = if off < weight {
            off / (weight - off)
        } else {
            f64::INFINITY
        };
        // The rounding is there for each of the three axes. What is lost of a turn counts by how
        // far the point is from the origin, and is in `moved`.
        let error = self.moved + self.each + 16.0 * f64::EPSILON * far;
        // A whole of no size has its centre in it, whatever its parts weigh.
        let size = diagonal(hull);
        let error = error + if size > 0.0 { share * size } else { 0.0 };
        (weight > 0.0).then_some((at, error))
    }

    /// The centre of the area and how far it may be off; `None` for no area.
    pub(crate) fn centre(&self) -> Option<([f64; 3], f64)> {
        self.mean(self.by_area, self.area())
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
            Kind::PointsCentre => self.points > 0,
            _ => self.hull.finish().is_some(),
        }
    }

    /// The file's figure against these.
    fn judged(&self, (kind, stated): Figure, limits: &Limits) -> Judged {
        let number_of =
            |stated: f64, (found, error): Known| certain(scalar(stated, found, limits.mesh), error);
        let point = |stated: [f64; 3], found: Option<([f64; 3], f64)>| {
            let Some((found, error)) = found else {
                return Judged::Skipped(Why::NoSize);
            };
            let size = self.hull.finish().map_or(0.0, diagonal);
            let limit = limits.mesh_point.of(size);
            certain(
                near(Value::Point(stated), Value::Point(found), limit),
                error,
            )
        };
        match (kind, stated) {
            (Kind::Facets, Value::Count(n)) => counted(n, self.facets),
            (Kind::MeshArea, Value::Number(a)) => number_of(a, self.area()),
            (Kind::MeshCentre, Value::Point(c)) => point(c, self.centre()),
            (Kind::Segments, Value::Count(n)) => counted(n, self.segments),
            (Kind::CurveLength, Value::Number(l)) => number_of(l, self.curves()),
            (Kind::CurveCentre, Value::Point(c)) => {
                point(c, self.mean(self.by_length, self.curves()))
            }
            (Kind::PointsCentre, Value::Point(c)) => {
                point(c, self.mean(self.by_point, (number(self.points), 0.0)))
            }
            (Kind::MeshBox, Value::Box(stated)) => match self.shown() {
                Some(found) => {
                    let judged = judged_box(stated, found, limits.mesh_point);
                    certain(judged, self.moved + self.each)
                }
                None => Judged::Skipped(Why::NoSize),
            },
            _ => Judged::Skipped(Why::Unsupported),
        }
    }
}

/// `judged`, unless what was found may be off by `error` and that could turn it.
fn certain(judged: Judged, error: f64) -> Judged {
    let turns = match &judged {
        Judged::Matches(Some(c)) => !error.is_finite() || c.off + error > c.limit,
        // Nothing is within a limit that is no number, however uncertain.
        Judged::Off {
            compared: Some(c), ..
        } => !c.limit.is_nan() && (!error.is_finite() || c.off - error <= c.limit),
        _ => false,
    };
    if turns {
        Judged::Skipped(Why::Uncertain)
    } else {
        judged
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
        let (parent, world) = at.placed().zip(p.world.placed()).ok_or(unread)?;
        let local = parent.inverse().ok_or(unread)? * *world;
        let [origin, axes] = rounding(parent, world).ok_or(unread)?;
        let mesh = m.mesh.as_ref().map_err(|_| unread)?;
        let polylines = mesh.curves.iter().map(|c| c.points.len());
        let points = mesh.points.iter().map(|p| p.points.len());
        let size = mesh.triangles.len() + polylines.sum::<usize>() + points.sum::<usize>();
        self.left = self.left.checked_sub(size).ok_or(Why::TooMany)?;
        let mut sizes = Sizes::of_mesh(mesh, m.invisible, |p| local.apply(p));
        let far = |b: Extent3d| {
            let [low, high] = corners(b);
            norm(low).max(norm(high))
        };
        // How far out the points are, before the map and after it.
        let read = self.own(p.mesh)?.hull.finish().map_or(0.0, far);
        let moved = sizes.hull.finish().map_or(0.0, far);
        sizes.moved = origin + axes * read;
        let scale = |map: &Affine| {
            norm([map.x_axis(), map.y_axis(), map.z_axis()].map(|a| norm(a.to_array())))
        };
        sizes.turn = axes * scale(&local.inverse().ok_or(unread)?);
        sizes.each = 8.0 * f64::EPSILON * (scale(&local) * read + moved);
        Ok(sizes)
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
pub(super) fn judged(stated: Figure, found: &Result<Sizes, Why>, limits: &Limits) -> Judged {
    match found {
        Ok(found) => found.judged(stated, limits),
        Err(why) => Judged::Skipped(*why),
    }
}
