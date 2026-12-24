// Written for solidcorex. Apache-2.0.
//! A face on a sphere or a torus turned over, and then its whole shell (scx#417).
//!
//! On such a surface a face's loop bounds a patch or, run the other way, all the rest. A face
//! that holds the rest, taken for the patch with a wrong sense, is turned over
//! ([`Note::TurnedFace`]). With the faces beside it that makes the patch side of the cut, every
//! face pointing inwards, so the shell is turned as well ([`Note::TurnedShell`]). What comes out
//! is closed and passes every check: a wrong solid, said by two notes that each read as a repair.
//! The reader settles the side wherever the file shows it (`assemble::seam::sides`). The pair is
//! left where nothing did, and is a finding there ([`Finding::FaceAndShellTurned`]).
//!
//! A body sewn from faces built one by one is oriented by the stitch, which notes no shell: there
//! the pair is read from the way its faces point.
//!
//! Two such shells keep their notes, since no side was taken against what the file says:
//!
//! - A face with no rim, every edge of it used twice by itself, is the whole surface whichever
//!   way its loop runs: it has no other side to be on.
//! - Where every face of the shell was turned over, one on a surface where a loop has one good way
//!   among them, the file runs all its loops the wrong way round. Turned with their shell, the
//!   faces all have the sense the file gives them (the pin's dome, #25090).

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, EdgeId, EdgeShape, FaceId, FaceSide};
use scx_check::Finding;
use scx_surface::Surface;

use crate::assemble::Assembled;
use crate::import::Note;
use crate::read::ImportedBody;
use crate::skeleton::{FacePlan, ShellPlan};

/// The findings for the faces of `body` on a sphere or a torus that were turned over with their
/// shells, in the file's order; `built` is the body made of it, `sewn` from its faces or not.
/// Each takes the place of its face's note and its shell's.
pub(super) fn turned_sides(
    body: &ImportedBody,
    built: &Brep,
    sewn: bool,
    parts: &mut Assembled,
) -> Vec<Finding> {
    let mut faces: BTreeSet<u64> = BTreeSet::new();
    let mut shells: BTreeSet<u64> = BTreeSet::new();
    for n in &parts.notes {
        match *n {
            Note::TurnedFace { face } => faces.insert(face),
            Note::TurnedShell { shell } => shells.insert(shell),
            _ => false,
        };
    }
    if faces.is_empty() || (shells.is_empty() && !sewn) {
        return Vec::new();
    }
    let mut at: BTreeMap<u64, Vec<FaceId>> = BTreeMap::new();
    for &(entity, face) in &parts.faces {
        at.entry(entity).or_default().push(face);
    }
    let natural: BTreeMap<u64, bool> = parts.natural.iter().copied().collect();
    let mut found = Vec::new();
    // The faces and shells whose notes the findings take the place of.
    let mut said: [BTreeSet<u64>; 2] = Default::default();
    for s in &body.shells {
        let turned: Vec<(u64, FaceId)> = s
            .faces
            .iter()
            .filter(|f| faces.contains(&f.entity))
            .filter_map(|f| Some((f.entity, *at.get(&f.entity)?.first()?)))
            .filter(|&(_, face)| has_side(built, face))
            .collect();
        let closed = |f: &FacePlan| {
            at.get(&f.entity)
                .and_then(|ids| built.face(*ids.first()?))
                .is_some_and(|f| closes(&f.record().surface))
        };
        let throughout =
            s.faces.iter().all(|f| faces.contains(&f.entity)) && !s.faces.iter().all(closed);
        let over = shells.contains(&s.entity) || sewn && turned_over(s, built, &at, &natural);
        if turned.is_empty() || throughout || !over {
            continue;
        }
        said[1].insert(s.entity);
        for (entity, face) in turned {
            if said[0].insert(entity) {
                found.push(Finding::FaceAndShellTurned { face });
            }
        }
    }
    parts.notes.retain(|n| match n {
        Note::TurnedFace { face } => !said[0].contains(face),
        Note::TurnedShell { shell } => !said[1].contains(shell),
        _ => true,
    });
    found
}

/// Whether every face of `shell` points the other way in `built` than its loops say: the
/// material is on the side its normal points to.
fn turned_over(
    shell: &ShellPlan,
    built: &Brep,
    at: &BTreeMap<u64, Vec<FaceId>>,
    natural: &BTreeMap<u64, bool>,
) -> bool {
    let mut faces = shell
        .faces
        .iter()
        .filter_map(|f| Some((at.get(&f.entity)?, *natural.get(&f.entity)?)))
        .flat_map(|(ids, natural)| ids.iter().map(move |&id| (id, natural)))
        .peekable();
    faces.peek().is_some()
        && faces.all(|(id, natural)| {
            let solid = |side| {
                built
                    .face(id)
                    .is_some_and(|f| f.shell(side).region().is_solid())
            };
            let points_to = if natural != shell.reversed {
                FaceSide::Front
            } else {
                FaceSide::Back
            };
            solid(points_to) && !solid(points_to.other())
        })
}

/// Whether a loop on `surface` bounds a face run either way: a sphere or a torus.
const fn closes(surface: &Surface) -> bool {
    matches!(surface, Surface::Sphere(_) | Surface::Torus(_))
}

/// Whether `face` lies on a sphere or a torus and has a rim: an edge it uses once.
fn has_side(built: &Brep, face: FaceId) -> bool {
    let Some(face) = built.face(face) else {
        return false;
    };
    let rec = face.record();
    if !closes(&rec.surface) {
        return false;
    }
    let mut uses: BTreeMap<EdgeId, usize> = BTreeMap::new();
    for u in rec.loops.iter().flat_map(|l| &l.uses) {
        *uses.entry(u.edge).or_default() += 1;
    }
    let curved = |e| {
        built
            .edge(e)
            .is_some_and(|e| !matches!(e.shape(), EdgeShape::Collapsed))
    };
    uses.into_iter().any(|(e, n)| n == 1 && curved(e))
}
