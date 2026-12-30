// Written for solidcorex. Apache-2.0.
//! Isoparametric curves of a trimmed face (row KC-6): the curves of its surface along which
//! one parameter is held, each an exact curve, cut to the face by its trims.
//!
//! From SolidCraft's kernel crate at the pin (`crates/kernel/src/iso.rs`), which reads
//! solidcore's records itself today; here the same answers come from scx's own face.
//!
//! | SolidCraft | here |
//! |---|---|
//! | `FaceTrims::clip` / `ranges`: crossings of the line with every pcurve, paired from minus infinity; a pcurve span lying along the line kept (`lies_on`) | [`iso_pieces`]: the line cut where it meets a pcurve and each piece's middle placed by the face's boundary ([`Face::contains_uv`](scx_brep::Face::contains_uv)); a piece along the boundary (placed `Near`) is kept, as `lies_on` keeps it |
//! | `iso_record`: the record surface's line or circle, or its B-spline row; a revolved record and the blend, ball and sweep labels refused | [`iso_pieces`]: the surface's line or circle (its angle from `to_step`), a NURBS surface's row ([`NurbsSurface::iso`](scx_nurbs_surface::NurbsSurface::iso)), a revolution's, extrusion's or blend's exact NURBS image's row (same uv); another procedural surface (a fit) is unsupported |
//! | `iso_curves(body, face, at, along_u)` | [`iso_through`] |
//! | `iso_grid(body, face, count, chord)`: the curves and their points at a chord | [`iso_grid`]: the curves only; points along a curve are display work (the adapter samples them) |
//! | `shared_extent`: faces on the very same surface record spaced together | the same, faces whose surface is equal |
//! | errors as `KernelError::Invalid(String)` | typed refusals: [`OffFace`](BodyqRefusal::OffFace), [`IsoOutside`](BodyqRefusal::IsoOutside), [`IsoCount`](BodyqRefusal::IsoCount), [`Singular`](BodyqRefusal::Singular) |
//!
//! A face's loops lie in one lift of its surface's uv, inside the extent they reach, so every
//! iso line of a closed surface is one line across that extent, cut where it crosses the loops.

use std::sync::Arc;

use scx_brep::{Brep, Face, FaceId};
use scx_curve::{Circle, Curve, Line};
use scx_num::budget::{Budget, Stop};
use scx_num::domain::ParamDomain;
use scx_num::extent1d::Extent1d;
use scx_num::extent2d::Extent2d;
use scx_num::fmath::sin_cos;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::Point2;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs_surface::{NurbsSurface, ParamAxis};
use scx_surface::{Definition, Procedural, Surface};

use crate::comb::Running;
use crate::error::{BodyqDefect, BodyqError, BodyqRefusal, BodyqUnsupported};
use crate::face_chart::rectangular_trim;
use crate::reach::{finite, finite_point};
use crate::trimmed_face::{NearPieces, line_spans};
use scx_brep::Entity;

/// Most iso curves each way [`iso_grid`] draws across one face (SolidCraft's
/// `MAX_ISO_COUNT`).
pub const MAX_ISO_COUNT: usize = 100;

/// One piece of an isoparametric curve of a face, inside the face.
#[derive(Debug, Clone, PartialEq)]
pub struct IsoPiece {
    /// The exact curve: a line, a circle, or a NURBS row.
    pub curve: Curve,
    /// The piece's interval of the curve's own parameter, from the start of `span` to its end
    /// (a line's `0..1`, a circle's angles, a row's own parameter).
    pub interval: Extent1d,
    /// The surface parameter that runs along the piece, from its start to its end.
    pub span: Extent1d,
}

/// One curve of an iso grid ([`iso_grid`]).
#[derive(Debug, Clone, PartialEq)]
pub struct IsoGridLine {
    /// Which parameter runs along it.
    pub running: Running,
    /// The parameter held.
    pub fixed: f64,
    /// The piece inside the face.
    pub piece: IsoPiece,
}

/// A face and the extent its loops reach in uv, read once for any number of lines.
struct Trims<'a> {
    face: Face<'a>,
    bounds: Extent2d,
    rectangular: bool,
}

impl<'a> Trims<'a> {
    fn of(body: &'a Brep, id: FaceId) -> Result<Self, BodyqError> {
        let face = body
            .face(id)
            .ok_or(BodyqError::Refused(BodyqRefusal::NoEntity {
                entity: Entity::Face(id),
            }))?;
        let bounds = face
            .uv_extent()
            .ok_or(BodyqError::Defect(BodyqDefect::NoUvBox { face: id }))?;
        Ok(Self {
            face,
            bounds,
            rectangular: rectangular_trim(body, id, bounds),
        })
    }

    /// The pieces of the line at `fixed` inside the face, each its exact curve.
    fn clip(
        &self,
        running: Running,
        fixed: f64,
        budget: &mut Budget,
        stop: &Stop,
    ) -> Result<Vec<IsoPiece>, BodyqError> {
        let spans = line_spans(
            self.face,
            self.bounds,
            self.rectangular,
            running,
            fixed,
            NearPieces::Keep,
            budget,
            stop,
        )?;
        spans
            .into_iter()
            .map(|span| iso_curve(self.face, running, fixed, span))
            .collect()
    }
}

/// The pieces, inside face `face` of `body`, of the parameter line of its surface whose other
/// parameter is held at `fixed`, in ascending order of the running one. Each is the exact
/// curve of that line ([`IsoPiece`]). Empty for a line that misses the face.
///
/// # Errors
///
/// Refused for a face the body does not have, a `fixed` that is not finite, or a piece
/// through a pole or apex ([`Singular`](BodyqRefusal::Singular): no circle there); a
/// procedural face with no exact net is [`Unsupported`](BodyqUnsupported::Nurbs); a
/// [`Defect`](BodyqDefect::NoUvSide) where the boundary cannot place a piece; Exhausted or
/// Cancelled.
pub fn iso_pieces(
    body: &Brep,
    face: FaceId,
    running: Running,
    fixed: f64,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<IsoPiece>, BodyqError> {
    Trims::of(body, face)?.clip(running, fixed, budget, stop)
}

/// The iso curve of face `face` of `body` through the point `at` on it, the pieces of it
/// inside the face ([`iso_pieces`]): `u` runs along it for [`Running::U`] (around a cylinder,
/// cone, sphere or torus), else `v`. `at` is taken onto the face's surface when it lies within
/// `1e-3` of the body's size plus `1e-6` mm of it (SolidCraft's `iso_curves` acceptance, kept
/// for a point picked off the display mesh), and its parameters are moved into the face's
/// extent by whole periods of a closed surface.
///
/// # Errors
///
/// Refused for a point that is not finite, one farther from the surface
/// ([`OffFace`](BodyqRefusal::OffFace)), or an iso curve wholly outside the face
/// ([`IsoOutside`](BodyqRefusal::IsoOutside)); those of [`iso_pieces`] and of the surface's
/// foot.
pub fn iso_through(
    body: &Brep,
    face: FaceId,
    at: Point3,
    running: Running,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<IsoPiece>, BodyqError> {
    finite_point(at)?;
    let trims = Trims::of(body, face)?;
    let surface = trims.face.surface();
    let mid = trims.bounds.mid();
    let foot = surface
        .invert(at, Some(mid), None, budget, stop)
        .map_err(|e| BodyqError::of_surface(e, face))?
        .into_foot();
    // SolidCraft's `iso_curves` acceptance: 1e-3 of the body's size plus 1e-6 mm.
    let accept = 1e-3 * vertex_size(body) + 1e-6;
    if foot.distance.is_nan() || foot.distance > accept {
        return Err(BodyqError::Refused(BodyqRefusal::OffFace { face }));
    }
    let domain = surface.domain();
    let (lo, hi) = (trims.bounds.min(), trims.bounds.max());
    let u = wrap(foot.at.x, lo.x, hi.x, domain.u);
    let v = wrap(foot.at.y, lo.y, hi.y, domain.v);
    let fixed = match running {
        Running::U => v,
        Running::V => u,
    };
    let out = trims.clip(running, fixed, budget, stop)?;
    if out.is_empty() {
        return Err(BodyqError::Refused(BodyqRefusal::IsoOutside { face }));
    }
    Ok(out)
}

/// The iso curves of face `face` of `body` for an isocurve analysis: `count` (1 to
/// [`MAX_ISO_COUNT`]) each way, the held parameter at `lo + k (hi - lo) / (count + 1)` for
/// `k = 1..=count` over the face's extent in uv, so neither side of the extent (the face's
/// boundary) is drawn. Faces of the body on an equal surface (a face a boss splits in two) are
/// spaced together, over the extent of all of them, so their curves are the same lines. Each
/// curve is cut to the face ([`iso_pieces`]). `u` running first, then `v`.
///
/// # Errors
///
/// Refused for a `count` outside the range ([`IsoCount`](BodyqRefusal::IsoCount)); those of
/// [`iso_pieces`].
pub fn iso_grid(
    body: &Brep,
    face: FaceId,
    count: usize,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Vec<IsoGridLine>, BodyqError> {
    if !(1..=MAX_ISO_COUNT).contains(&count) {
        return Err(BodyqError::Refused(BodyqRefusal::IsoCount { given: count }));
    }
    let trims = Trims::of(body, face)?;
    let shared = shared_extent(body, &trims)?;
    let (lo, hi) = (shared.min(), shared.max());
    let mut out = Vec::new();
    for running in [Running::U, Running::V] {
        let (a, b) = match running {
            Running::U => (lo.y, hi.y),
            Running::V => (lo.x, hi.x),
        };
        if b.is_nan() || a.is_nan() || b <= a {
            continue;
        }
        for k in 1..=count {
            stop.check()?;
            let fixed = a + (b - a) * (k as f64 / (count + 1) as f64);
            out.extend(
                trims
                    .clip(running, fixed, budget, stop)?
                    .into_iter()
                    .map(|piece| IsoGridLine {
                        running,
                        fixed,
                        piece,
                    }),
            );
        }
    }
    Ok(out)
}

/// The extent of the face together with every other face of the body on an equal surface:
/// the box round all their extents.
fn shared_extent(body: &Brep, trims: &Trims<'_>) -> Result<Extent2d, BodyqError> {
    let surface = trims.face.surface();
    let mut b = trims.bounds;
    for other in body.faces() {
        if other.id() == trims.face.id() || other.surface() != surface {
            continue;
        }
        let e = other
            .uv_extent()
            .ok_or_else(|| BodyqError::Defect(BodyqDefect::NoUvBox { face: other.id() }))?;
        b = b.union(e);
    }
    Ok(b)
}

/// The diagonal of the box round the body's vertices, 1 for none (SolidCraft's `Body::size`
/// of a B-rep body).
fn vertex_size(body: &Brep) -> f64 {
    let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in body.vertices() {
        let p = v.point();
        lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    let d = (hi - lo).length();
    if d.is_finite() && d > 0.0 { d } else { 1.0 }
}

/// `x` moved into `[lo, hi]` by whole periods of a closed direction: the copy at or above
/// `lo`, or the one below it when that one is past `hi` (left as it is on an open direction).
fn wrap(x: f64, lo: f64, hi: f64, d: ParamDomain) -> f64 {
    let Some(p) = d.period().filter(|p| p.is_finite() && *p > 0.0) else {
        return x;
    };
    let y = lo + (x - lo).rem_euclid(p);
    if y > hi { y - p } else { y }
}

/// The exact curve of the line of `face`'s surface at `fixed` over `span` of the running
/// parameter.
fn iso_curve(
    face: Face<'_>,
    running: Running,
    fixed: f64,
    span: Extent1d,
) -> Result<IsoPiece, BodyqError> {
    finite(fixed)?;
    let id = face.id();
    let at = |t: f64| match running {
        Running::U => Point2::new(t, fixed),
        Running::V => Point2::new(fixed, t),
    };
    let (a, b) = (span.min(), span.max());
    let surface = face.surface();
    let line = || -> Result<IsoPiece, BodyqError> {
        let curve = Line::through(surface.point(at(a)), surface.point(at(b)))
            .map_err(|_| BodyqError::Refused(BodyqRefusal::Singular { face: id }))?;
        Ok(IsoPiece {
            curve: Curve::Line(curve),
            interval: Extent1d::new(0.0, 1.0).ok_or_else(|| singular(id))?,
            span,
        })
    };
    // A circle about `centre` in the plane of `x` and `y` (unit, square), run from `x` towards
    // `y` by the angle; the piece's angles from `angle` at the span's ends.
    let circle = |centre: Point3, x: Vec3, y: Vec3, radius: f64, angle: &dyn Fn(f64) -> f64| {
        let frame = Frame::new(centre, x.cross(y), x).ok_or_else(|| singular(id))?;
        let c = Circle::new(frame, Length::from_mm(radius), Sense::Forward)
            .map_err(|_| singular(id))?;
        Ok(IsoPiece {
            curve: Curve::Circle(c),
            interval: Extent1d::new(angle(a), angle(b)).ok_or_else(|| singular(id))?,
            span,
        })
    };
    let radial = |f: &Frame, angle: f64| {
        f.x().as_vec() * sin_cos(angle).1 + f.y().as_vec() * sin_cos(angle).0
    };
    match surface {
        Surface::Plane(_) => line(),
        Surface::Cylinder(c) => {
            let f = c.frame();
            let z = f.z().as_vec() * c.sense().sign();
            match running {
                Running::V => line(),
                Running::U => circle(
                    f.origin() + z * fixed,
                    f.x().as_vec(),
                    f.y().as_vec(),
                    c.radius().mm(),
                    &|u| c.to_step(Point2::new(u, fixed)).x,
                ),
            }
        }
        Surface::Cone(c) => {
            let f = c.frame();
            let z = f.z().as_vec() * c.sense().sign();
            match running {
                Running::V => line(),
                Running::U => circle(
                    f.origin() + z * fixed,
                    f.x().as_vec(),
                    f.y().as_vec(),
                    c.radius().mm() + c.slope() * fixed,
                    &|u| c.to_step(Point2::new(u, fixed)).x,
                ),
            }
        }
        Surface::Sphere(s) => {
            let f = s.frame();
            let z = f.z().as_vec() * s.sense().sign();
            let r = s.radius().mm();
            match running {
                Running::U => {
                    let lat = s.to_step(Point2::new(0.0, fixed)).y;
                    circle(
                        f.origin() + z * (r * sin_cos(lat).0),
                        f.x().as_vec(),
                        f.y().as_vec(),
                        r * sin_cos(lat).1,
                        &|u| s.to_step(Point2::new(u, fixed)).x,
                    )
                }
                Running::V => {
                    let d = radial(f, s.to_step(Point2::new(fixed, 0.0)).x);
                    circle(f.origin(), d, z, r, &|v| s.to_step(Point2::new(fixed, v)).y)
                }
            }
        }
        Surface::Torus(t) => {
            let f = t.frame();
            let z = f.z().as_vec() * t.sense().sign();
            let (big, small) = (t.major().mm(), t.minor().mm());
            match running {
                Running::U => {
                    let w = t.to_step(Point2::new(0.0, fixed)).y;
                    circle(
                        f.origin() + z * (small * sin_cos(w).0),
                        f.x().as_vec(),
                        f.y().as_vec(),
                        big + small * sin_cos(w).1,
                        &|u| t.to_step(Point2::new(u, fixed)).x,
                    )
                }
                Running::V => {
                    let d = radial(f, t.to_step(Point2::new(fixed, 0.0)).x);
                    circle(f.origin() + d * big, d, z, small, &|v| {
                        t.to_step(Point2::new(fixed, v)).y
                    })
                }
            }
        }
        Surface::Nurbs(n) => row(n, running, fixed, span, id),
        Surface::Procedural(_) => {
            match image_over(face, |p, bx| line_box(p, bx, running, fixed, span))? {
                Some(net) => row(&net, running, fixed, span, id),
                None => Err(BodyqError::Unsupported(BodyqUnsupported::Nurbs {
                    at: Entity::Face(id),
                })),
            }
        }
        _ => Err(BodyqError::Unsupported(BodyqUnsupported::Nurbs {
            at: Entity::Face(id),
        })),
    }
}

/// The exact NURBS image, in the same uv, of a procedural face's surface over the face's uv
/// box: for a revolution, an extrusion or a blend, whose image is exact
/// ([`Procedural::to_nurbs`](scx_surface::Procedural::to_nurbs)); `None` for the other
/// definitions (a sweep, a fitted offset or in-volume image, a draft wall), whose net is a fit,
/// and for a face of another kind. Chosen by the definition up front.
///
/// No image holds more than a period, and the box of a face that runs a whole turn passes one by
/// the rounding of its loops' enclosures. A direction whose box is longer than its period is
/// read over the surface's own whole period instead, which holds every point of the box; the
/// image's domain says so. An iso line of such a face is read over [`line_box`].
///
/// # Errors
///
/// A [`Defect`](BodyqDefect::NoUvBox) for a face with no uv box; the image's errors.
pub(crate) fn exact_image(face: Face<'_>) -> Result<Option<NurbsSurface<3>>, BodyqError> {
    image_over(face, |p, bx| Some(whole_box(p, bx)))
}

/// `bx`, each direction longer than its period put as the surface's own whole period.
fn whole_box(p: &Procedural, bx: Extent2d) -> Extent2d {
    let (d, own) = (p.domain(), p.net().domain());
    let whole = |d: ParamDomain, range: Extent1d, own: Extent1d| {
        if over_a_period(d, range) { own } else { range }
    };
    Extent2d::from_intervals(
        whole(d.u, bx.x_interval(), own.x_interval()),
        whole(d.v, bx.y_interval(), own.y_interval()),
    )
}

/// The box to image for the line at `fixed` over `span` of the running parameter, both inside
/// `bx`: it holds both at the values given, never at a copy a period on, so the line's row over
/// `span` is the surface's there. A direction in which `bx` is longer than its period is cut
/// down to what the line needs: the running one to `span`, the held one to a stretch about
/// `fixed`. A `span` longer than the period stays so, and the image refuses it.
fn line_box(
    p: &Procedural,
    bx: Extent2d,
    running: Running,
    fixed: f64,
    span: Extent1d,
) -> Option<Extent2d> {
    let d = p.domain();
    let about = |d: ParamDomain, range: Extent1d| match d.period() {
        Some(period) if over_a_period(d, range) => {
            range.intersect(Extent1d::point(fixed)?.expanded(0.25 * period)?)
        }
        _ => Some(range),
    };
    let along = |d, range| if over_a_period(d, range) { span } else { range };
    let (u, v) = (bx.x_interval(), bx.y_interval());
    Some(match running {
        Running::U => Extent2d::from_intervals(along(d.u, u), about(d.v, v)?),
        Running::V => Extent2d::from_intervals(about(d.u, u)?, along(d.v, v)),
    })
}

/// Whether `range` of a direction is longer than the direction's period: more than one NURBS
/// image holds ([`Procedural::to_nurbs`](scx_surface::Procedural::to_nurbs) reads it so).
fn over_a_period(d: ParamDomain, range: Extent1d) -> bool {
    d.period().is_some_and(|p| range.max() - range.min() > p)
}

/// The exact image of a procedural face's surface over what `cut` makes of the face's uv box;
/// `None` where its definition has none ([`exact_image`]).
fn image_over(
    face: Face<'_>,
    cut: impl FnOnce(&Procedural, Extent2d) -> Option<Extent2d>,
) -> Result<Option<NurbsSurface<3>>, BodyqError> {
    let Surface::Procedural(p) = face.surface() else {
        return Ok(None);
    };
    if !matches!(
        p.definition(),
        Definition::Revolution(_) | Definition::Extrusion(_) | Definition::Blend(_)
    ) {
        return Ok(None);
    }
    let id = face.id();
    let over = face
        .uv_box()
        .and_then(|bx| cut(p, bx))
        .ok_or(BodyqError::Defect(BodyqDefect::NoUvBox { face: id }))?;
    p.to_nurbs(&over)
        .map(Some)
        .map_err(|e| BodyqError::of_surface(e, id))
}

/// The row of a NURBS surface (or a procedural surface's exact image, in the same uv) at `fixed`:
/// exact up to the rounding of the knot insertion, its parameter the surface's own.
fn row(
    net: &NurbsSurface<3>,
    running: Running,
    fixed: f64,
    span: Extent1d,
    face: FaceId,
) -> Result<IsoPiece, BodyqError> {
    let axis = match running {
        Running::U => ParamAxis::V,
        Running::V => ParamAxis::U,
    };
    let curve = net
        .iso(axis, fixed)
        .map_err(|_| BodyqError::Defect(BodyqDefect::Surface { face }))?;
    Ok(IsoPiece {
        curve: Curve::Nurbs(Arc::new(curve)),
        interval: span,
        span,
    })
}

const fn singular(face: FaceId) -> BodyqError {
    BodyqError::Refused(BodyqRefusal::Singular { face })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use scx_surface::Revolution;

    /// Boxes longer than a turn by a rounding, by the cut and ten million turns from it: a line's
    /// image holds the span asked for whole, its ends the surface's points there, and so does a
    /// line held at any value of the box; the flat test's image holds a whole turn.
    #[test]
    fn a_box_over_a_turn_images_each_line_where_it_is_asked() {
        let (a, b) = (Point3::new(3.0, 0.0, 0.0), Point3::new(5.0, 0.0, 2.0));
        let g = Curve::Line(Line::through(a, b).unwrap());
        let along = Extent1d::new(0.0, 1.0).unwrap();
        let r = Revolution::new(&g, along, Point3::ORIGIN, Vec3::Z).unwrap();
        let p = Procedural::new(r).unwrap();
        let id = FaceId::from_raw(0);
        // A parameter's rounding far from the cut moves the point by its step times the turn.
        let far = 1e7;
        for (lo, hi, spans) in [
            (-1e-12, 1.0 + 1e-14, [[-1e-12, 0.25], [0.75, 1.0 + 1e-14]]),
            (
                far,
                far + 1.000_005,
                [[far + 0.999_999, far + 1.000_005], [far, far + 0.25]],
            ),
        ] {
            let bx = Extent2d::from_bounds(lo, 0.0, hi, 1.0).unwrap();
            assert!(p.to_nurbs(&bx).is_err(), "{lo}..{hi} is over a turn");
            let near = 1e-12 + 64.0 * f64::EPSILON * hi;
            for [s0, s1] in spans {
                let span = Extent1d::new(s0, s1).unwrap();
                let over = line_box(&p, bx, Running::U, 0.5, span).unwrap();
                let net = p.to_nurbs(&over).unwrap();
                let piece = row(&net, Running::U, 0.5, span, id).unwrap();
                assert_eq!((piece.span, piece.interval), (span, span));
                for t in [s0, span.mid(), s1] {
                    let gap = piece.curve.point(t).distance(p.point(Point2::new(t, 0.5)));
                    assert!(gap <= near, "{lo}..{hi} at {t}: {gap}");
                }
            }
            for fixed in [lo, 0.5 * lo + 0.5 * hi, hi] {
                let over = line_box(&p, bx, Running::V, fixed, along).unwrap();
                let net = p.to_nurbs(&over).unwrap();
                let piece = row(&net, Running::V, fixed, along, id).unwrap();
                for t in [0.0, 1.0] {
                    let gap = piece
                        .curve
                        .point(t)
                        .distance(p.point(Point2::new(fixed, t)));
                    assert!(gap <= near, "{lo}..{hi} held at {fixed}: {gap}");
                }
            }
            let turn = p.to_nurbs(&whole_box(&p, bx)).unwrap().domain();
            assert_eq!((turn.min().x, turn.max().x), (0.0, 1.0));
        }
        // A box of a turn or less is taken as it is, also across the cut.
        for (lo, hi) in [(-1e-12, 0.25), (0.75, 1.0 + 1e-12), (0.0, 1.0)] {
            let bx = Extent2d::from_bounds(lo, 0.0, hi, 1.0).unwrap();
            assert_eq!(whole_box(&p, bx), bx);
            assert_eq!(line_box(&p, bx, Running::U, 0.5, bx.x_interval()), Some(bx));
        }
        // More than a turn asked for in one line is refused, not cut.
        let bx = Extent2d::from_bounds(-1e-12, 0.0, 1.0 + 1e-14, 1.0).unwrap();
        let over = line_box(&p, bx, Running::U, 0.5, bx.x_interval()).unwrap();
        assert!(p.to_nurbs(&over).is_err());
    }
}
