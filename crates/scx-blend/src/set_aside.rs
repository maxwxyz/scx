// Written for solidcorex. Apache-2.0.
//! The solids of a body that a blend's tool can reach and no pick is on, set aside while the tool
//! joins to or cuts the rest, and put back as they were (row `PF8811`).
//!
//! A tool takes what stands in it, whoever's it is. So the solids whose box meets a tool's are
//! parted from the body first ([`apart`]), the tool works on what is left, and they are joined
//! beside the result ([`Parts::put_back`]), each face, edge and vertex told as the one it was.
//!
//! **Nothing goes unsaid.** [`scx_brep::Brep::part`] keeps solids alone: a sheet, a wire or a lone
//! vertex in space is on neither side of a split (row `PF8677`). So every face, edge and vertex of
//! the body is looked for on one side or the other, and where one is on neither the answer is
//! [`Apart::Loose`], for the caller to refuse by name; so also where such a one is in a tool's reach
//! itself. With all of them clear of the tools, the body is worked on whole.

use std::collections::BTreeSet;

use scx_brep::op::Cx;
use scx_brep::{
    Brep, Changes, EdgeId, EntityChanges, FaceSide, Origin, Origins, PartError, RegionId,
};
use scx_num::extent3d::Extent3d;

use crate::insert::InsertError;

/// What [`apart`] answers.
pub(crate) enum Apart {
    /// Nothing but the picked solids is in the tools' reach: the body is worked on as it is.
    Whole,
    /// The others in reach are set aside.
    Aside(Box<Parts>),
    /// One in reach touches a solid that is not, or shares a cavity with it, or the body lists what
    /// an import left out, which each side of a split would list again.
    Joined,
    /// A sheet, a wire or a lone vertex is in reach, or would be lost by the split.
    Loose,
}

/// A body in two.
pub(crate) struct Parts {
    /// The body without the solids set aside.
    pub(crate) part: Brep,
    /// Those.
    pub(crate) rest: Brep,
}

/// `body` without the solids that no `picked` edge is on and whose box meets one of `tools`' boxes,
/// and those (module docs). A tool with no box (`None`) may be anywhere.
pub(crate) fn apart(
    body: &Brep,
    picked: &impl Fn(EdgeId) -> bool,
    tools: &[Option<Extent3d>],
    cx: &Cx<'_>,
) -> Apart {
    let tol = cx.doc.resolution().zone().mm();
    let near = |at: Option<Extent3d>| {
        tools.iter().any(|tool| match (at, tool) {
            (Some(at), Some(tool)) => !at.are_disjoint(tool, tol),
            _ => true,
        })
    };
    if in_space(body).any(near) {
        return Apart::Loose;
    }
    let on = |lump: RegionId| {
        body.region(lump)
            .into_iter()
            .flat_map(scx_brep::Region::shells)
            .flat_map(scx_brep::Shell::faces)
            .map(|(f, _)| f)
    };
    // the box of the whole solid: it may hold a tool that no face of it meets
    let whole = |r: RegionId| {
        on(r)
            .map(scx_brep::Face::bounding_box)
            .reduce(|a, b| Some(a?.union(b?)))
            .flatten()
    };
    let reached: BTreeSet<RegionId> = body
        .lumps()
        .filter(|&r| !on(r).any(|f| f.uses().any(|u| picked(u.edge().id()))) && near(whole(r)))
        .collect();
    if reached.is_empty() {
        return Apart::Whole;
    }
    let is = |r: RegionId| reached.contains(&r);
    let touching = body
        .region_contacts()
        .iter()
        .any(|c| is(c.regions[0]) != is(c.regions[1]));
    // a cavity one of each stands on: neither is outside the other
    let nested = body
        .regions()
        .filter(|r| !r.is_solid() && !r.is_outside())
        .any(|r| {
            let mut walls = r
                .shells()
                .flat_map(scx_brep::Shell::faces)
                .map(|(f, side)| is(f.shell(side.other()).region().id()));
            walls
                .next()
                .is_some_and(|first| walls.any(|other| other != first))
        });
    if touching || nested || !body.removed().is_empty() {
        return Apart::Joined;
    }
    let kept: Vec<RegionId> = body.lumps().filter(|&r| !is(r)).collect();
    let reached: Vec<RegionId> = reached.into_iter().collect();
    let (Ok((part, _)), Ok((rest, _))) = (body.part(&kept, cx.doc), body.part(&reached, cx.doc))
    else {
        return Apart::Joined;
    };
    let parts = Parts { part, rest };
    if parts.hold_all(body) {
        Apart::Aside(Box::new(parts))
    } else {
        Apart::Loose
    }
}

/// The boxes of what `body` has in space with no solid: its sheets' faces, its wires and its lone
/// vertices, `None` for one with no box.
fn in_space(body: &Brep) -> impl Iterator<Item = Option<Extent3d>> + '_ {
    let sheets = body
        .faces()
        .filter(|f| {
            !FaceSide::BOTH
                .iter()
                .any(|&s| f.shell(s).region().is_solid())
        })
        .map(scx_brep::Face::bounding_box);
    let space = || body.shells().filter(|s| !s.region().is_solid());
    let wires = space()
        .flat_map(scx_brep::Shell::wires)
        .map(scx_brep::Edge::bounding_box);
    let points = space()
        .flat_map(scx_brep::Shell::lone_vertices)
        .map(scx_brep::Vertex::bounding_box);
    sheets.chain(wires).chain(points)
}

impl Parts {
    /// Whether every face, edge and vertex of `body` is on one side or the other: a part keeps ids.
    fn hold_all(&self, body: &Brep) -> bool {
        let sides = [&self.part, &self.rest];
        body.faces()
            .all(|f| sides.iter().any(|b| b.face(f.id()).is_some()))
            && body
                .edges()
                .all(|e| sides.iter().any(|b| b.edge(e.id()).is_some()))
            && body
                .vertices()
                .all(|v| sides.iter().any(|b| b.vertex(v.id()).is_some()))
    }

    /// `done`, made of the part by `changes`, with what was set aside beside it again: each of its
    /// faces, edges and vertices has a new id and is told in `changes` as the one it was. `done`'s
    /// own ids stay. Nothing here looks whether the two are apart.
    ///
    /// # Errors
    ///
    /// [`InsertError::Full`] and [`InsertError::Finish`], where the two are not made one body.
    pub(crate) fn put_back(
        &self,
        done: &Brep,
        changes: &mut Changes,
        cx: &Cx<'_>,
    ) -> Result<Brep, InsertError> {
        let rest = &self.rest;
        let (body, maps) = scx_brep::compound(&[done, rest], cx.doc).map_err(|e| match e {
            PartError::Unfinished(u) => crate::pole_fault::unfinished(cx.doc.resolution())(u),
            // a table run out: it takes no region and removes none
            _ => InsertError::Full,
        })?;
        if let Some(map) = maps.get(1) {
            let faces = rest.faces().map(scx_brep::Face::id);
            moved(&mut changes.faces, faces, |f| map.face(f), Origin::Face);
            let edges = rest.edges().map(scx_brep::Edge::id);
            moved(&mut changes.edges, edges, |e| map.edge(e), Origin::Edge);
            let vertices = rest.vertices().map(scx_brep::Vertex::id);
            moved(
                &mut changes.vertices,
                vertices,
                |v| map.vertex(v),
                Origin::Vertex,
            );
        }
        Ok(body)
    }
}

/// Each of `ids` told in `c` as gone, and as the origin of the one `now` says it is.
fn moved<I: Copy + Ord>(
    c: &mut EntityChanges<I>,
    ids: impl Iterator<Item = I>,
    now: impl Fn(I) -> Option<I>,
    origin: impl Fn(I) -> Origin,
) {
    for was in ids {
        if let Some(now) = now(was) {
            c.removed.push(was);
            c.created.push((now, Origins::new(vec![origin(was)])));
        }
    }
    c.removed.sort_unstable();
    c.created.sort_unstable();
}
