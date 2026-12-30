// Written for solidcorex. Apache-2.0.
//! The solid between the walls of a disc or a ring and its two caps.
//!
//! Each wall is one face, cut open along its seam: a fitted one, or a cylinder along a line and a torus
//! along an arc. It meets the next one or a cap in a circle, which is an exact one about the path there. On
//! a closed path there are no caps, and the last wall meets the first. Round a fitted wall a circle goes in
//! the parameter of a rational quadratic on four quarters, so its pcurve is known in closed form, and so are
//! those of the seam. On the others [`spline_body`] knows them.

use std::f64::consts::TAU;
use std::sync::Arc;

use scx_brep::Brep;
use scx_brep::op::Cx;
use scx_curve::arcs::Arcs;
use scx_curve::{AngleAxis, AngleLine2, Circle, Curve, Curve2, CurveError, Line, Line2};
use scx_make::{
    BodyKind, Defect, MakeError, SplineBody, SplineEdge, SplineFace, SplinePcurve, spline_body,
};
use scx_num::extent1d::Extent1d;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::{Point2, Vec2};
use scx_surface::{Cylinder, Plane, Surface, Torus};

use super::wall::{Section, Shape, Wall, seam_of};
use crate::curves::directrix::way::Exact;

fn curve(why: CurveError) -> MakeError {
    MakeError::Defect(Defect::Curve(why))
}

fn interval([lo, hi]: [f64; 2]) -> Result<Extent1d, MakeError> {
    Extent1d::new(lo, hi).ok_or(MakeError::Defect(Defect::Interval))
}

/// The solid that has the first of `tubes` outside, and the other inside where there is one: each is the
/// walls of one, one after another, which go round where it is `closed`.
///
/// # Errors
///
/// Those of [`spline_body`].
pub(super) fn of(tubes: &[Vec<Wall>], closed: bool, cx: &Cx<'_>) -> Result<Brep, MakeError> {
    let mut body = SplineBody {
        points: Vec::new(),
        edges: Vec::new(),
        collapsed: Vec::new(),
        faces: Vec::new(),
        kind: BodyKind::Solid,
    };
    let mut rims = Vec::new();
    for (at, walls) in tubes.iter().enumerate() {
        let front = if at == 0 {
            Sense::Forward
        } else {
            Sense::Reversed
        };
        let mut joints = Vec::with_capacity(walls.len() + 1);
        for wall in walls {
            joints.push(circle(&mut body, &wall.ends[0], wall.radius)?);
        }
        if closed {
            joints.extend(joints.first().copied());
        } else if let Some(wall) = walls.last() {
            joints.push(circle(&mut body, &wall.ends[1], wall.radius)?);
        }
        for (wall, ends) in walls.iter().zip(joints.windows(2)) {
            if let &[start, end] = ends {
                let face = side(&mut body, wall, [start, end], front)?;
                body.faces.push(face);
            }
        }
        rims.push(joints);
    }
    if let Some(walls) = tubes.first().filter(|_| !closed)
        && let (Some(first), Some(last)) = (walls.first(), walls.last())
    {
        let of = |pick: fn(&Vec<Rim>) -> Option<&Rim>| rims.iter().filter_map(pick).copied();
        let start = cap(&first.ends[0], of(|r| r.first()).collect(), true)?;
        let end = cap(&last.ends[1], of(|r| r.last()).collect(), false)?;
        body.faces.extend([start, end]);
    }
    Ok(spline_body(&body, cx)?.body)
}

/// The circle of `radius` about `section`, which starts at its seam and goes round the way that the
/// path does: its place among the edges, which is that of its one point among the points.
fn circle(body: &mut SplineBody, section: &Section, radius: f64) -> Result<Rim, MakeError> {
    let point = body.points.len();
    body.points.push(seam_of(section, radius));
    let frame = Frame::new(section.centre.to_point(), section.faces, section.seam)
        .ok_or(MakeError::Defect(Defect::PlaneFrame))?;
    let circle = Circle::new(frame, Length::from_mm(radius), Sense::Forward).map_err(curve)?;
    let edge = body.edges.len();
    body.edges.push(SplineEdge {
        curve: Curve::Circle(circle),
        interval: interval([0.0, TAU])?,
        ends: [point; 2],
        accuracy: None,
    });
    Ok(Rim { edge, point })
}

/// A circle between two faces, and the one vertex on it.
#[derive(Clone, Copy)]
struct Rim {
    edge: usize,
    point: usize,
}

/// A wall as it is laid out: its surface, its seam from one end to the other, and on a fitted one the
/// pcurves of the first circle, of the seam where the way round ends, of the last circle and of the seam
/// where that starts.
struct Laid {
    surface: Surface,
    seam: Curve,
    along: Extent1d,
    lines: Vec<Curve2>,
}

fn lay(wall: &Wall) -> Result<Laid, MakeError> {
    let flat = || MakeError::Defect(Defect::PlaneFrame);
    let bad = |why| MakeError::Defect(Defect::Surface(why));
    let [first, last] = &wall.ends;
    let radius = Length::from_mm(wall.radius);
    match &wall.shape {
        Shape::Net {
            surface,
            seam,
            span,
        } => {
            let round = |at| -> Result<Curve2, MakeError> {
                let turn = Arcs::turn(1.0);
                let line = AngleLine2::new(turn, AngleAxis::U, 0.0, Sense::Forward, at, 0.0);
                Ok(Curve2::AngleLine(line.map_err(curve)?))
            };
            let up = |at| -> Result<Curve2, MakeError> {
                let line = Line2::new(Point2::new(at, 0.0), Vec2::new(0.0, 1.0));
                Ok(Curve2::Line(line.map_err(curve)?))
            };
            Ok(Laid {
                surface: Surface::Nurbs(Arc::clone(surface)),
                seam: Curve::Nurbs(Arc::clone(seam)),
                along: interval(*span)?,
                lines: vec![round(span[0])?, up(1.0)?, round(span[1])?, up(0.0)?],
            })
        }
        Shape::Exact(Exact::Line) => {
            let way = (last.centre - first.centre).normalized().ok_or_else(flat)?;
            let frame = Frame::new(first.centre.to_point(), way.as_vec(), first.seam);
            let frame = frame.ok_or_else(flat)?;
            let [from, to] = wall.ends.each_ref().map(|end| seam_of(end, wall.radius));
            let long = from.distance(to);
            let seam = Line::new(from, (to - from) / long).map_err(curve)?;
            Ok(Laid {
                surface: Surface::Cylinder(
                    Cylinder::new(frame, radius, Sense::Forward).map_err(bad)?,
                ),
                seam: Curve::Line(seam),
                along: interval([0.0, long])?,
                lines: Vec::new(),
            })
        }
        &Shape::Exact(Exact::Arc {
            centre,
            axis,
            radius: arc,
            turn,
        }) => {
            let out = first.centre - centre;
            let frame = Frame::new(centre.to_point(), axis, out).ok_or_else(flat)?;
            // The seam is a circle about the same axis, as far up it and out as it starts.
            let [up, wide] =
                [frame.z(), frame.x()].map(|v| first.seam.dot(v.as_vec()) * wall.radius);
            let middle = centre + frame.z().as_vec() * up;
            let about = Frame::new(middle.to_point(), axis, out).ok_or_else(flat)?;
            let wide = Length::from_mm(arc + wide);
            let seam = Circle::new(about, wide, Sense::Forward).map_err(curve)?;
            let torus = Torus::new(frame, Length::from_mm(arc), radius, Sense::Forward);
            Ok(Laid {
                surface: Surface::Torus(torus.map_err(bad)?),
                seam: Curve::Circle(seam),
                along: interval([0.0, turn])?,
                lines: Vec::new(),
            })
        }
    }
}

/// The face of `wall` between its two `rims`, its `front` out of the solid.
fn side(
    body: &mut SplineBody,
    wall: &Wall,
    [start, end]: [Rim; 2],
    front: Sense,
) -> Result<SplineFace, MakeError> {
    let laid = lay(wall)?;
    let along = laid.along;
    let (up, down) = (Sense::Forward, Sense::Reversed);
    let seam = body.edges.len();
    body.edges.push(SplineEdge {
        curve: laid.seam,
        interval: along,
        ends: [start.point, end.point],
        accuracy: None,
    });
    let round = interval([0.0, TAU])?;
    let uses = [
        (start.edge, up, round),
        (seam, up, along),
        (end.edge, down, round),
        (seam, down, along),
    ];
    let pcurve = |((edge, sense, interval), pcurve)| SplinePcurve {
        edge,
        sense,
        pcurve,
        interval,
    };
    Ok(SplineFace {
        surface: laid.surface,
        front,
        loops: vec![uses.map(|(edge, sense, _)| (edge, sense)).into()],
        pcurves: uses.into_iter().zip(laid.lines).map(pcurve).collect(),
    })
}

/// The cap at `section`, where the disc starts or ends: inside the first of `rims`, and outside the
/// other where there is one.
fn cap(section: &Section, rims: Vec<Rim>, starts: bool) -> Result<SplineFace, MakeError> {
    let out = if starts {
        -section.faces
    } else {
        section.faces
    };
    let frame = Frame::new(section.centre.to_point(), out, section.seam)
        .ok_or(MakeError::Defect(Defect::PlaneFrame))?;
    let sense = |outer: bool| {
        if outer == starts {
            Sense::Reversed
        } else {
            Sense::Forward
        }
    };
    let ring = |(at, rim): (usize, Rim)| vec![(rim.edge, sense(at == 0))];
    Ok(SplineFace {
        surface: Surface::Plane(Plane::new(frame)),
        front: Sense::Forward,
        loops: rims.into_iter().enumerate().map(ring).collect(),
        pcurves: Vec::new(),
    })
}
