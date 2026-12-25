// Written for solidcorex. Apache-2.0.
//! The piece of a round hole's wall that comes back out past the side after the one it runs into
//! (the pin's #37947, solidcraft#37123; row `PF8954`).
//!
//! A round hole runs into a side of a rectangular pocket near the pocket's next side. Its wall,
//! `d` thick, is a circle of radius `r + d` in the section. That circle can pass the next side's
//! moved line twice beyond the pocket's corner: a second piece of the hole's wall stands there. The
//! hole and that side share no edge, so the offset face by face has nothing to make the piece
//! from, and the wall came out thinner than asked. The pin refuses such a shell, unless it proves
//! the piece to lie in other walls.
//!
//! **What is made.** Where the whole disc of the hole is empty space at every height of its wall,
//! every point within `d` of the disc is within `d` of the space the body leaves empty, so it is
//! wall: the shell holds the body's part of the cylinder of radius `r + d`. That part is joined on
//! where the shell lacks some of it; where it lacks none (the piece is in another wall) the shell is
//! returned as it was. Below a blind hole's floor the cylinder goes on by `d`, as the floor's
//! wall and the hole's meet sharp.
//!
//! Where the body fills some of the disc, that is known only at the heights where it is empty. The
//! shell is refused where some is missing there. What is missing only at the heights of the filling
//! may stand round that, not round the hole (a boss across the hole's mouth), and says nothing: the
//! shell is returned as it was, and a piece lost at such a height is not found.
//!
//! Which holes are asked is decided up front from the section
//! ([`crate::strip::short::holes_that_come_back_out`]), with the same bounds that keep a short wall in.
//!
//! perf: for a body with such a hole, at most five Booleans for each. Any other body pays the reading of its
//! round holes' ends.

use std::collections::BTreeSet;

use scx_boolean::BooleanOp;
use scx_brep::op::{Cx, Done};
use scx_brep::{Brep, FaceId, Origin};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::Point3;
use scx_surface::Surface;

use crate::error::{OffsetError, OffsetUnsupported};
use crate::join::Join;
use crate::shell::{Shelled, operands_as, solid_boolean};

/// `done`, the shell of `body` by `thickness` open at `open`, with every piece of a round hole's
/// wall that came back out past the next side (module docs).
///
/// # Errors
///
/// [`OffsetError::Unsupported`] for a piece missing beside an empty height of a hole whose disc is
/// not all empty;
/// [`OffsetError::Boolean`] and [`OffsetError::Make`].
pub(crate) fn with_lost_pieces(
    body: &Brep,
    open: &[FaceId],
    thickness: Length,
    join: Join,
    mut done: Done<Shelled>,
    cx: &mut Cx<'_>,
) -> Result<Done<Shelled>, OffsetError> {
    let wall = -thickness.mm();
    if wall <= 0.0 || join != Join::Extend {
        return Ok(done);
    }
    let tol = body.resolution().zone().mm();
    let mut seen: BTreeSet<[u64; 4]> = BTreeSet::new();
    for f in crate::strip::short::holes_that_come_back_out(body, wall, tol) {
        if open.contains(&f) {
            continue;
        }
        let Some(hole) = Hole::of(body, f, open, wall) else {
            continue;
        };
        // a hole's wall in two faces on one cylinder is asked once
        if !seen.insert(hole.key()) {
            continue;
        }
        let boolean = |a: &Brep, b: &Brep, op, cx: &mut Cx<'_>| {
            solid_boolean(a, b, op, cx).map_err(OffsetError::Boolean)
        };
        let grown = hole.cylinder(wall, cx)?;
        let skin = boolean(&grown, body, BooleanOp::Intersect, cx)?;
        let missing = boolean(&skin.body, &done.body, BooleanOp::Subtract, cx)?;
        if missing.body.faces().len() == 0 {
            continue;
        }
        let inside = boolean(&hole.cylinder(0.0, cx)?, body, BooleanOp::Intersect, cx)?;
        if let Some(filled) = hole.filled(&inside.body) {
            let lost = match hole.between(filled, wall, cx)? {
                Some(there) => boolean(&missing.body, &there, BooleanOp::Subtract, cx)?,
                None => continue,
            };
            if lost.body.faces().len() == 0 {
                continue;
            }
            return Err(OffsetError::Unsupported(
                OffsetUnsupported::TopologyChanges {
                    faces: vec![f],
                    cause: None,
                },
            ));
        }
        let joined = boolean(&done.body, &missing.body, BooleanOp::Union, cx)?;
        let report = done
            .report
            .then(skin.report.kind())
            .then(missing.report.kind())
            .then(joined.report.kind());
        // the joined piece's own faces are the hole's wall moved
        let own = operands_as(joined.changes, |_| {
            vec![Origin::Offset(scx_brep::Entity::Face(f))]
        });
        let changes = done.changes.then(own, &joined.body, |o| o);
        done = Done::new(joined.body, changes, report);
    }
    Ok(done)
}

/// A round hole: its axis' frame, its radius, and the heights its wall stands between, with how
/// far the wall round it goes on past each.
struct Hole {
    frame: Frame,
    radius: f64,
    span: [f64; 2],
    past: [f64; 2],
}

impl Hole {
    fn of(body: &Brep, f: FaceId, open: &[FaceId], wall: f64) -> Option<Self> {
        let Surface::Cylinder(c) = body.face(f)?.surface() else {
            return None;
        };
        let (frame, radius) = (*c.frame(), c.radius().mm());
        let axis = frame.z().as_vec();
        let same = |g: &scx_brep::Face<'_>| {
            let Surface::Cylinder(o) = g.surface() else {
                return false;
            };
            let to = o.frame().origin() - frame.origin();
            o.radius().mm().to_bits() == c.radius().mm().to_bits()
                && o.frame().z().as_vec().cross(axis).length() <= 64.0 * f64::EPSILON
                && to.cross(axis).length() <= body.resolution().zone().mm()
        };
        let (mut span, mut past) = ([f64::INFINITY, f64::NEG_INFINITY], [wall; 2]);
        for u in body
            .faces()
            .filter(same)
            .flat_map(|g| g.uses().collect::<Vec<_>>())
        {
            let edge = u.edge();
            let opened = edge.fins().any(|n| open.contains(&n.face));
            for q in [edge.start().point(), edge.end().point()] {
                let h = (q - frame.origin()).dot(axis);
                if h < span[0] {
                    (span[0], past[0]) = (h, wall);
                }
                if h > span[1] {
                    (span[1], past[1]) = (h, wall);
                }
                // an open floor has no wall under it
                if opened && h <= span[0] {
                    past[0] = 0.0;
                }
                if opened && h >= span[1] {
                    past[1] = 0.0;
                }
            }
        }
        (span[1] > span[0]).then_some(Self {
            frame,
            radius,
            span,
            past,
        })
    }

    fn key(&self) -> [u64; 4] {
        let o = self.frame.origin();
        [o.x, o.y, o.z, self.radius].map(f64::to_bits)
    }

    /// The heights between which `inside`, the body's part of the hole's disc, lies, by the boxes
    /// of its faces: at any other the disc is empty. `None` where there is none of it.
    fn filled(&self, inside: &Brep) -> Option<[f64; 2]> {
        let axis = self.frame.z().as_vec();
        let mut at: Option<[f64; 2]> = None;
        for f in inside.faces() {
            // a face without a box may lie at any height
            let Some(b) = f.bounding_box() else {
                return Some([f64::NEG_INFINITY, f64::INFINITY]);
            };
            let (lo, hi) = (b.min(), b.max());
            let mid = Point3::new(
                0.5 * (lo.x + hi.x),
                0.5 * (lo.y + hi.y),
                0.5 * (lo.z + hi.z),
            );
            let half = 0.5
                * ((hi.x - lo.x) * axis.x.abs()
                    + (hi.y - lo.y) * axis.y.abs()
                    + (hi.z - lo.z) * axis.z.abs());
            let h = (mid - self.frame.origin()).dot(axis);
            let [a, b] = at.unwrap_or([f64::INFINITY, f64::NEG_INFINITY]);
            at = Some([a.min(h - half), b.max(h + half)]);
        }
        at
    }

    /// The hole's cylinder grown by `wall` at the heights `filled`, with the wall's reach past an
    /// end of the hole that they come to. `None` where they take in the whole hole.
    fn between(
        &self,
        filled: [f64; 2],
        wall: f64,
        cx: &mut Cx<'_>,
    ) -> Result<Option<Brep>, OffsetError> {
        let ends = [filled[0] <= self.span[0], filled[1] >= self.span[1]];
        if ends == [true; 2] {
            return Ok(None);
        }
        let part = Self {
            span: [filled[0].max(self.span[0]), filled[1].min(self.span[1])],
            past: [
                if ends[0] { self.past[0] } else { 0.0 },
                if ends[1] { self.past[1] } else { 0.0 },
            ],
            ..*self
        };
        part.cylinder(wall, cx).map(Some)
    }

    /// The hole's cylinder grown by `by`: with the wall's own reach past its ends where `by` is
    /// not zero.
    fn cylinder(&self, by: f64, cx: &mut Cx<'_>) -> Result<Brep, OffsetError> {
        let past = if by > 0.0 { self.past } else { [0.0; 2] };
        let axis = self.frame.z().as_vec();
        let low = self.span[0] - past[0];
        let at = Frame::new(
            self.frame.origin() + axis * low,
            axis,
            self.frame.x().as_vec(),
        );
        let height = Length::from_mm(self.span[1] + past[1] - low);
        let unread = OffsetError::Unsupported(OffsetUnsupported::TopologyChanges {
            faces: Vec::new(),
            cause: None,
        });
        let Some(at) = at else { return Err(unread) };
        scx_make::cylinder(&at, Length::from_mm(self.radius + by), height, cx)
            .map(|made| made.body)
            .map_err(|_| unread)
    }
}
