// Written for solidcorex. Apache-2.0.
//! A face on a sphere or a torus turned over, and then its whole shell (scx#417).
//!
//! On such a surface a face's loop bounds a patch or, run the other way, all the rest. A face
//! that holds the rest, taken for the patch with a wrong sense, is turned over
//! ([`Note::TurnedFace`]). With the faces beside it that makes the patch side of the cut, every
//! face pointing inwards, so the shell is turned as well ([`Note::TurnedShell`]). What comes out
//! is closed and passes every check: a wrong solid, said by two notes that each read as a repair.
//! The seam pass settles the side wherever the file shows it (`assemble::seam::beside`). The pair
//! is left where nothing did, and is a finding there ([`Finding::FaceAndShellTurned`]).
//!
//! What tells it from a repair is the faces that were not turned. In the wrong solid they end up
//! against the sense the file gives them: the flat of a ball cut flat, taken as the flat of the cap,
//! looks into the ball. Where the file runs the one loop the wrong way round and its sense is right,
//! as on a rod bent through patches of a torus, every other face keeps its sense, and the notes stay
//! notes. So they do where every face was turned over: turned with their shell, the faces all have
//! the sense the file gives them.
//!
//! A body sewn from faces built one by one is oriented by the stitch, which notes no shell: there
//! the faces alone tell.

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, FaceId, FaceSide};
use scx_check::Finding;
use scx_surface::Surface;

use crate::assemble::Assembled;
use crate::import::Note;
use crate::read::ImportedBody;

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
        if !(sewn || shells.contains(&s.entity)) {
            continue;
        }
        let turned: Vec<(u64, FaceId)> = s
            .faces
            .iter()
            .filter(|f| faces.contains(&f.entity))
            .filter_map(|f| Some((f.entity, *at.get(&f.entity)?.first()?)))
            .filter(|&(_, face)| on_closed(built, face))
            .collect();
        let against = s
            .faces
            .iter()
            .filter(|f| !faces.contains(&f.entity))
            .filter_map(|f| Some((at.get(&f.entity)?, *natural.get(&f.entity)?)))
            .any(|(ids, natural)| {
                ids.iter()
                    .any(|&id| looks_inwards(built, id, natural != s.reversed))
            });
        if turned.is_empty() || !against {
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

/// Whether `finding` is the import's own ([`turned_sides`]), not the check's of the body. The seam
/// pass settles the side of a face by gaps it always proves, so the body built again with every gap
/// proved has the same one.
pub(super) const fn by_import(finding: &Finding) -> bool {
    matches!(finding, Finding::FaceAndShellTurned { .. })
}

/// Whether `face` has the material of `built` on the side it looks to: its surface's natural
/// normal, or the other way.
fn looks_inwards(built: &Brep, face: FaceId, natural: bool) -> bool {
    let to = if natural {
        FaceSide::Front
    } else {
        FaceSide::Back
    };
    built.face(face).is_some_and(|f| {
        let solid = |side| f.shell(side).region().is_solid();
        solid(to) && !solid(to.other())
    })
}

/// Whether `face` lies on a sphere or a torus, where a loop bounds a face run either way.
fn on_closed(built: &Brep, face: FaceId) -> bool {
    built
        .face(face)
        .is_some_and(|f| matches!(f.record().surface, Surface::Sphere(_) | Surface::Torus(_)))
}
