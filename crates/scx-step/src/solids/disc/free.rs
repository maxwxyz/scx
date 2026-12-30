// Written for solidcorex. Apache-2.0.
//! A disc or a ring swept along a free path: a part of an ellipse ([`way`]).
//!
//! 1. **No two sections meet** ([`clear`]): the path bends less than the disc is wide, wherever the
//!    disc goes, and where it comes back it keeps clear of itself.
//! 2. **The walls** ([`wall`]) are cubics in the path's own parameter through the circles at
//!    stations. Each carries a bound of how far it is from the tube, between the stations too, and a
//!    proof that it has no fold; it has more stations where that is too much or there is none.
//! 3. **The solid** ([`solid`]) is laid out: the walls, the circles between them, their seams and
//!    the caps. A circle is an exact one.

mod clear;
mod solid;
mod wall;
mod way;

use scx_brep::Brep;
use scx_brep::op::Cx;
use scx_make::{MakeError, Refusal};
use scx_num::budget::Budget;

use crate::import::{BuildError, DirectrixFault, Note};

pub(super) use way::Way;

/// The ring of `radii` (a disc where that has no hole) swept along `way`, a part of the curve
/// `#entity`, for the solid `#node`. The disc is up to `ends` (mm) from where the file has it at
/// either end of the path, and no point of the solid may be farther off than `allowed`; how far
/// one is at most is told in the note.
///
/// # Errors
///
/// [`BuildError::Directrix`] at the curve where the disc reaches the centre of a bend
/// ([`DirectrixFault::Tight`]) or a wall is not proved near enough ([`DirectrixFault::Wall`]);
/// [`BuildError::Solid`] where the path is not proved to keep clear of itself;
/// [`BuildError::Exhausted`] past `work` and [`BuildError::Cancelled`] once the stop is set.
pub(super) fn tube(
    way: &Way,
    radii: (f64, Option<f64>),
    [ends, allowed]: [f64; 2],
    cx: &mut Cx<'_>,
    work: &mut Budget,
    [node, entity]: [u64; 2],
) -> Result<(Brep, Vec<Note>), BuildError> {
    let fault = |cause| BuildError::Directrix { entity, cause };
    let zone = cx.doc.resolution().zone().mm();
    let stop = cx.stop;
    let (radius, inner) = radii;
    // One a quarter of the way to the centre or to the other wall does not reach that.
    let thin = inner.map_or(radius, |inner| inner.min(radius - inner));
    let most = (allowed - ends).min(0.25 * zone.min(thin));
    if most.is_nan() || most <= 0.0 {
        return Err(fault(DirectrixFault::Unsure));
    }
    let cells = {
        let mut spend = |n| super::charge(n, stop, work);
        let cells = clear::regular(way, radius, zone, &mut spend)?.map_err(fault)?;
        clear::keeps_clear(way, &cells, radius, zone, &mut spend)?.map_err(|[first, second]| {
            let why = Refusal::MeetsItself { first, second };
            super::super::solid_error(node, MakeError::Refused(why))
        })?;
        cells
    };
    let mut walls = Vec::new();
    for radius in std::iter::once(radius).chain(inner) {
        let mut spend = |n| super::charge(n, stop, work);
        let made = wall::fit(way, &cells, radius, [0.1 * zone, most], &mut spend)?;
        walls.push(made.ok_or_else(|| fault(DirectrixFault::Wall))?);
    }
    let by = walls.iter().map(|w| w.by).fold(0.0, f64::max);
    let body = cx
        .metered(work, |cx| solid::of(&walls, cx))
        .map_err(|cause| super::super::solid_error(node, cause))?;
    let by = (ends + by).next_up();
    Ok((body, vec![Note::DirectrixMoved { solid: node, by }]))
}
