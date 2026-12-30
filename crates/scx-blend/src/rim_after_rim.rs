// Written for solidcorex. Apache-2.0.

//! The round of a ball's rim circle after the round of another rim of the same ball has run
//! over it (issue 2585): the same body as both rounds asked together.
//!
//! Two plane faces cut a ball and their rim circles touch, or pass close by each other. The
//! round of the one takes a piece of the other's circle away: what is left of that circle ends
//! at both sides on the first round, a torus. The ball rolling along what is left would have to
//! roll on over that torus, whose edge with the plane nobody asked for.
//!
//! **What is built.** The body less what the round takes off the whole circle. That is what
//! both rounds asked together are ([`crate::crease::rings`], row `PF6404`, decision D97): the
//! part less the one circle's region, less the other's. Taking the regions away in turn, in
//! either order, is the same difference, so the rounds meet in the same sharp line. The region
//! is the ball cut by the rim's plane, less itself with that rim rounded ([`taken_off`], as for
//! a cone's rim in [`crate::cone_flat`]).
//!
//! **When** ([`plan`]). Decided up front from the surfaces: every pick is an arc between a plane
//! face and one ball, the part inside the ball, at one radius and convex; each loop of a plane
//! face that holds a pick is made of picked arcs of its one circle and, at one place or more, of
//! edges to a round of the same ball ([`rounds_a_rim`]): a torus about an axis through the
//! ball's centre, that touches the ball from inside. Where two picked arcs join, nothing else
//! ends but the ball's own seam or another rim of the ball that touches there
//! ([`rims_touch`]).
//!
//! **Not taken here**, and blended or refused as before: a chamfer, a circle of which an arc is
//! not picked or that still has a straight edge to another face, a round that does not fit the
//! ball, and one whose region would change a face that is neither beside the picks nor beside
//! the rounds they end on.

use scx_base::error::ErrorKind;
use scx_boolean::{BooleanError, BooleanOp, boolean};
use scx_brep::op::{Cx, Done};
use scx_brep::{Brep, Changes, EdgeId, EdgeShape, Entity, FaceId, FaceSide, Origin};
use scx_curve::Curve;
use scx_make::sphere;
use scx_num::budget::{Budget, Stop};
use scx_num::fmath;
use scx_num::frame::{Frame, Sense};
use scx_num::units::Accuracy;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::blend::Section;
use scx_surface::{Sphere, Surface};

use crate::cone_flat::{Region, runs_beside, taken_off};
use crate::corner::BlendOptions;
use crate::crease::{CreaseError, Nets, half_of, rims_touch, unit};
use crate::insert::reported;
use crate::keep_features::operand_origins;
use crate::plan::convex;
use crate::straight_on::{noted, reading};
use crate::touching_faces::outward;
use crate::{BlendAsk, Blended, InsertError, MadeFace, PlanError, Size};

/// A rim circle of a ball, asked whole as far as it is left.
struct Rim {
    /// The ball's frame, radius and centre.
    ball: Sphere,
    /// The plane face, its unit normal out of the part and a point of it.
    top: FaceId,
    out: Vec3,
    at: Point3,
    edges: Vec<EdgeId>,
    round: f64,
    ask: usize,
    /// The faces the region may change: those beside the picks and beside the rounds they end on.
    may: Vec<FaceId>,
}

fn surface(body: &Brep, f: FaceId) -> Option<&Surface> {
    body.face(f).map(scx_brep::Face::surface)
}

fn beside(body: &Brep, e: EdgeId) -> Vec<FaceId> {
    body.edge(e)
        .map_or_else(Vec::new, |e| e.fins().map(|f| f.face).collect())
}

/// Whether two balls are one within `zone`.
fn one(a: &Sphere, b: &Sphere, zone: f64) -> bool {
    a.frame().origin().distance(b.frame().origin()) <= zone
        && (a.radius().mm() - b.radius().mm()).abs() <= zone
}

/// Whether the face `f` is the round of a rim of `ball`: a torus about an axis through the ball's
/// centre whose tube touches the ball from inside, within `zone`.
fn rounds_a_rim(body: &Brep, f: FaceId, ball: &Sphere, zone: f64) -> bool {
    let Some(Surface::Torus(t)) = surface(body, f) else {
        return false;
    };
    let w = t.frame().origin() - ball.frame().origin();
    let z = Vec3::from(t.frame().z());
    let up = w.dot(z);
    let deep = fmath::hypot(up, t.major().mm());
    (w - z * up).length() <= zone && (deep + t.minor().mm() - ball.radius().mm()).abs() <= zone
}

/// The picks of `asks` by their plane face; `None` where one is not a circular round of an arc
/// between a plane and a ball that holds the part, and where an ask has no edge, which is refused
/// by name as anywhere else ([`PlanError::NoEdges`]).
fn picks(body: &Brep, asks: &[BlendAsk], zone: f64) -> Option<Vec<Rim>> {
    let mut rims: Vec<Rim> = Vec::new();
    for (ask, a) in asks.iter().enumerate() {
        let (Size::Radius(r), Section::Circle) = (&a.size, a.section) else {
            return None;
        };
        let round = r.mm();
        if a.edges.is_empty() || !(round > 0.0 && round.is_finite()) {
            return None;
        }
        for &e in &a.edges {
            let EdgeShape::Curve {
                curve: Curve::Circle(_),
                ..
            } = body.edge(e)?.shape()
            else {
                return None;
            };
            let [f, g] = beside(body, e)[..] else {
                return None;
            };
            let (top, wall, ball) = match (surface(body, f)?, surface(body, g)?) {
                (Surface::Plane(_), Surface::Sphere(s)) => (f, g, *s),
                (Surface::Sphere(s), Surface::Plane(_)) => (g, f, *s),
                _ => return None,
            };
            // the part is inside the ball where the side its normal points to is not solid
            let front = body.face(wall)?.shell(FaceSide::Front).region().is_solid();
            if front != (ball.sense() == Sense::Reversed) {
                return None;
            }
            match rims.iter_mut().find(|x| x.top == top) {
                Some(x) if x.ask == ask && one(&x.ball, &ball, zone) => {
                    x.edges.push(e);
                    x.may.push(wall);
                }
                Some(_) => return None,
                None => rims.push(Rim {
                    ball,
                    top,
                    out: Vec3::ZERO,
                    at: Point3::new(0.0, 0.0, 0.0),
                    edges: vec![e],
                    round,
                    ask,
                    may: vec![top, wall],
                }),
            }
        }
    }
    Some(rims)
}

/// Whether the loop of `rim`'s plane face that holds its picks is made of them and of edges to
/// rounds of the same ball, each noted in `rim.may` with the faces beside it; with it whether
/// there is such an edge. `None` where it is made of anything else.
fn left_of(body: &Brep, rim: &mut Rim, nets: &Nets, zone: f64) -> Option<bool> {
    let mut held = body
        .face(rim.top)?
        .loops()
        .filter(|l| l.uses().any(|u| rim.edges.contains(&u.record().edge)));
    let (Some(l), None) = (held.next(), held.next()) else {
        return None;
    };
    let uses: Vec<EdgeId> = l.uses().map(|u| u.record().edge).collect();
    if !rim.edges.iter().all(|e| uses.contains(e)) {
        return None;
    }
    let mut met = false;
    for &e in uses.iter().filter(|e| !rim.edges.contains(e)) {
        let round = beside(body, e).into_iter().find(|f| *f != rim.top)?;
        if !rounds_a_rim(body, round, &rim.ball, zone) {
            return None;
        }
        met = true;
        for u in body.face(round)?.uses() {
            rim.may.extend(beside(body, u.record().edge));
        }
    }
    // where two arcs join, nothing ends but the ball's own seam or a rim that touches there
    for &e in &rim.edges {
        for v in body.edge(e)?.ends() {
            let ends: Vec<EdgeId> = body.vertex(v)?.edges().map(scx_brep::Edge::id).collect();
            if ends
                .iter()
                .any(|x| uses.contains(x) && !rim.edges.contains(x))
            {
                continue;
            }
            let seam = |x: &EdgeId| {
                rim.edges.contains(x)
                    || beside(body, *x).iter().all(|f| {
                        matches!(surface(body, *f), Some(Surface::Sphere(s)) if one(s, &rim.ball, zone))
                    })
            };
            if !ends.iter().all(seam) {
                let [f, g] = rims_touch(body, nets, v, zone)?;
                rim.may.extend([f, g]);
            }
        }
    }
    Some(met)
}

/// The rims `asks` picks, where the rounds of other rims have run over at least one of them
/// (module docs); `None` anywhere else.
///
/// # Errors
///
/// A spent budget or a stop.
fn plan(
    body: &Brep,
    asks: &[BlendAsk],
    acc: Accuracy,
    budget: &mut Budget,
    stop: &Stop,
) -> Result<Option<Vec<Rim>>, PlanError> {
    let zone = body.resolution().zone().mm();
    let Some(mut rims) = picks(body, asks, zone) else {
        return Ok(None);
    };
    let nets = Nets::new(false);
    let mut any = false;
    for rim in &mut rims {
        stop.check().map_err(|_| PlanError::Stopped)?;
        budget.charge(1).map_err(PlanError::Exhausted)?;
        match left_of(body, rim, &nets, zone) {
            Some(met) => any |= met,
            None => return Ok(None),
        }
    }
    if !any {
        return Ok(None);
    }
    for rim in &mut rims {
        let Some((plane, out)) = outward(body, rim.top, acc, budget, stop)? else {
            return Ok(None);
        };
        (rim.out, rim.at) = (out, plane.frame().origin());
        for &e in &rim.edges {
            if !convex(body, e, rim.round, budget, stop)? {
                return Ok(None);
            }
        }
    }
    Ok(Some(rims))
}

/// The ball cut by `rim`'s plane, its poles on the rim's axis, and the rim's edges on it, the work
/// noted in the scratch.
fn cap(rim: &Rim, cx: &mut Cx<'_>) -> Result<(Brep, Vec<EdgeId>), CreaseError> {
    let centre = rim.ball.frame().origin();
    // the ball's own seam direction, or its pole where the rim's axis is along that
    let [x, z] = [rim.ball.frame().x(), rim.ball.frame().z()].map(Vec3::from);
    let along = [x, z]
        .map(|d| d - rim.out * d.dot(rim.out))
        .into_iter()
        .max_by(|a, b| a.length().total_cmp(&b.length()))
        .and_then(unit)
        .ok_or(CreaseError::NoRound)?;
    let frame = Frame::new(centre, rim.out, along).ok_or(CreaseError::NoRound)?;
    let ball = sphere(&frame, rim.ball.radius(), cx)
        .map_err(CreaseError::Make)?
        .body;
    let foot = centre + rim.out * (rim.at - centre).dot(rim.out);
    let big = 4.0 * rim.ball.radius().mm();
    let half = |cx: &mut Cx<'_>| half_of(&ball, foot, -rim.out, along, big, cx);
    let since = cx.scratch.charged();
    let cut = noted(since, cx, half, |d| d.report.work)?.body;
    let edges = cut
        .edges()
        .filter(|e| {
            e.fins()
                .any(|f| matches!(surface(&cut, f.face), Some(Surface::Plane(_))))
        })
        .map(scx_brep::Edge::id)
        .collect();
    Ok((cut, edges))
}

/// Whether an error is no answer about the shape: a spent budget, a stop or a defect.
const fn ends(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::Exhausted | ErrorKind::Cancelled | ErrorKind::Defect
    )
}

/// What `rim`'s round takes off the ball, the work noted in the scratch; `None` where it does not
/// fit it.
///
/// # Errors
///
/// A spent budget, a stop or a defect.
fn region(rim: &Rim, chain: usize, cx: &mut Cx<'_>) -> Result<Option<Region>, InsertError> {
    let made = cap(rim, cx)
        .map_err(|cause| InsertError::Crease { chain, cause })
        .and_then(|(whole, edges)| taken_off(&whole, edges, rim.round, chain, cx));
    match made {
        Ok(r) => Ok(Some(r)),
        Err(e) if ends(e.kind()) => Err(e),
        Err(_) => Ok(None),
    }
}

/// Whether `changes` changed a face of `body` outside `may`, or left a face of a region that is
/// not its round.
fn strayed(body: &Brep, may: &[FaceId], changes: &Changes) -> bool {
    let faces = &changes.faces;
    faces
        .created
        .iter()
        .any(|(_, os)| os.as_slice().iter().all(|o| *o == Origin::Free))
        || (faces.replaced.iter().map(|(f, _)| *f))
            .chain(faces.removed.iter().copied())
            .any(|f| body.face(f).is_some() && !may.contains(&f))
}

/// `asks` blended where they round rims of a ball that the rounds of other rims have run over
/// (module docs); `None`, nothing built, anywhere else and where a setback or a swept turn is
/// asked. All of it is on one budget, noted in the scratch step by step, and the report states it.
///
/// # Errors
///
/// A spent budget, a stop or a defect.
// perf: issue 2585: one round on a plain ball and three Booleans a rim, on picks that end on
// another rim's round only; elsewhere one look at the picks' surfaces and their loops
pub(crate) fn first(
    body: &Brep,
    asks: &[BlendAsk],
    opts: &BlendOptions,
    cx: &mut Cx<'_>,
) -> Result<Option<Blended>, InsertError> {
    if !opts.setbacks.is_empty() || opts.any_swept() {
        return Ok(None);
    }
    let Some(acc) = Accuracy::new(cx.doc.resolution().approx()) else {
        return Ok(None);
    };
    let since = cx.scratch.charged();
    let planned = reading(since, cx, |budget, cx| {
        plan(body, asks, acc, budget, cx.stop).map_err(InsertError::Plan)
    });
    let Some(rims) = planned? else {
        return Ok(None);
    };
    let may: Vec<FaceId> = rims.iter().flat_map(|r| r.may.iter().copied()).collect();
    let mut at = body.clone();
    let mut changes = Changes::default();
    let mut blends = Vec::with_capacity(rims.len());
    for (chain, rim) in rims.iter().enumerate() {
        let taken = |cx: &mut Cx<'_>| region(rim, chain, cx);
        let work = |r: &Option<Region>| r.as_ref().map_or(0, |r| r.work);
        let Some(region) = noted(since, cx, taken, work)? else {
            return Ok(None);
        };
        let less = |cx: &mut Cx<'_>| boolean(&at, &region.body, BooleanOp::Subtract, cx);
        let cut = match noted(since, cx, less, |d| d.report.work) {
            Ok(cut) => cut,
            Err(e) if ends(BooleanError::kind(&e)) => {
                return Err(InsertError::Crease {
                    chain,
                    cause: CreaseError::Boolean(e),
                });
            }
            Err(_) => return Ok(None),
        };
        let mapped = operand_origins(cut.changes, |e| match e {
            Entity::Face(f) if f == region.round => {
                rim.edges.iter().map(|e| Origin::Edge(*e)).collect()
            }
            _ => vec![Origin::Free],
        });
        changes = if chain == 0 {
            mapped
        } else {
            changes.then(mapped, &cut.body, |o| o)
        };
        if strayed(body, &may, &changes) {
            return Ok(None);
        }
        at = cut.body;
        blends.push(region.blend);
    }
    let mut made = Vec::new();
    for (chain, (rim, blend)) in rims.iter().zip(&blends).enumerate() {
        for &edge in &rim.edges {
            let on: Vec<FaceId> = changes
                .faces
                .created
                .iter()
                .filter(|(f, os)| {
                    os.contains(Origin::Edge(edge)) && runs_beside(body, &at, edge, *f)
                })
                .map(|(f, _)| *f)
                .collect();
            // a pick that leaves no face of its own is not this case
            if on.is_empty() {
                return Ok(None);
            }
            made.extend(on.into_iter().map(|face| MadeFace {
                face,
                edge,
                chain,
                ask: rim.ask,
                blend: blend.clone(),
            }));
        }
    }
    reading(since, cx, |budget, cx| {
        crate::room::room(&at, &changes, &made, &[], budget, cx)
    })?;
    let report = reported(&at, cx.scratch.charged().saturating_sub(since));
    Ok(Some(Blended::new(
        Done::new(at, changes, report),
        made,
        Vec::new(),
    )))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use scx_boolean::{Incidences, boolean_given};
    use scx_brep::Document;
    use scx_brep::op::{NoTrace, Scratch, Settings};
    use scx_num::units::Length;

    use super::*;

    /// What `f` gives on a scratch of its own, with what it spent: noted there, or stated as `work`.
    fn alone<T>(f: impl FnOnce(&mut Cx<'_>) -> T, work: impl FnOnce(&T) -> u64) -> (T, u64) {
        let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
        let mut scratch = Scratch::new();
        let made = f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace));
        let work = work(&made).max(scratch.charged());
        (made, work)
    }

    fn ask(edges: Vec<EdgeId>) -> [BlendAsk; 1] {
        [BlendAsk {
            edges,
            size: Size::Radius(Length::from_mm(1.0)),
            section: Section::Circle,
        }]
    }

    /// The rims of `b` on its two planes `y = 10` and `z = 10`, as far as they are left.
    fn rims(b: &Brep) -> [Vec<EdgeId>; 2] {
        [Vec3::Y, Vec3::Z].map(|n| {
            let flat = |f: FaceId| {
                matches!(surface(b, f), Some(Surface::Plane(p)) if Vec3::from(p.frame().z()).dot(n).abs() > 0.5)
            };
            let round = |f: FaceId| matches!(surface(b, f), Some(Surface::Sphere(_)));
            b.edges()
                .filter(|e| e.fins().any(|f| flat(f.face)) && e.fins().any(|f| round(f.face)))
                .map(scx_brep::Edge::id)
                .collect()
        })
    }

    /// The report and the scratch state every step: the plan, the ball and its cut, the round and
    /// what it takes off, the cut of the body, and the check of the room, each measured by itself.
    #[test]
    fn every_step_is_in_the_report() {
        let mm = Length::from_mm;
        let (one, _) = alone(
            |cx| {
                let at = Point3::new(-20.0, -20.0, -20.0);
                let at = Frame::new(at, Vec3::Z, Vec3::X).unwrap();
                let block = scx_make::block(&at, [40.0, 30.0, 30.0].map(mm), cx).unwrap();
                let ball = sphere(&Frame::WORLD, mm(200.0_f64.sqrt()), cx).unwrap();
                let both = boolean(&block.body, &ball.body, BooleanOp::Intersect, cx).unwrap();
                let first = ask(rims(&both.body)[0].clone());
                crate::blend(&both.body, &first, cx).unwrap().done.body
            },
            |_| 0,
        );
        let asks = ask(rims(&one)[1].clone());
        assert!(!asks[0].edges.is_empty());
        let mut charged = 0;
        let (done, _) = alone(
            |cx| {
                let done = first(&one, &asks, &BlendOptions::default(), cx)
                    .unwrap()
                    .unwrap();
                charged = cx.scratch.charged();
                done
            },
            |_| 0,
        );
        let work = done.done.report.work;
        assert_eq!(work, charged);

        let acc = Accuracy::new(one.resolution().approx()).unwrap();
        let mut planning = Budget::unlimited();
        let found = plan(&one, &asks, acc, &mut planning, &Stop::new()).unwrap();
        let [rim] = &found.unwrap()[..] else {
            panic!("one rim");
        };
        // the ball cut by the rim's plane, as `cap` makes it: the cut alone is a Boolean's work
        let ((cap, edges), halved) = alone(|cx| cap(rim, cx).unwrap(), |_| 0);
        let ball = |cx: &mut Cx<'_>| sphere(&Frame::WORLD, rim.ball.radius(), cx).unwrap();
        let (ball, _) = alone(ball, |_| 0);
        let half = |cx: &mut Cx<'_>| {
            let foot = Point3::ORIGIN + rim.out * 10.0;
            half_of(&ball.body, foot, -rim.out, Vec3::X, 60.0, cx).unwrap()
        };
        let (_, least) = alone(half, |d| d.report.work);
        assert!(least > 0 && halved >= least, "{halved} of {least}");
        let one_ask = ask(edges.clone());
        let opts = BlendOptions::default();
        let earlier = crate::plan::Earlier::default();
        let (rounded, blended) = alone(
            |cx| crate::insert::blend_past_touching(&cap, &one_ask, &opts, earlier, cx).unwrap(),
            |d| d.done.report.work,
        );
        let (_, taken) = alone(
            |cx| {
                let (from, none) = (&rounded.done.body, Incidences::NONE);
                boolean_given(&cap, from, BooleanOp::Subtract, &none, cx).unwrap()
            },
            |d| d.report.work,
        );
        let (region, all) = alone(|cx| taken_off(&cap, edges, 1.0, 0, cx).unwrap(), |r| r.work);
        assert_eq!(all, blended + taken);
        let (_, cut) = alone(
            |cx| boolean(&one, &region.body, BooleanOp::Subtract, cx).unwrap(),
            |d| d.report.work,
        );
        let mut room = Budget::unlimited();
        let (at, changes, made) = (&done.done.body, &done.done.changes, &done.made);
        alone(
            |cx| crate::room::room(at, changes, made, &[], &mut room, cx).unwrap(),
            |()| 0,
        );
        assert!(room.used() > 0);
        assert_eq!(work, planning.used() + halved + all + cut + room.used());
    }
}
