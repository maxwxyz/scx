// Written for solidcorex. Apache-2.0.
//! A datum system: the frame an ordered list of planes, axes and points gives, and the motions
//! they leave free ([`datum_system`]).
//!
//! A drawing's "position to A, B, C" is an order. A is seated first, B takes what A leaves and
//! C the rest, so A, B and B, A are two systems. Each reference is a [`DatumReference`]: a plane
//! (a `Frame`), an axis (a [`Line`]) or a point. A common datum of two journals is one axis,
//! made by [`line_through_points`]. Which faces a letter means, the play of a datum at its
//! material limit and the fit of a datum to measured points are the caller's.
//!
//! # Not a standard's whole rule
//!
//! ASME Y14.5 and ISO 5459 both seat the references in the order of the list, each on what the ones
//! before it leave free, and that is the rule here. What they add, and where they part, is how a
//! datum is got from a real face: which mating or associated feature stands for it, held in which
//! way to the datums before it. None of that is done here, nor are modifiers read. The names x, y
//! and z of the frame's axes are this module's. The references are taken as they are given. So a
//! caller that wants the drawing's square secondary axis, and not the lean of the hole as made,
//! gives the square one: a leaning one counts as a slanted axis (below).
//!
//! `scx_step::pmi` reads a drawing's references as letters and modifiers (its `DatumRef`); a
//! [`DatumReference`] is the geometry one of them stands for.
//!
//! # Motions
//!
//! A motion is left when it keeps every reference in place: a plane or an axis may slide in
//! itself, a point stays where it is. The references leave one of these, and nothing else:
//!
//! | Left | After, for example | Along the frame's axes |
//! |---|---|---|
//! | two shifts and a turn | a plane | shifts x and y, turn z |
//! | a shift and a turn | an axis | shift z, turn z |
//! | three turns | a point | turns x, y and z |
//! | a turn | a plane and an axis square to it | turn z |
//! | a shift | an axis and a plane or an axis along it | shift z |
//! | | a plane and an axis along it | shift x |
//! | | two planes that meet | shift y |
//! | nothing | three planes that meet in a point | |
//!
//! So a free motion is always a shift along, or a turn about, an axis of the frame through its
//! origin, and what a reference takes is the difference of two such sets ([`Motions`]).
//!
//! # The frame
//!
//! The directions are the references' own, with the signs they are given: a plane's normal, an
//! axis's direction. Turning one round turns the frame's axis with it and changes no motion.
//!
//! - **z** is the first direction in the list: the first plane's normal or the first axis's
//!   direction, whichever comes first. Two points give the way from the first to the second. A
//!   point alone gives none, and z is then the world's.
//! - **x** is the next direction in the list that is not along z, its part square to z. Where
//!   the last turn is about z it is given by place instead: from the origin toward a point, or
//!   toward where an axis meets the plane z = 0, when that axis is parallel to z by the
//!   tolerance or within about 26 degrees of it ([`PLACE_COS`]). An axis that passes through the
//!   origin, or was needed to fix the origin, has no place of its own and counts by its
//!   direction.
//! - **y** is z × x.
//! - **The origin** is where the references meet, moved only along what the earlier ones left
//!   free: on the first plane or axis, at the first point. Two axes that miss each other have it
//!   on the first, nearest the second.
//!
//! By place, an axis that leans off parallel by a little gives the x axis a parallel one gives;
//! by its direction, x would turn to wherever it happens to lean. The place is read at the origin
//! the whole list gives. While the shift along two parallel axes is left free, that is where the
//! first one is given; what takes the shift moves the origin, and x is read there again.
//!
//! What the references do not fix is taken from them where they have it, else picked. The origin
//! is as near the first reference's given point as what is fixed allows. While a turn about z is
//! left, x is the x axis of the plane among them, or as [`plane_from_normal`] picks it where
//! there is none; a lone point's axes are the world's. So moving every reference by one rigid
//! motion moves the frame by the same motion, except for a turn that is left free and has no
//! plane to be read from. Where nothing is left free the frame depends on the planes, axes and
//! points alone, not on the point or the x axis each happens to be given by. The given points
//! only say, right at the tolerance, what counts as parallel or as one and the same axis.
//!
//! # Parallel, square and coincident
//!
//! These are the decisions of [`super::datum`], made with [`Tolerances`], and there is no fixed
//! angle: what the tolerance takes as not parallel is not refused as parallel later. A tilt is
//! read over the [`extent`] of the given points of the references up to the one being seated: of
//! the two of them that are farthest apart, so that turning the whole list changes no decision
//! but by rounding. The box round three points would change with the turn. [`three_planes`] keeps
//! that box, whose diagonal is at most √3 times as long, so right at the tolerance it can find a
//! point for three planes whose third is refused here.
//!
//! An axis that leans off square to a plane by more than the tolerance over that extent is not
//! square to it: the two leave nothing free, not the turn about the normal. The model's size must
//! be above the linear tolerance: at or below it every tilt would count as parallel.
//!
//! # Far from the world's origin
//!
//! The system is worked out from the first reference's given point, which is added at the end. So
//! where the part lies in the world changes the origin by no more than the rounding of its own
//! coordinates, and nothing else.
//!
//! [`three_planes`]: super::datum::three_planes

use core::fmt;

use scx_num::error::ErrorKind;
use scx_num::frame::Frame;
use scx_num::math::Point3;
use scx_num::vector3d::{Axis, UnitVec3, Vec3};

use super::datum::{
    DatumError, Line, Result as DatumResult, Tolerances, check_finite, crossing_parameter, extent,
    frame, line_meets_plane, line_through_points, moved, parallel, plane_from_axes,
    plane_from_normal, plane_new, plane_through_line_and_point, planes_meet, tilt_within,
    unit_or_no_direction,
};
use super::line::line_closest_point;

/// The most references a system takes: primary, secondary and tertiary.
pub const MAX_REFERENCES: usize = 3;

/// The least cosine between a third axis and z at which it stops the turn about z by its place
/// and not by its direction: within about 26 degrees, the angle at which
/// [`sketch_plane`](super::datum::sketch_plane) takes a plane as level. No angle a drawing
/// commonly asks for is near it, so rounding does not decide. An axis that is parallel to z by the
/// tolerance goes by its place at any angle.
pub const PLACE_COS: f64 = 0.9;

/// One reference of a datum system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatumReference {
    /// A plane: the frame's xy plane, its z the normal.
    Plane(Frame),
    /// An axis.
    Axis(Line),
    /// A point.
    Point(Point3),
}

impl DatumReference {
    /// The point it is given by: a plane's or an axis's origin, or the point itself.
    #[must_use]
    pub const fn given_point(&self) -> Point3 {
        match self {
            Self::Plane(plane) => plane.origin(),
            Self::Axis(axis) => axis.origin,
            Self::Point(point) => *point,
        }
    }

    /// The same reference as seen from `base`: its given point less that one.
    fn seen_from(&self, base: Point3) -> DatumResult<Self> {
        let at = (self.given_point() - base).to_point();
        check_finite(&[at], &[])?;
        Ok(match self {
            Self::Plane(plane) => Self::Plane(moved(plane, at)?),
            Self::Axis(axis) => Self::Axis(Line {
                origin: at,
                ..*axis
            }),
            Self::Point(_) => Self::Point(at),
        })
    }
}

/// A motion along or about an axis of a [`DatumSystem`]'s frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    /// A shift along the axis.
    Shift(Axis),
    /// A turn about the axis, which passes through the frame's origin.
    Turn(Axis),
}

impl Motion {
    /// Every motion: the shifts along x, y and z, then the turns about them.
    pub const ALL: [Self; 6] = [
        Self::Shift(Axis::X),
        Self::Shift(Axis::Y),
        Self::Shift(Axis::Z),
        Self::Turn(Axis::X),
        Self::Turn(Axis::Y),
        Self::Turn(Axis::Z),
    ];

    /// Its bit in a [`Motions`]: its place in [`Motion::ALL`].
    const fn bit(self) -> u8 {
        let (kind, axis) = match self {
            Self::Shift(axis) => (0, axis),
            Self::Turn(axis) => (3, axis),
        };
        let axis = match axis {
            Axis::X => 0,
            Axis::Y => 1,
            Axis::Z => 2,
        };
        1 << (kind + axis)
    }
}

/// A set of [`Motion`]s.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Motions(u8);

impl Motions {
    /// No motion.
    pub const NONE: Self = Self(0);
    /// All six.
    pub const ALL: Self = Self(0b11_1111);

    /// The set of `motions`.
    #[must_use]
    pub fn of(motions: &[Motion]) -> Self {
        Self(motions.iter().fold(0, |bits, m| bits | m.bit()))
    }

    /// Whether `motion` is one of them.
    #[must_use]
    pub const fn contains(self, motion: Motion) -> bool {
        self.0 & motion.bit() != 0
    }

    /// How many they are.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Whether there is none.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Those that are not in `other`.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// They, in the order of [`Motion::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Motion> {
        Motion::ALL.into_iter().filter(move |m| self.contains(*m))
    }
}

/// The motions by name.
impl fmt::Debug for Motions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

/// The frame an ordered list of references gives, and what they take and leave
/// ([`datum_system`]).
#[derive(Clone, Debug, PartialEq)]
pub struct DatumSystem {
    /// The frame to measure in, by the rule of the module's text. A point's offset from its
    /// third axis is the length of the x and y of `frame.to_local(point)`.
    pub frame: Frame,
    /// What each reference takes, in the list's order: at least one motion each, and none twice.
    pub taken: Vec<Motions>,
    /// What stays free: the motions no reference takes.
    pub left: Motions,
}

/// Why a list of references gives no datum system.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum DatumSystemError {
    /// The list is empty.
    NoReferences,
    /// The list is longer than [`MAX_REFERENCES`].
    TooManyReferences {
        /// Its length.
        given: usize,
    },
    /// A tolerance is not finite or is negative, or the model's size is not above the linear
    /// tolerance, so that every tilt would count as parallel.
    Tolerance,
    /// A reference takes nothing: the ones before it fix all that it could.
    TakesNothing {
        /// Its place in the list, from 0.
        reference: usize,
    },
    /// A reference cannot be seated: a coordinate is not finite or a construction on it has no
    /// answer.
    Reference {
        /// Its place in the list, from 0.
        reference: usize,
        /// Why.
        cause: DatumError,
    },
}

impl DatumSystemError {
    /// What the caller does next: the cause's kind for [`DatumSystemError::Reference`],
    /// [`ErrorKind::Refused`] for the rest.
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::Reference { cause, .. } => cause.kind(),
            _ => ErrorKind::Refused,
        }
    }

    /// The cause's stable name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NoReferences => "datum_system_no_references",
            Self::TooManyReferences { .. } => "datum_system_too_many_references",
            Self::Tolerance => "datum_system_tolerance",
            Self::TakesNothing { .. } => "datum_system_takes_nothing",
            Self::Reference { cause, .. } => cause.name(),
        }
    }
}

/// The place in the list as a word: only the first [`MAX_REFERENCES`] are ever seated.
const fn ordinal(reference: usize) -> &'static str {
    match reference {
        0 => "first",
        1 => "second",
        _ => "third",
    }
}

impl fmt::Display for DatumSystemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoReferences => f.write_str("a datum system needs a reference"),
            Self::TooManyReferences { given } => write!(
                f,
                "a datum system takes at most {MAX_REFERENCES} references, not {given}"
            ),
            Self::Tolerance => f.write_str(
                "the linear tolerance is not a length from 0 to less than the model's size",
            ),
            Self::TakesNothing { reference } => write!(
                f,
                "the {} reference fixes nothing the ones before it leave free",
                ordinal(*reference)
            ),
            Self::Reference { reference, cause } => {
                write!(f, "the {} reference: {cause}", ordinal(*reference))
            }
        }
    }
}

impl std::error::Error for DatumSystemError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Reference { cause, .. } => Some(cause),
            _ => None,
        }
    }
}

/// What the references seated so far leave free: the rows of the module's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Free {
    /// Every motion that keeps the plane z = 0.
    Plane,
    /// Every motion that keeps the axis z.
    Axis,
    /// Every turn about the origin.
    Point,
    /// The turn about z.
    Turn,
    /// The shift along an axis of the frame.
    Shift(Axis),
    /// None.
    Nothing,
}

impl Free {
    fn motions(self) -> Motions {
        match self {
            Self::Plane => Motions::of(&[
                Motion::Shift(Axis::X),
                Motion::Shift(Axis::Y),
                Motion::Turn(Axis::Z),
            ]),
            Self::Axis => Motions::of(&[Motion::Shift(Axis::Z), Motion::Turn(Axis::Z)]),
            Self::Point => Motions::of(&[
                Motion::Turn(Axis::X),
                Motion::Turn(Axis::Y),
                Motion::Turn(Axis::Z),
            ]),
            Self::Turn => Motions::of(&[Motion::Turn(Axis::Z)]),
            Self::Shift(axis) => Motions::of(&[Motion::Shift(axis)]),
            Self::Nothing => Motions::NONE,
        }
    }
}

/// The frame the references seated so far give, and what they leave.
#[derive(Clone, Copy, Debug)]
struct Seated {
    frame: Frame,
    free: Free,
    /// The axis that gives x by its place while a shift along z is left: what takes the shift
    /// moves the origin, and with it where that place is read.
    beside: Option<Line>,
}

/// The datum system of `references`, one to three of them in order: the first fixes what it can,
/// each later one what is still free. The frame's axes, their signs and its origin follow the
/// rule in the module's text; `tol` decides what is parallel, square and coincident.
///
/// # Errors
///
/// [`DatumSystemError::NoReferences`] and [`DatumSystemError::TooManyReferences`] for a list of
/// none or of more than [`MAX_REFERENCES`]; [`DatumSystemError::Tolerance`] for a tolerance not
/// finite or negative, or a model's size not above the linear tolerance;
/// [`DatumSystemError::TakesNothing`], naming the reference, for one that fixes nothing new;
/// [`DatumSystemError::Reference`], naming it too, for one with a coordinate not finite, or
/// whose distance from the first or place in the system is past the range of `f64`.
pub fn datum_system(
    references: &[DatumReference],
    tol: &Tolerances,
) -> Result<DatumSystem, DatumSystemError> {
    let (linear, reach) = (tol.linear.mm(), tol.reach.mm());
    if !(linear >= 0.0 && reach > linear && reach.is_finite()) {
        return Err(DatumSystemError::Tolerance);
    }
    let Some((primary, rest)) = references.split_first() else {
        return Err(DatumSystemError::NoReferences);
    };
    if references.len() > MAX_REFERENCES {
        return Err(DatumSystemError::TooManyReferences {
            given: references.len(),
        });
    }
    let refused = |reference: usize| {
        move |cause: DatumError| DatumSystemError::Reference { reference, cause }
    };
    // the world's coordinates of a part far away would take the digits of every difference
    let base = primary.given_point();
    let primary = primary.seen_from(base).map_err(refused(0))?;
    let rest = rest
        .iter()
        .zip(1..)
        .map(|(reference, at)| reference.seen_from(base).map_err(refused(at)))
        .collect::<Result<Vec<_>, _>>()?;

    let mut given = vec![primary.given_point()];
    let mut seated = seat_first(&primary).map_err(refused(0))?;
    let mut left = seated.free.motions();
    let mut taken = vec![Motions::ALL.without(left)];
    for (reference, at) in rest.iter().zip(1..) {
        given.push(reference.given_point());
        seated = seat_next(&seated, reference, widest(&given, tol), tol)
            .map_err(refused(at))?
            .ok_or(DatumSystemError::TakesNothing { reference: at })?;
        let still = seated.free.motions();
        taken.push(left.without(still));
        left = still;
    }
    let origin = base + seated.frame.origin().to_vec();
    Ok(DatumSystem {
        frame: moved(&seated.frame, origin).map_err(refused(rest.len()))?,
        taken,
        left,
    })
}

/// The extent a tilt between references given at `points` is read over: the largest [`extent`] of
/// any two of them, which stays the same but for rounding when they are turned together.
fn widest(points: &[Point3], tol: &Tolerances) -> f64 {
    let pairs = points
        .iter()
        .zip(1..)
        .flat_map(|(a, next)| points.iter().skip(next).map(move |b| [*a, *b]));
    pairs.map(|pair| extent(&pair, tol)).fold(0.0, f64::max)
}

/// The first reference seated.
fn seat_first(reference: &DatumReference) -> DatumResult<Seated> {
    let (frame, free) = match reference {
        DatumReference::Plane(plane) => (*plane, Free::Plane),
        DatumReference::Axis(axis) => {
            (plane_from_normal(axis.origin, *axis.direction)?, Free::Axis)
        }
        DatumReference::Point(point) => (plane_from_axes(*point, Vec3::X, Vec3::Y)?, Free::Point),
    };
    Ok(Seated {
        frame,
        free,
        beside: None,
    })
}

/// `reference` seated on what `seated` leaves, tilts read over `ext`; `None` where it takes
/// nothing.
fn seat_next(
    seated: &Seated,
    reference: &DatumReference,
    ext: f64,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    match seated.free {
        Free::Plane => on_plane(&seated.frame, reference, ext, tol),
        Free::Axis => on_axis(&seated.frame, reference, ext, tol),
        Free::Point => on_point(seated.frame.origin(), reference, tol),
        Free::Turn => stop_turn(&seated.frame, reference, ext, tol),
        Free::Shift(axis) => stop_shift(seated, axis, reference, ext, tol),
        Free::Nothing => Ok(None),
    }
}

/// A frame and what it leaves, where the reference takes something.
#[allow(clippy::unnecessary_wraps)] // the shape every step returns
fn leaves(frame: Frame, free: Free) -> DatumResult<Option<Seated>> {
    Ok(Some(Seated {
        frame,
        free,
        beside: None,
    }))
}

/// The second reference after the plane `plane`.
fn on_plane(
    plane: &Frame,
    reference: &DatumReference,
    ext: f64,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    let normal = plane.z();
    match reference {
        DatumReference::Plane(second) => {
            if parallel(*normal, *second.z(), ext, tol) {
                return Ok(None);
            }
            let line = planes_meet(plane, second, tol)?;
            // y along the line, so x is the second normal's part in the first plane
            let x = unit_or_no_direction(line.direction.cross(*normal))?;
            let origin = foot(&line, plane.origin())?;
            leaves(frame(origin, normal, x)?, Free::Shift(Axis::Y))
        }
        DatumReference::Axis(axis) => match line_meets_plane(axis, plane, tol) {
            Err(DatumError::LineParallelToPlane) => {
                let on = axis.origin.project_point_to_plane(plane.origin(), *normal);
                let along = plane_new(on, *normal, *axis.direction)?;
                let line = Line {
                    origin: on,
                    direction: along.x(),
                };
                let origin = foot(&line, plane.origin())?;
                leaves(moved(&along, origin)?, Free::Shift(Axis::X))
            }
            meet if parallel(*normal, *axis.direction, ext, tol) => {
                leaves(moved(plane, meet?)?, Free::Turn)
            }
            meet => leaves(plane_new(meet?, *normal, *axis.direction)?, Free::Nothing),
        },
        DatumReference::Point(point) => {
            let foot = point.project_point_to_plane(plane.origin(), *normal);
            leaves(moved(plane, foot)?, Free::Turn)
        }
    }
}

/// The second reference after an axis, z of `first`.
fn on_axis(
    first: &Frame,
    reference: &DatumReference,
    ext: f64,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    let (origin, z) = (first.origin(), first.z());
    let axis = Line {
        origin,
        direction: z,
    };
    match reference {
        DatumReference::Plane(plane) => match line_meets_plane(&axis, plane, tol) {
            Err(DatumError::LineParallelToPlane) => {
                leaves(plane_new(origin, *z, *plane.z())?, Free::Shift(Axis::Z))
            }
            meet if parallel(*z, *plane.z(), ext, tol) => {
                leaves(plane_new(meet?, *z, *plane.x())?, Free::Turn)
            }
            meet => leaves(plane_new(meet?, *z, *plane.z())?, Free::Nothing),
        },
        DatumReference::Axis(second) if parallel(*z, *second.direction, ext, tol) => {
            match toward(&axis, crossing(second, origin, z)?, tol)? {
                None => Ok(None),
                Some(x) => Ok(Some(Seated {
                    frame: frame(origin, z, x)?,
                    free: Free::Shift(Axis::Z),
                    beside: Some(*second),
                })),
            }
        }
        DatumReference::Axis(second) => {
            let origin = nearest(&axis, second)?;
            leaves(plane_new(origin, *z, *second.direction)?, Free::Nothing)
        }
        DatumReference::Point(point) => {
            let origin = foot(&axis, *point)?;
            match toward(&axis, *point, tol)? {
                None => leaves(moved(first, origin)?, Free::Turn),
                Some(x) => leaves(frame(origin, z, x)?, Free::Nothing),
            }
        }
    }
}

/// The second reference after the point `origin`.
fn on_point(
    origin: Point3,
    reference: &DatumReference,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    match reference {
        DatumReference::Plane(plane) => leaves(moved(plane, origin)?, Free::Turn),
        DatumReference::Axis(axis) => match toward(axis, origin, tol)? {
            None => leaves(plane_from_normal(origin, *axis.direction)?, Free::Turn),
            // the way from the axis to the point, turned round
            Some(from) => leaves(frame(origin, axis.direction, -from)?, Free::Nothing),
        },
        DatumReference::Point(second) => match line_through_points(origin, *second, tol) {
            Err(DatumError::CoincidentPoints) => Ok(None),
            line => leaves(plane_from_normal(origin, *line?.direction)?, Free::Turn),
        },
    }
}

/// The third reference where only the turn about z of `second` is left: it gives x.
fn stop_turn(
    second: &Frame,
    reference: &DatumReference,
    ext: f64,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    let (origin, z) = (second.origin(), second.z());
    let axis = Line {
        origin,
        direction: z,
    };
    // x along the part of `direction` square to z
    let by_direction =
        |direction: UnitVec3| leaves(plane_new(origin, *z, *direction)?, Free::Nothing);
    let x = match reference {
        DatumReference::Plane(plane) if parallel(*z, *plane.z(), ext, tol) => None,
        DatumReference::Plane(plane) => return by_direction(plane.z()),
        DatumReference::Point(point) => toward(&axis, *point, tol)?,
        DatumReference::Axis(third) => {
            let d = third.direction;
            let along = parallel(*z, *d, ext, tol);
            let x = if along || z.dot(*d).abs() > PLACE_COS {
                toward(&axis, crossing(third, origin, z)?, tol)?
            } else {
                None
            };
            if x.is_none() && !along {
                return by_direction(d);
            }
            x
        }
    };
    match x {
        None => Ok(None),
        Some(x) => leaves(frame(origin, z, x)?, Free::Nothing),
    }
}

/// The third reference where only the shift along `free` of the frame is left: it gives the
/// origin, and x where that is the place of an axis there.
fn stop_shift(
    seated: &Seated,
    free: Axis,
    reference: &DatumReference,
    ext: f64,
    tol: &Tolerances,
) -> DatumResult<Option<Seated>> {
    let second = &seated.frame;
    let line = Line {
        origin: second.origin(),
        direction: match free {
            Axis::X => second.x(),
            Axis::Y => second.y(),
            Axis::Z => second.z(),
        },
    };
    let origin = match reference {
        DatumReference::Plane(plane) => {
            if tilt_within(line.direction.dot(*plane.z()), ext, tol) {
                return Ok(None);
            }
            crossing(&line, plane.origin(), plane.z())?
        }
        DatumReference::Axis(axis) => {
            if parallel(*line.direction, *axis.direction, ext, tol) {
                return Ok(None);
            }
            nearest(&line, axis)?
        }
        DatumReference::Point(point) => foot(&line, *point)?,
    };
    let Some(beside) = seated.beside else {
        return leaves(moved(second, origin)?, Free::Nothing);
    };
    let z = second.z();
    let axis = Line {
        origin,
        direction: z,
    };
    // It was past the tolerance where the first axis is given. Half of that is asked for here, so
    // that rounding cannot take the place of an axis at the tolerance's edge: one with less has
    // come nearer by its lean, and counts by its direction.
    let half = Tolerances {
        linear: tol.linear * 0.5,
        ..*tol
    };
    let frame = match toward(&axis, crossing(&beside, origin, z)?, &half)? {
        Some(x) => frame(origin, z, x)?,
        None => plane_new(origin, *z, *beside.direction)?,
    };
    leaves(frame, Free::Nothing)
}

/// The point of `line` at the parameter `t`, refused where it is not finite.
fn point_at(line: &Line, t: f64) -> DatumResult<Point3> {
    let point = line.origin + *line.direction * t;
    check_finite(&[point], &[]).map(|()| point)
}

/// Where `line` crosses the plane through `point` square to `normal`: the caller has decided from
/// the tolerances that it does, and no second angle is asked for.
fn crossing(line: &Line, point: Point3, normal: UnitVec3) -> DatumResult<Point3> {
    point_at(line, crossing_parameter(line, point, *normal))
}

/// The point of `line` nearest `point`.
fn foot(line: &Line, point: Point3) -> DatumResult<Point3> {
    line_closest_point(line.origin, *line.direction, point)
        .ok_or(DatumError::NotFinite)
        .and_then(|t| point_at(line, t))
}

/// The point of `line` nearest `other`: where it crosses the plane that holds `other` and the way
/// between the two, square to both. The caller has decided from the tolerances that they are not
/// parallel, and no second angle is asked for.
fn nearest(line: &Line, other: &Line) -> DatumResult<Point3> {
    let between = unit_or_no_direction(line.direction.cross(*other.direction))?;
    let normal = unit_or_no_direction(other.direction.cross(*between))?;
    crossing(line, other.origin, normal)
}

/// The way from `axis` to `point`, square to the axis; `None` for a point on it.
fn toward(axis: &Line, point: Point3, tol: &Tolerances) -> DatumResult<Option<UnitVec3>> {
    match plane_through_line_and_point(axis, point, tol) {
        Err(DatumError::PointOnAxis) => Ok(None),
        // its x runs along the axis and its normal is x × the way, so its y is the way
        plane => plane.map(|plane| Some(plane.y())),
    }
}

#[cfg(test)]
mod tests;
