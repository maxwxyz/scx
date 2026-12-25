// Written for solidcorex. Apache-2.0.
//! A face on a sphere or a torus turned over, and faces of its shell with it (scx#417).
//!
//! On such a surface a face's loop bounds a patch or, run the other way, all the rest. Where the
//! file contradicts itself about the side, the face is turned over ([`Note::TurnedFace`]). Taken
//! for the patch where it holds the rest, it is with the faces beside it the piece the cut takes
//! off, every face pointing inwards, and those are turned as well. What comes out is closed and
//! passes every check: a wrong solid, said by notes that each read as a repair. The seam pass
//! settles the side wherever the file shows it (`assemble::seam::beside`); what is left is a
//! finding here ([`Finding::FaceAndShellTurned`]).
//!
//! What tells it from a repair is the faces that were not turned for their own loops. In the wrong
//! solid one of them or all end up against the sense the file gives them: the flat of a ball cut
//! flat, taken as the flat of the cap, looks into the ball. That takes a second mistake of the file,
//! where the other side of the face takes one. Where the file runs the one loop the wrong way round
//! and its sense is right, as on a rod bent through patches of a torus, every other face keeps its
//! sense, and the notes stay notes. So they do where every face was turned over: turned with their
//! shell, the faces all have the sense the file gives them.
//!
//! Whether the shell was turned as a whole ([`Note::TurnedShell`]) says nothing here: the faces are
//! first turned to agree with the one the file lists first, and only where that one points inwards
//! is the shell turned after it.

use std::collections::{BTreeMap, BTreeSet};

use scx_brep::{Brep, FaceId, FaceSide};
use scx_check::Finding;
use scx_surface::Surface;

use crate::assemble::Assembled;
use crate::import::Note;
use crate::read::ImportedBody;

/// The findings for the faces of `body` on a sphere or a torus that were turned over and faces of
/// their shells with them, in the file's order; `built` is the body made of it. Each takes the
/// place of its face's note, and of its shell's where there is one.
pub(super) fn turned_sides(
    body: &ImportedBody,
    built: &Brep,
    parts: &mut Assembled,
) -> Vec<Finding> {
    let noted: BTreeSet<u64> = parts
        .notes
        .iter()
        .filter_map(|n| match *n {
            Note::TurnedFace { face } => Some(face),
            _ => None,
        })
        .collect();
    if noted.is_empty() {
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
            .filter(|f| noted.contains(&f.entity))
            .filter_map(|f| Some((f.entity, *at.get(&f.entity)?.first()?)))
            .filter(|&(_, face)| on_closed(built, face))
            .collect();
        let against = || {
            s.faces
                .iter()
                .filter(|f| !noted.contains(&f.entity))
                .filter_map(|f| Some((at.get(&f.entity)?, *natural.get(&f.entity)?)))
                .any(|(ids, natural)| {
                    ids.iter()
                        .any(|&id| looks_inwards(built, id, natural != s.reversed))
                })
        };
        if turned.is_empty() || !against() {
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
