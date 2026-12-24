// Written for solidcorex. Apache-2.0.
//! A face on a sphere or a torus turned over, and then its whole shell (scx#417).
//!
//! On such a surface a face's loop bounds a patch or, run the other way, all the rest. A face
//! that holds the rest, taken for the patch with a wrong sense, is turned over
//! ([`Note::TurnedFace`]). The faces beside it are then turned to agree with it, the solid is
//! the patch side of the cut with its faces pointing inwards, and the shell is turned too
//! ([`Note::TurnedShell`]). What comes out is closed and passes every check, a wrong solid said
//! by two notes that each read as a repair. The reader settles the side wherever the file shows it
//! (`assemble::seam::sides`), so the pair is left where nothing did, and is a finding there
//! ([`Finding::FaceAndShellTurned`]).
//!
//! A face with no rim, every edge of it used twice by itself, is the whole surface whichever way
//! its loop runs: it has no other side to be on, and keeps its notes.

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, EdgeId, FaceId};
use scx_check::Finding;
use scx_surface::Surface;

use crate::assemble::Assembled;
use crate::import::Note;
use crate::read::ImportedBody;

/// The findings for the shells of `body` that were turned over after a face of theirs on a
/// sphere or a torus was, in the file's order. Each takes the place of its face's note, and
/// those of a shell of the shell's.
pub(super) fn turned_sides(
    body: &ImportedBody,
    built: &Brep,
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
    if faces.is_empty() || shells.is_empty() {
        return Vec::new();
    }
    let at: BTreeMap<u64, FaceId> = parts.faces.iter().rev().copied().collect();
    let mut found = Vec::new();
    // The notes the findings take the place of.
    let mut said: BTreeSet<(u64, u64)> = BTreeSet::new();
    for s in body.shells.iter().filter(|s| shells.contains(&s.entity)) {
        for f in s.faces.iter().filter(|f| faces.contains(&f.entity)) {
            if let Some(&face) = at.get(&f.entity)
                && has_side(built, face)
                && said.insert((s.entity, f.entity))
            {
                found.push(Finding::FaceAndShellTurned { face });
            }
        }
    }
    parts.notes.retain(|n| match *n {
        Note::TurnedFace { face } => !said.iter().any(|&(_, f)| f == face),
        Note::TurnedShell { shell } => !said.iter().any(|&(s, _)| s == shell),
        _ => true,
    });
    found
}

/// Whether `face` lies on a sphere or a torus and has a rim: an edge it uses once.
fn has_side(built: &Brep, face: FaceId) -> bool {
    let Some(face) = built.face(face) else {
        return false;
    };
    let rec = face.record();
    if !matches!(rec.surface, Surface::Sphere(_) | Surface::Torus(_)) {
        return false;
    }
    let mut uses: BTreeMap<EdgeId, usize> = BTreeMap::new();
    for u in rec.loops.iter().flat_map(|l| &l.uses) {
        *uses.entry(u.edge).or_default() += 1;
    }
    uses.into_iter().any(|(e, n)| {
        n == 1
            && built
                .edge(e)
                .is_some_and(|e| !matches!(e.shape(), scx_brep::EdgeShape::Collapsed))
    })
}
