// Written for solidcorex. Apache-2.0.
//! The triangles of tessellated faces, surface sets, shells and solids, read within one budget
//! for the whole file.
//!
//! A face's triangles index couples of a point and a normal (`1..=pnmax`); `pnindex` gives
//! each couple's point, and with an empty one couple `i` is point `i`. Triangles are written
//! one by one (`TRIANGULATED_FACE`, `TRIANGULATED_SURFACE_SET`) or as strips and fans
//! (`COMPLEX_TRIANGULATED_FACE`, `COMPLEX_TRIANGULATED_SURFACE_SET`). Of a strip `p1, p2, p3, ...` triangle `j` is `pj, pj+1, pj+2`
//! for an odd `j` and `pj, pj+2, pj+1` for an even one, of a fan `p1, pj+1, pj+2`, so all of
//! one strip or fan face one way.
//!
//! An item is read in two steps. The first checks every list and index of each of its faces
//! and counts its triangles, and takes no memory for them; a face many items list is checked
//! once. The second runs only where the count is within what the file's budget still has.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use scx_num::hash::FixedState;
use scx_num::vector3d::{Point3, Vec3};
use scx_p21::{Exchange, Instance, Param};

use super::item::{MeshKind, name_of};
use super::soup::{GivenNormals, TessellatedFace, TessellatedMesh};
use super::{
    Counted, MAX_COORDINATE, MAX_TRIANGLES, MAX_VERTICES, Malformed, TessellatedError, count,
    index, unsupported,
};
use crate::presentation::Style;

type Result<T> = core::result::Result<T, TessellatedError>;

/// Reads the tessellated items of one file, within one budget of points and triangles.
pub(super) struct Reader<'a> {
    ex: &'a Exchange,
    /// The points the budget still has: each `COORDINATES_LIST` is read, and charged, once in
    /// each unit it is used in.
    points: usize,
    /// The triangles the budget still has: each item is charged its own.
    triangles: usize,
    /// The lists read, by entity and the bits of the millimetres per file unit.
    lists: BTreeMap<(u64, u64), Result<Vec<Point3>>>,
    /// The faces checked.
    faces: BTreeMap<u64, Result<Checked>>,
    /// The look of each styled entity.
    styles: BTreeMap<u64, Arc<Style>>,
}

/// A face (or surface set) whose lists and indices are checked.
#[derive(Clone)]
struct Checked {
    name: Arc<str>,
    /// Its `COORDINATES_LIST`.
    list: u64,
    triangles: usize,
}

/// A face (or surface set) as the file writes it: its counts agree, its lists are not read.
pub(crate) struct Written<'a> {
    /// The `COORDINATES_LIST` and how many points it has.
    pub(crate) list: u64,
    listed: usize,
    /// How many couples of a point and a normal the triangles index (`pnmax`).
    pub(crate) couples: usize,
    normals: &'a [Param],
    link: Option<u64>,
    /// `pnindex`.
    points: &'a [Param],
    pub(crate) facets: Facets<'a>,
}

/// How a face's triangles are written.
pub(crate) enum Facets<'a> {
    Triangles(&'a [Param]),
    Strips {
        strips: &'a [Param],
        fans: &'a [Param],
    },
}

impl Facets<'_> {
    /// How many entries its lists have: triangles, or strips and fans.
    pub(crate) fn runs(&self) -> usize {
        match self {
            Self::Triangles(list) => list.len(),
            Self::Strips { strips, fans } => strips.len() + fans.len(),
        }
    }

    /// How many triangles it has, by the lengths of its lists alone: one or more for each run;
    /// `None` where a run is none.
    pub(crate) fn count(&self) -> Option<usize> {
        match self {
            Self::Triangles(list) => Some(list.len()),
            Self::Strips { strips, fans } => strips
                .iter()
                .chain(*fans)
                .map(|run| run.as_list()?.len().checked_sub(2).filter(|n| *n > 0))
                .sum(),
        }
    }

    /// Calls `f` with the couples (0-based, below `couples`) of each triangle, in order.
    pub(crate) fn each(
        &self,
        couples: usize,
        mut f: impl FnMut([usize; 3]),
    ) -> core::result::Result<(), Malformed> {
        let at = |q: &Param| index(q, couples).ok_or(Malformed::Index);
        let run = |q| {
            Param::as_list(q)
                .filter(|run| run.len() >= 3)
                .ok_or(Malformed::Strip)
        };
        match self {
            Self::Triangles(list) => {
                for triangle in *list {
                    let Some([a, b, c]) = triangle.as_list() else {
                        return Err(Malformed::Triangle);
                    };
                    f([at(a)?, at(b)?, at(c)?]);
                }
            }
            Self::Strips { strips, fans } => {
                for strip in *strips {
                    for (j, corners) in run(strip)?.windows(3).enumerate() {
                        let [a, b, c] = corners else { continue };
                        let [a, b, c] = [at(a)?, at(b)?, at(c)?];
                        f(if j % 2 == 0 { [a, b, c] } else { [a, c, b] });
                    }
                }
                for fan in *fans {
                    let [hub, rim @ ..] = run(fan)? else {
                        continue;
                    };
                    let hub = at(hub)?;
                    for corners in rim.windows(2) {
                        let [b, c] = corners else { continue };
                        f([hub, at(b)?, at(c)?]);
                    }
                }
            }
        }
        Ok(())
    }
}

/// The points of `COORDINATES_LIST` `id`, as many as it says.
pub(crate) fn coordinates(ex: &Exchange, id: u64) -> Option<Result<&[Param]>> {
    let e = ex
        .get(id)
        .filter(|c| !c.is_complex() && c.name() == "COORDINATES_LIST")?;
    let bad = |what| TessellatedError::Malformed { entity: id, what };
    let p = e.params();
    let stated = count(p.get(1), MAX_VERTICES).ok_or_else(|| bad(Malformed::Count));
    Some(stated.and_then(|stated| {
        let points = p
            .get(2)
            .and_then(Param::as_list)
            .ok_or_else(|| bad(Malformed::List))?;
        if points.len() == stated {
            Ok(points)
        } else {
            Err(bad(Malformed::PointCount))
        }
    }))
}

impl<'a> Written<'a> {
    /// Face or surface set `id`, its counts checked against each other.
    pub(crate) fn of(ex: &'a Exchange, id: u64, e: &'a Instance) -> Result<Self> {
        // Where the attributes after the normals start: a face has its geometric link there.
        let (linked, in_strips) = match e.name() {
            _ if e.is_complex() => return Err(unsupported(id, e)),
            "TRIANGULATED_SURFACE_SET" => (false, false),
            "TRIANGULATED_FACE" => (true, false),
            "COMPLEX_TRIANGULATED_FACE" => (true, true),
            "COMPLEX_TRIANGULATED_SURFACE_SET" => (false, true),
            _ => return Err(unsupported(id, e)),
        };
        let p = e.params();
        let rest = if linked { 5 } else { 4 };
        let link = linked.then(|| p.get(4)?.as_ref_id()).flatten();
        let own = p.get(rest..).unwrap_or(&[]);
        Self::from(ex, id, p.get(1..).unwrap_or(&[]), own, in_strips, link)
    }

    /// Surface set `id`, which may be a complex instance with the placement of a
    /// `REPOSITIONED_TESSELLATED_ITEM`: that is the caller's to apply.
    pub(crate) fn of_set(ex: &'a Exchange, id: u64, e: &'a Instance) -> Result<Self> {
        if !e.is_complex() {
            return Self::of(ex, id, e);
        }
        let set = e.record("TESSELLATED_SURFACE_SET").unwrap_or(&[]);
        if let Some(own) = e.record("COMPLEX_TRIANGULATED_SURFACE_SET") {
            Self::from(ex, id, set, own, true, None)
        } else if let Some(own) = e.record("TRIANGULATED_SURFACE_SET") {
            Self::from(ex, id, set, own, false, None)
        } else {
            Err(unsupported(id, e))
        }
    }

    /// From the attributes of the set (points, `pnmax`, normals) and those of its own type
    /// (`pnindex`, then the triangles, or the strips and the fans).
    fn from(
        ex: &'a Exchange,
        id: u64,
        set: &'a [Param],
        own: &'a [Param],
        in_strips: bool,
        link: Option<u64>,
    ) -> Result<Self> {
        let bad = |what| TessellatedError::Malformed { entity: id, what };
        let list = set
            .first()
            .and_then(Param::as_ref_id)
            .ok_or_else(|| bad(Malformed::Coordinates))?;
        let listed = coordinates(ex, list)
            .ok_or_else(|| bad(Malformed::Coordinates))??
            .len();
        let couples = count(set.get(1), MAX_VERTICES).ok_or_else(|| bad(Malformed::Count))?;
        let list_at = |p: &'a [Param], i: usize| {
            p.get(i)
                .and_then(Param::as_list)
                .ok_or_else(|| bad(Malformed::List))
        };
        let normals = list_at(set, 2)?;
        if !normals.is_empty() && normals.len() != 1 && normals.len() != couples {
            return Err(bad(Malformed::NormalCount));
        }
        let points = list_at(own, 0)?;
        if (points.is_empty() && couples != listed)
            || (!points.is_empty() && points.len() != couples)
        {
            return Err(bad(Malformed::IndexCount));
        }
        let facets = if in_strips {
            Facets::Strips {
                strips: list_at(own, 1)?,
                fans: list_at(own, 2)?,
            }
        } else {
            Facets::Triangles(list_at(own, 1)?)
        };
        Ok(Self {
            list,
            listed,
            couples,
            normals,
            link,
            points,
            facets,
        })
    }

    /// The point of couple `i`, 0-based in the coordinates list.
    pub(crate) fn point(&self, i: usize) -> Option<usize> {
        if self.points.is_empty() {
            (i < self.listed).then_some(i)
        } else {
            index(self.points.get(i)?, self.listed)
        }
    }

    /// The unit normal the file gives couple `i`; `None` where it gives none, or one with no
    /// direction.
    fn normal(&self, i: usize) -> Option<Vec3> {
        let given = match self.normals {
            [one] => one,
            each => each.get(i)?,
        };
        let [x, y, z] = given.as_list()? else {
            return None;
        };
        Some(*Vec3::new(x.as_f64()?, y.as_f64()?, z.as_f64()?).normalized()?)
    }

    /// Checks every index, and counts the triangles.
    fn check(&self, id: u64, e: &Instance) -> Result<Checked> {
        let bad = |what| TessellatedError::Malformed { entity: id, what };
        if !(0..self.points.len()).all(|i| self.point(i).is_some()) {
            return Err(bad(Malformed::Index));
        }
        let mut triangles = 0_usize;
        self.facets
            .each(self.couples, |_| triangles += 1)
            .map_err(bad)?;
        if triangles == 0 {
            return Err(bad(Malformed::TriangleCount));
        }
        Ok(Checked {
            name: name_of(e).into(),
            list: self.list,
            triangles,
        })
    }
}

impl<'a> Reader<'a> {
    /// A reader of `ex` with the whole budget ([`MAX_VERTICES`], [`MAX_TRIANGLES`]), giving
    /// each face its look from `styles`.
    pub(super) fn new(ex: &'a Exchange, styles: BTreeMap<u64, Arc<Style>>) -> Self {
        Self {
            ex,
            points: MAX_VERTICES,
            triangles: MAX_TRIANGLES,
            lists: BTreeMap::new(),
            faces: BTreeMap::new(),
            styles,
        }
    }

    /// The look of the first of `entities` that has one.
    pub(super) fn style(&self, entities: &[Option<u64>]) -> Option<Arc<Style>> {
        entities
            .iter()
            .flatten()
            .find_map(|e| self.styles.get(e))
            .cloned()
    }

    /// Item `id`'s triangles, its coordinates scaled by `mm` (millimetres per file unit), not
    /// welded yet ([`TessellatedMesh::closed`] says empty).
    pub(super) fn read(&mut self, id: u64, mm: f64) -> Result<TessellatedMesh> {
        let faces = self.faces_of(id)?;
        let mut checked = Vec::with_capacity(faces.len());
        let mut total = 0_usize;
        for face in faces {
            let c = self.checked(face)?;
            total = total.saturating_add(c.triangles);
            checked.push((face, c));
        }
        if total == 0 {
            return Err(TessellatedError::Malformed {
                entity: id,
                what: Malformed::TriangleCount,
            });
        }
        if total > self.triangles {
            return Err(TessellatedError::TooMany {
                entity: id,
                what: Counted::Triangles,
                count: total,
                left: self.triangles,
            });
        }
        for (_, c) in &checked {
            self.load(c.list, mm)?;
        }
        self.triangles -= total;
        let mut mesh = TessellatedMesh::with_capacity(total, checked.len());
        let mut used = HashMap::default();
        for (face, c) in checked {
            self.fill(face, c, mm, &mut used, &mut mesh)?;
        }
        Ok(mesh)
    }

    /// The faces of item `id`: those a solid or shell lists, each once (its items are a set),
    /// or the item itself. A solid's edges and vertices have no triangles.
    fn faces_of(&self, id: u64) -> Result<Vec<u64>> {
        let bad = |what| TessellatedError::Malformed { entity: id, what };
        let e = self.ex.get(id).ok_or_else(|| bad(Malformed::Item))?;
        if !matches!(MeshKind::of(e), MeshKind::Solid | MeshKind::Shell) {
            return Ok(vec![id]);
        }
        if e.is_complex() {
            return Err(unsupported(id, e));
        }
        let items = e
            .params()
            .get(1)
            .and_then(Param::as_list)
            .ok_or_else(|| bad(Malformed::List))?;
        let mut seen = BTreeSet::new();
        let mut faces = Vec::new();
        for item in items {
            let item = item.as_ref_id().ok_or_else(|| bad(Malformed::Item))?;
            let e = self.ex.get(item).ok_or_else(|| bad(Malformed::Item))?;
            let edge_or_vertex = !e.is_complex()
                && matches!(
                    e.name(),
                    "TESSELLATED_EDGE"
                        | "TESSELLATED_CONNECTING_EDGE"
                        | "CUBIC_BEZIER_TESSELLATED_EDGE"
                        | "CUBIC_TESSELLATED_CONNECTING_EDGE"
                        | "TESSELLATED_VERTEX"
                );
            if !edge_or_vertex && seen.insert(item) {
                faces.push(item);
            }
        }
        Ok(faces)
    }

    /// Face `id`, checked once.
    fn checked(&mut self, id: u64) -> Result<Checked> {
        if let Some(known) = self.faces.get(&id) {
            return known.clone();
        }
        let made = self
            .ex
            .get(id)
            .ok_or(TessellatedError::Malformed {
                entity: id,
                what: Malformed::Item,
            })
            .and_then(|e| Written::of(self.ex, id, e)?.check(id, e));
        self.faces.insert(id, made.clone());
        made
    }

    /// Reads `COORDINATES_LIST` `id` at `mm` millimetres per unit into [`Reader::lists`],
    /// once; its points are charged before they are read.
    fn load(&mut self, id: u64, mm: f64) -> Result<()> {
        let key = (id, mm.to_bits());
        if let Some(known) = self.lists.get(&key) {
            return known.as_ref().map(|_| ()).map_err(Clone::clone);
        }
        let bad = |what| TessellatedError::Malformed { entity: id, what };
        let points = coordinates(self.ex, id).ok_or_else(|| bad(Malformed::Coordinates))??;
        if points.len() > self.points {
            return Err(TessellatedError::TooMany {
                entity: id,
                what: Counted::Points,
                count: points.len(),
                left: self.points,
            });
        }
        self.points -= points.len();
        let read: Option<Vec<Point3>> = points.iter().map(|p| point(p, mm)).collect();
        let read = read.ok_or_else(|| bad(Malformed::Coordinate));
        let said = read.as_ref().map(|_| ()).map_err(Clone::clone);
        self.lists.insert(key, read);
        said
    }

    /// Adds the triangles of face `id` to `mesh`; `used` has the points it has already, by
    /// list and place in it.
    fn fill(
        &self,
        id: u64,
        checked: Checked,
        mm: f64,
        used: &mut HashMap<(u64, usize), u32, FixedState>,
        mesh: &mut TessellatedMesh,
    ) -> Result<()> {
        let bad = |what| TessellatedError::Malformed { entity: id, what };
        let e = self.ex.get(id).ok_or_else(|| bad(Malformed::Item))?;
        let written = Written::of(self.ex, id, e)?;
        let Some(Ok(points)) = self.lists.get(&(checked.list, mm.to_bits())) else {
            return Err(bad(Malformed::Coordinates));
        };
        // Within `u32`: at most `MAX_VERTICES` points and `MAX_TRIANGLES` faces.
        let face = mesh.faces.len() as u32;
        let first = mesh.triangles.len();
        let mut lost = false;
        written
            .facets
            .each(written.couples, |couples| {
                let at = couples.map(|i| {
                    let place = written.point(i)?;
                    Some((place, *points.get(place)?))
                });
                let [Some(a), Some(b), Some(c)] = at else {
                    lost = true;
                    return;
                };
                let own = (b.1 - a.1)
                    .cross(c.1 - a.1)
                    .normalized()
                    .map_or(Vec3::ZERO, |n| *n);
                mesh.triangles.push([a, b, c].map(|(place, p)| {
                    *used.entry((checked.list, place)).or_insert_with(|| {
                        mesh.positions.push(p);
                        (mesh.positions.len() - 1) as u32
                    })
                }));
                mesh.normals
                    .push(couples.map(|i| written.normal(i).unwrap_or(own)));
                mesh.face_of.push(face);
            })
            .map_err(bad)?;
        if lost {
            return Err(bad(Malformed::Index));
        }
        mesh.faces.push(TessellatedFace {
            entity: id,
            name: checked.name,
            link: written.link,
            style: self.style(&[Some(id), written.link]),
            given: match written.normals.len() {
                0 => GivenNormals::None,
                1 => GivenNormals::One,
                _ => GivenNormals::Each,
            },
            triangles: first..mesh.triangles.len(),
        });
        Ok(())
    }
}

/// A point of a coordinates list, in millimetres.
pub(crate) fn point(p: &Param, mm: f64) -> Option<Point3> {
    let [x, y, z] = p.as_list()? else {
        return None;
    };
    let n = |q: &Param| {
        q.as_f64()
            .map(|v| v * mm)
            .filter(|v| v.abs() < MAX_COORDINATE)
    };
    Some(Point3::new(n(x)?, n(y)?, n(z)?))
}
