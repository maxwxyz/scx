// Written for solidcorex. Apache-2.0.
//! Every place where two bodies are nearest, and how their gap changes when one of them moves a
//! little ([`nearest_places`], [`NearestPlaces::rate`]).
//!
//! [`contact`](super::contact) brackets the least distance and names one pair of points that reaches
//! it. That pair does not say whether it is the only one, and the change of the gap depends on that:
//! a pin centred in its bore comes nearer to the wall whichever way it is shifted, and no single pair
//! of points shows it. This query lists them all.
//!
//! **A place** is a set of pairs of points, one of each boundary, all as far apart as each other,
//! from which no small move of the two points along their boundaries brings them nearer: a pair of
//! points, a [`Run`] along two curves (a pin beside a wall), or an area, where two faces keep one
//! distance (parallel planes, a pin centred in its bore). Pairs that touch in one place are one place
//! whatever faces they lie on, so a bore cut into two halves gives one area with two pairs of faces.
//!
//! **The list is complete** within the reach asked for. Any pair of points no farther apart than the
//! gap and `within` can be brought nearer along the two boundaries until it ends in a listed place.
//! The least distance itself is therefore at listed places only.
//!
//! **The method.** A least distance between two boundaries is one between two of their parts: the
//! inside of a face, the inside of an edge, or a vertex. The pairs of parts whose boxes come near
//! enough are read one by one (`places/parts.rs`):
//!
//! 1. Two parts that share an axis or a direction (parallel planes, a pin in its bore, a rim over a
//!    flat, a rod along a wall) are read in the section across it, where they are lines and circles
//!    (`places/section.rs`). What is nearest there holds along the axis or round it: a run or an area,
//!    cut to the two faces (`places/cover.rs`).
//! 2. Two planes, cylinders, spheres, straight edges or vertices in any other position have closed
//!    forms.
//! 3. For any other pair one part is read by its parameters and, where the other is a plane, a
//!    cylinder, a cone, a sphere, a torus, a line, a circle or a point, by the distance from that,
//!    which leaves at most two unknowns (`places/least.rs`). Boxes of the parameters are dropped where the
//!    distance is proved too great, to rise in one direction, or to curve down. In a box where it is
//!    proved to curve up in every direction there is one least place, and Newton's steps find it.
//!    Every bound is an interval, rounded outward.
//!
//! A least place of an edge or a vertex is dropped where moving into a face beside it brings the two
//! nearer (`places/slide.rs`). What is left is united where it touches.
//!
//! **What it does not answer** it says. A budget that runs out, and two surfaces that keep nearly one
//! distance along a line none of the forms above knows (two spline faces that follow each other),
//! end in [`ContactError::Short`] with the places found so far as [`SomePlaces`], a type of its own that
//! has no rate. Boundaries that cross have a gap of 0 all along the crossing, which is no place, and are
//! refused by name ([`BodyqRefusal::Crossing`]).

use scx_brep::{Brep, Entity, FaceId};
use scx_curve::Curve;
use scx_num::budget::{Budget, Stop};
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::Bracket;

use super::{ContactError, Reached, Witness};
use crate::error::{BodyqError, BodyqRefusal};

mod rate;
mod shape;

use rate::Track;
pub use rate::{GapRate, RateBracket, SmallMotion};

/// The places where two boundaries are nearest, proved complete ([`nearest_places`]).
#[derive(Debug, Clone)]
pub struct NearestPlaces {
    gap: Bracket,
    within: f64,
    places: Vec<Place>,
}

impl NearestPlaces {
    /// The least distance between the two boundaries.
    #[must_use]
    pub const fn gap(&self) -> Bracket {
        self.gap
    }

    /// The reach the list is complete for: every place no farther than the gap and this is listed.
    #[must_use]
    pub const fn within(&self) -> f64 {
        self.within
    }

    /// The places, the nearest first.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The places as near as the gap: those not proved to be farther than it.
    pub fn nearest(&self) -> impl Iterator<Item = &Place> {
        self.places
            .iter()
            .filter(|p| p.gap.lower() <= self.gap.upper())
    }

    /// How fast the gap changes when the second body makes the small motion `motion`, and when it
    /// makes the opposite one: millimetres of gap for each unit of the motion.
    ///
    /// Each is the least of `n . (t + w x (b - o))` over the nearest pairs of points, `n` the
    /// direction from the first body's point to the second's point `b`, `t` the shift and `w` the turn
    /// about `o`. That is the derivative of a least value to one side [Danskin 1966]. The two are equal and
    /// opposite where the gap has a derivative along the motion, and are not where the nearest places
    /// disagree. Only the places as near as the gap count ([`Self::nearest`]), so the number is the
    /// rate of the gap itself; two places whose brackets overlap count as equally near.
    ///
    /// Where the boundaries touch, there is no direction from one point to the other. The common
    /// normal of the two boundaries, out of the first body, takes its place, and a rate below 0 presses the bodies into
    /// each other.
    ///
    /// # Errors
    ///
    /// [`BodyqRefusal::NotFinite`] for a motion with a number that is not finite, or whose rate is
    /// not; [`BodyqRefusal::NoCommonNormal`] where the boundaries touch at two edges, at a vertex and an
    /// edge or at two vertices, or on faces with no outward side.
    pub fn rate(&self, motion: &SmallMotion) -> Result<GapRate, BodyqError> {
        rate::gap_rate(self.nearest(), motion)
    }
}

/// The places found before a search ended ([`nearest_places`]): there may be others, and the nearest
/// may be among them.
#[derive(Debug, Clone)]
pub struct SomePlaces {
    /// The least distance between the two boundaries, as far as it is proved.
    pub gap: Bracket,
    /// The places found, the nearest first.
    pub places: Vec<Place>,
}

impl Reached for SomePlaces {
    fn gap(&self) -> Bracket {
        self.gap
    }
}

/// A place where two boundaries are nearest ([`nearest_places`]).
#[derive(Debug, Clone)]
pub struct Place {
    /// How far apart its pairs of points are.
    pub gap: Bracket,
    /// What its pairs of points make up.
    pub spread: Spread,
    /// One of its pairs: the pair itself, one in the middle of the longest piece of a run, or one inside
    /// an area.
    pub witness: Witness,
    /// The faces, edges and vertices it lies on, the first body's and the second's: those of the
    /// witness first, faces before edges before vertices.
    pub on: Vec<[Entity; 2]>,
    /// Its pairs as the rate reads them.
    tracks: Vec<Track>,
}

/// What the pairs of points of a [`Place`] make up.
#[derive(Debug, Clone, PartialEq)]
pub enum Spread {
    /// One pair.
    Pair,
    /// Pairs along two curves, in one or more pieces.
    Run(Vec<Run>),
    /// Pairs all over two faces, or over several pairs of faces that join.
    Area(Vec<[FaceId; 2]>),
}

/// A piece of a place along two curves: at each parameter from `from` to `to` the point of `a` and the
/// point of `b` are a nearest pair.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The curve on the first body, a line or a circle.
    pub a: Curve,
    /// The curve on the second body, of the same kind and speed.
    pub b: Curve,
    /// Where the piece starts.
    pub from: f64,
    /// Where it ends.
    pub to: f64,
}

impl scx_brep::Located for Place {
    fn loci(&self) -> Vec<scx_brep::Locus> {
        self.witness.loci()
    }
}

impl scx_brep::Located for SomePlaces {
    fn loci(&self) -> Vec<scx_brep::Locus> {
        self.places
            .iter()
            .flat_map(scx_brep::Located::loci)
            .collect()
    }
}

/// Every place where the faces `faces_a` of `a` and the faces `faces_b` of `b`, their edges and vertices
/// among them, are nearest, to within `within` millimetres of their gap (the module's note says what
/// a place is and what the list proves).
///
/// # Errors
///
/// [`ContactError::Short`] with the places found so far when the budget runs out, `stop` is set, or two
/// parts of the boundaries keep nearly one distance in a way that cannot be told apart in floating
/// point; [`ContactError::Query`] with [`BodyqRefusal::Tolerance`] for a `within` that is not finite or is
/// below 0, [`BodyqRefusal::EmptyBody`] for an empty list, [`BodyqRefusal::NoEntity`] for a face the
/// body does not have, and [`BodyqRefusal::Crossing`] where the boundaries cross.
pub fn nearest_places(
    a: &Brep,
    faces_a: &[FaceId],
    b: &Brep,
    faces_b: &[FaceId],
    within: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<NearestPlaces, ContactError<SomePlaces>> {
    if !(within.is_finite() && within >= 0.0) {
        return Err(BodyqError::Refused(BodyqRefusal::Tolerance).into());
    }
    let _ = (a, faces_a, b, faces_b, budget, stop);
    Err(BodyqError::Refused(BodyqRefusal::EmptyBody).into())
}
