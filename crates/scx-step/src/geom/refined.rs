// Written for solidcorex. Apache-2.0.
//! Read conversion of ISO 10303-42 locally refined splines (#939).
//!
//! Each term is a product of local functions with a point, a scale factor and a weight. Exact knot
//! insertion writes every function in the ordinary basis of one common grid ([`basis`]), also one
//! that crosses a T, and the products are added up there in homogeneous coordinates. The same
//! rule reads all five kinds of refinement that the schema names, as all have the same attributes:
//! the scaled functions have to add up to exactly one. What a kind promises beyond that is not asked.
//! This is coefficient conversion, with no fitting or plane recognition here.

use std::sync::Arc;

use scx_num::budget::Exhausted;
use scx_num::rational::{Rational as Q, Refusal};
use scx_num::units::{Accuracy, Length};
use scx_p21::part42::geom::{BSplineSurface, KnotSpec, Logical, P3, Surface, SurfaceForm};
use scx_p21::part42::read::Reader;
use scx_p21::{Exchange, Instance, Param};

use super::Recognize;
use crate::{BuildError, LocalSplineFault as Fault, Note};
use basis::{Axis, Grid, LOCAL_FUNCTION};

mod basis;

pub(crate) const LOCAL: &str = "LOCALLY_REFINED_SPLINE_SURFACE";
pub(crate) const RATIONAL: &str = "RATIONAL_LOCALLY_REFINED_SPLINE_SURFACE";
// Bound storage AND work: a small number of long supports can cover the entire grid.
const MAX_NODES: usize = 4096;
const MAX_PRODUCTS: usize = 65_536;

/// The components of a complex instance besides the local ones, each with its number of attributes.
const ABOVE: [(&str, usize); 4] = [
    ("BOUNDED_SURFACE", 0),
    ("GEOMETRIC_REPRESENTATION_ITEM", 0),
    ("REPRESENTATION_ITEM", 1),
    ("SURFACE", 0),
];
const KINDS: [&str; 5] = [
    "ANALYSIS_SUITABLE_T_SPLINE",
    "HIERARCHICAL_B_SPLINE",
    "LR_B_SPLINE",
    "SEMI_STANDARD_T_SPLINE",
    "STANDARD_T_SPLINE",
];

type Result<T> = core::result::Result<T, Fault>;

/// Why an expansion ended without a surface.
#[derive(Debug)]
enum Halt {
    Fault(Fault),
    Exhausted(Exhausted),
    Cancelled,
}

impl From<Fault> for Halt {
    fn from(why: Fault) -> Self {
        Self::Fault(why)
    }
}

impl From<Refusal> for Halt {
    fn from(why: Refusal) -> Self {
        Self::Fault(why.into())
    }
}

impl From<Refusal> for Fault {
    fn from(_: Refusal) -> Self {
        Self::Rounding
    }
}

/// A complex instance can start with `BOUNDED_SURFACE`. Its local basis
/// matters to the read report even when the build must refuse it.
pub(crate) fn is_local(e: &Instance) -> bool {
    e.records()
        .iter()
        .any(|r| matches!(r.name.as_str(), LOCAL | RATIONAL))
}

/// Read the direct surface of a face. An unsupported local form must never
/// fall through to a simpler record in the same instance.
pub(crate) fn on_face(
    ex: &Exchange,
    reader: &mut Reader<'_>,
    face: u64,
    surface: u64,
    rec: &mut Recognize<'_>,
) -> core::result::Result<(Arc<Surface>, Option<Note>), BuildError> {
    let local = |id| ex.get(id).filter(|e| is_local(e));
    let (surface, e, wrapped) = if let Some(e) = local(surface) {
        (surface, e, false)
    } else {
        // A trim, offset or replica can hide a local basis. Keep its actual
        // type and the owning face in the refusal even in that case.
        let error = match reader.surface(surface) {
            Ok(s) => return Ok((s, None)),
            Err(error) => error,
        };
        let Some((id, e)) = error.innermost().id().and_then(|id| Some((id, local(id)?))) else {
            return Err(error.within(face).into());
        };
        (id, e, true)
    };
    let rational = e.has(RATIONAL);
    let form = e
        .record(LOCAL)
        .unwrap_or_else(|| e.params())
        .get(if e.is_complex() { 7 } else { 8 })
        .and_then(Param::as_enum)
        .unwrap_or("unknown");
    let fail = |cause| BuildError::LocalSpline {
        face,
        surface,
        entity_name: if rational { RATIONAL } else { LOCAL },
        form: form.chars().take(80).collect(),
        cause,
    };
    if wrapped || !KINDS.contains(&form) {
        return Err(fail(Fault::Unsupported));
    }
    let (own, weights) = attributes(e).map_err(fail)?;
    let input = Input::read(own, weights).map_err(fail)?;
    let (b, grid, moved) = input.expand(ex, reader, rec).map_err(|halt| match halt {
        Halt::Fault(cause) => fail(cause),
        Halt::Exhausted(why) => BuildError::Exhausted(why),
        Halt::Cancelled => BuildError::Cancelled,
    })?;
    let loss = Note::LocalRefinementLost {
        face,
        surface,
        grid,
        moved,
    };
    Ok((Arc::new(Surface::BSpline(Box::new(b))), Some(loss)))
}

pub(crate) fn rounding(note: Option<Note>) -> f64 {
    match note {
        Some(Note::LocalRefinementLost { moved, .. }) => moved,
        _ => 0.0,
    }
}

/// Do not spend the rounding allowance a second time on plane recognition.
pub(crate) fn remaining<'a>(rec: &'a mut Recognize<'_>, moved: f64) -> Recognize<'a> {
    let accuracy = if moved == 0.0 {
        rec.accuracy
    } else {
        let left = (rec.accuracy.length().mm() - moved).next_down().max(0.0);
        Accuracy::new(Length::from_mm(left)).unwrap_or(Accuracy::ZERO)
    };
    Recognize {
        accuracy,
        hull: rec.hull.as_deref_mut(),
        budget: rec.budget,
        stop: rec.stop,
    }
}

pub(crate) fn combined(deviation: Length, moved: f64) -> Length {
    if moved == 0.0 {
        return deviation;
    }
    if deviation == Length::ZERO {
        return Length::from_mm(moved);
    }
    Length::from_mm((deviation.mm() + moved).next_up())
}

fn work([u, v]: [usize; 2], terms: usize) -> Result<u64> {
    if u < 2 || v < 2 {
        return Err(Fault::Support);
    }
    let n = u
        .checked_mul(v)
        .filter(|&n| n <= MAX_NODES)
        .ok_or(Fault::Size)?;
    let products = n
        .checked_mul(terms)
        .filter(|&n| n <= MAX_PRODUCTS)
        .ok_or(Fault::Size)?;
    Ok(products as u64)
}

fn list(p: &Param) -> Result<&[Param]> {
    p.as_list().ok_or(Fault::Support)
}

fn number(p: &Param) -> Result<f64> {
    p.as_f64().ok_or(Fault::Support)
}

fn local_function<'a>(ex: &'a Exchange, p: &Param) -> Result<&'a Instance> {
    let e = p.as_ref_id().and_then(|id| ex.get(id));
    e.filter(|e| e.has(LOCAL_FUNCTION)).ok_or(Fault::Support)
}

/// The attributes the patch `e` has of its own, without its name, and the weights of a rational one.
/// Every component of a complex instance is looked at, in any order: another one could say something
/// else about the surface, and is not passed over.
fn attributes(e: &Instance) -> Result<(&[Param], Option<&Param>)> {
    if !e.is_complex() {
        let own = e.params().get(1..).ok_or(Fault::Support)?;
        return match own.split_last() {
            Some((weights, own)) if e.name() == RATIONAL => Ok((own, Some(weights))),
            _ => Ok((own, None)),
        };
    }
    let (mut own, mut weights) = (None, None);
    let mut seen = Vec::with_capacity(ABOVE.len() + 2);
    for r in e.records() {
        let name = r.name.as_str();
        if seen.contains(&name) {
            return Err(Fault::Support);
        }
        match name {
            LOCAL => own = Some(r.params.as_slice()),
            RATIONAL => {
                let [w] = r.params.as_slice() else {
                    return Err(Fault::Support);
                };
                weights = Some(w);
            }
            _ => match ABOVE.iter().find(|(known, _)| *known == name) {
                None => return Err(Fault::Unsupported),
                Some((_, n)) if r.params.len() != *n => return Err(Fault::Support),
                Some(_) => {}
            },
        }
        seen.push(name);
    }
    Ok((own.ok_or(Fault::Support)?, weights))
}

/// What the patch has along one axis. The lists are borrowed until their lengths and the product
/// have been checked.
struct Along<'a> {
    functions: &'a [Param],
    knots: &'a [Param],
    domain: &'a Param,
    closed: Logical,
}

struct Input<'a> {
    axes: [Along<'a>; 2],
    controls: &'a [Param],
    scales: &'a [Param],
    weights: Option<&'a [Param]>,
}

impl<'a> Input<'a> {
    fn read(own: &'a [Param], weights: Option<&'a Param>) -> Result<Self> {
        let [
            u_functions,
            v_functions,
            u_knots,
            v_knots,
            points,
            scales,
            independent,
            _,
            crosses,
            u_closed,
            v_closed,
            domain,
        ] = own
        else {
            return Err(Fault::Support);
        };
        if !matches!(
            independent.as_enum(),
            Some("INDEPENDENT" | "NOT_INDEPENDENT" | "NOT_TESTED")
        ) || !matches!(crosses.as_enum(), Some("F" | "U"))
        {
            return Err(Fault::Unsupported);
        }
        let [du, dv] = list(domain)? else {
            return Err(Fault::Support);
        };
        let input = Self {
            axes: [
                Along::read(u_functions, u_knots, du, u_closed)?,
                Along::read(v_functions, v_knots, dv, v_closed)?,
            ],
            controls: list(points)?,
            scales: list(scales)?,
            weights: weights.map(list).transpose()?,
        };
        let n = input.controls.len();
        let [u, v] = &input.axes;
        if n < 4
            || [u.functions.len(), v.functions.len(), input.scales.len()] != [n; 3]
            || input.weights.is_some_and(|w| w.len() != n)
        {
            return Err(Fault::Support);
        }
        Ok(input)
    }

    /// The ordinary spline on the common grid, the size of the grid, and how far (mm) the rounding of
    /// its numbers moves the patch at most.
    fn expand(
        &self,
        ex: &Exchange,
        reader: &Reader<'_>,
        rec: &mut Recognize<'_>,
    ) -> core::result::Result<(BSplineSurface, [usize; 2], f64), Halt> {
        // The knots of the file are fewer than those of the grid where the domain has them all. So the
        // lists are bounded by it before the terms are walked, and the grid with all repetitions
        // before it is allocated.
        let terms = self.controls.len();
        let least = work(self.axes.each_ref().map(|a| a.knots.len()), terms)?;
        if rec.stop.is_set() {
            return Err(Halt::Cancelled);
        }
        rec.budget.charge(least).map_err(Halt::Exhausted)?;
        let [u, v] = &self.axes;
        let [mut u_axis, mut v_axis] = [u.axis(ex)?, v.axis(ex)?];
        for (fu, fv) in u.functions.iter().zip(v.functions) {
            if rec.stop.is_set() {
                return Err(Halt::Cancelled);
            }
            u_axis.include(local_function(ex, fu)?)?;
            v_axis.include(local_function(ex, fv)?)?;
        }
        let size @ [rows, cols] = [u_axis.count, v_axis.count];
        let all = work(size, terms)?;
        let more = all.saturating_sub(least);
        rec.budget.charge(more).map_err(Halt::Exhausted)?;
        let (u_grid, v_grid) = (u_axis.grid()?, v_axis.grid()?);

        let mut net = vec![vec![Node::empty(); cols]; rows];
        let functions = u.functions.iter().zip(v.functions);
        // A truncated function must be given by its surviving products. Add
        // every term, even if it shares a point or a support with another.
        for (i, ((fu, fv), (point, scale))) in functions
            .zip(self.controls.iter().zip(self.scales))
            .enumerate()
        {
            if rec.stop.is_set() {
                return Err(Halt::Cancelled);
            }
            let scale = number(scale)?;
            if !(0.0 < scale && scale <= 1.0) {
                return Err(Fault::Scaling.into());
            }
            let w = match self.weights {
                None => 1.0,
                Some(weights) => number(weights.get(i).ok_or(Fault::Support)?)?,
            };
            if w <= 0.0 {
                return Err(Fault::Weight.into());
            }
            let point = point.as_ref_id().ok_or(Fault::Support)?;
            let point = reader.point(point).map_err(|_| Fault::Support)?;
            let us = along(&u_grid, local_function(ex, fu)?, rec)?;
            let vs = along(&v_grid, local_function(ex, fv)?, rec)?;
            let (scale, weight) = (Q::from_f64(scale)?, Q::from_f64(w)?);
            for (row, a) in net.iter_mut().zip(us) {
                if a.is_zero() {
                    continue;
                }
                let factor = a.try_mul(&scale)?;
                for (node, b) in row.iter_mut().zip(&vs) {
                    if !b.is_zero() {
                        pay(rec, node.growth())?;
                        node.add(&factor.try_mul(b)?, &weight, point)?;
                    }
                }
            }
        }
        let mut change = Change::default();
        let mut points = Vec::with_capacity(rows);
        let mut weights = Vec::with_capacity(rows);
        for row in net {
            let (mut ps, mut ws) = (Vec::with_capacity(cols), Vec::with_capacity(cols));
            for node in row {
                pay(rec, FINISH * node.growth())?;
                let (p, w) = node.finish(&mut change)?;
                ps.push(p);
                ws.push(w);
            }
            points.push(ps);
            weights.push(ws);
        }
        let moved = change.bound(&points)?;
        if moved > rec.accuracy.length().mm() {
            return Err(Fault::Rounding.into());
        }
        let surface = BSplineSurface {
            u_degree: u_grid.degree(),
            v_degree: v_grid.degree(),
            points,
            weights: self.weights.map(|_| weights),
            u_multiplicities: u_grid.mult,
            v_multiplicities: v_grid.mult,
            u_knots: u_grid.knots,
            v_knots: v_grid.knots,
            form: SurfaceForm::Unspecified,
            knot_spec: KnotSpec::Unspecified,
            u_closed: u.closed,
            v_closed: v.closed,
            self_intersect: Logical::Unknown,
        };
        Ok((surface, size, moved))
    }
}

impl<'a> Along<'a> {
    fn read(
        functions: &'a Param,
        knots: &'a Param,
        domain: &'a Param,
        closed: &Param,
    ) -> Result<Self> {
        Ok(Self {
            functions: list(functions)?,
            knots: list(knots)?,
            domain,
            closed: match closed.as_enum() {
                Some("T") => Logical::True,
                Some("F") => Logical::False,
                Some("U") => Logical::Unknown,
                _ => return Err(Fault::Support),
            },
        })
    }

    fn axis(&self, ex: &Exchange) -> Result<Axis> {
        let first = self.functions.first().ok_or(Fault::Support)?;
        Axis::new(self.knots, self.domain, local_function(ex, first)?)
    }
}

#[derive(Clone)]
struct Node {
    sum: Q,
    xyz: [Q; 3],
    weight: Q,
}

/// The coefficients of `e` on `grid`: what the long ones cost is paid as they are made, and so are the
/// many steps of a high degree.
fn along(grid: &Grid, e: &Instance, rec: &mut Recognize<'_>) -> core::result::Result<Vec<Q>, Halt> {
    let (high, mut steps) = (grid.degree() > 3, 0_u64);
    grid.coefficients(e, |c| {
        steps += 1;
        let step = high && steps.is_multiple_of(STEPS);
        pay(rec, long(c.bits()) + u64::from(step))
    })
}

/// What arithmetic on a number of so many bits costs beyond the unit paid: the time grows with
/// the square of its length.
fn long(bits: usize) -> u64 {
    let words = bits as u64 / 128;
    words * words / 64
}

/// Charge the work of a node or a coefficient beyond the one unit paid for each term of a node
/// before the start. One row of the grid can hold half of all nodes, so each asks for the stop.
fn pay(rec: &mut Recognize<'_>, units: u64) -> core::result::Result<(), Halt> {
    if rec.stop.is_set() {
        return Err(Halt::Cancelled);
    }
    if units == 0 {
        return Ok(());
    }
    rec.budget.charge(units).map_err(Halt::Exhausted)
}

// A node is finished with about four times the arithmetic of adding a term to it.
const FINISH: u64 = 4;
// Steps of a coefficient that one unit pays for.
const STEPS: u64 = 8;

impl Node {
    /// What the next term costs beyond its one unit. Terms whose knots share no factor make the
    /// exact sums longer and longer ([`long`]).
    fn growth(&self) -> u64 {
        // The sum can come out short while the coordinates stay long.
        let all = [&self.sum, &self.weight].into_iter().chain(&self.xyz);
        all.map(Q::bits).max().map_or(0, long)
    }

    fn empty() -> Self {
        Self {
            sum: Q::zero(),
            xyz: std::array::from_fn(|_| Q::zero()),
            weight: Q::zero(),
        }
    }

    fn add(&mut self, scale: &Q, w: &Q, p: P3) -> Result<()> {
        self.sum = self.sum.try_add(scale)?;
        let weighted = scale.try_mul(w)?;
        self.weight = self.weight.try_add(&weighted)?;
        for (x, y) in self.xyz.iter_mut().zip(p) {
            *x = x.try_add(&weighted.try_mul(&Q::from_f64(y)?)?)?;
        }
        Ok(())
    }

    /// The point and the weight as they are stored. All coefficients of the scaled sum must be exactly
    /// one: the common tensor basis then proves unity everywhere. What rounding does goes to `change`,
    /// of both P and the product W*P that `NurbsSurface::new` stores.
    fn finish(self, change: &mut Change) -> Result<(P3, f64)> {
        if self.sum != Q::one() {
            return Err(Fault::Scaling);
        }
        if self.weight.signum() <= 0 {
            return Err(Fault::Weight);
        }
        let w = self.weight.to_f64_approx();
        let weight = Q::from_f64(w)?;
        if weight.signum() <= 0 {
            return Err(Fault::Rounding);
        }
        let off = weight.try_sub(&self.weight)?.try_div(&self.weight)?;
        change.weights = change.weights.max(above(&off, 1)?);
        let mut p = [0.0; 3];
        for (out, x) in p.iter_mut().zip(self.xyz) {
            let exact = x.try_div(&self.weight)?;
            *out = exact.to_f64_approx();
            let stored = Q::from_f64(*out * w)?.try_div(&weight)?;
            for y in [Q::from_f64(*out)?, stored] {
                // Three times the largest component bounds the Euclidean norm.
                let error = above(&exact.try_sub(&y)?, 3)?;
                change.points = change.points.max(error);
            }
        }
        Ok((p, w))
    }
}

/// What the rounding of the net does to the patch.
#[derive(Default)]
struct Change {
    /// How far (mm) a point is moved at most.
    points: f64,
    /// By what part of itself a weight is changed at most.
    weights: f64,
}

impl Change {
    /// How far (mm) the patch is moved at most, with its `points` as stored.
    ///
    /// The patch is a mean of its points everywhere, each with a positive share. So it moves no farther
    /// than the points do where the shares stay. A weight that is changed by a part e of itself changes
    /// the shares: the patch then moves by no more than e / (1 - e) of the distance to the farthest
    /// point, which is less than the diagonal of the box about them all.
    fn bound(&self, points: &[Vec<P3>]) -> Result<f64> {
        if self.weights == 0.0 {
            return Ok(self.points);
        }
        if self.weights > 0.25 {
            return Err(Fault::Rounding);
        }
        let mut wide = 0.0;
        for k in 0..3 {
            let along = || points.iter().flatten().filter_map(|p| p.get(k).copied());
            let low = along().fold(f64::INFINITY, f64::min);
            let high = along().fold(f64::NEG_INFINITY, f64::max);
            wide += high - low;
        }
        // The sum of the sides is no less than the diagonal, and twice e covers the rest and the
        // rounding here.
        let wide = wide + 2.0 * self.points;
        Ok((self.points + 2.0 * self.weights * wide).next_up())
    }
}

/// A number no less than `times` the size of `x`, by exact comparison.
fn above(x: &Q, times: u8) -> Result<f64> {
    if x.is_zero() {
        return Ok(0.0);
    }
    let x = x.abs();
    let bound = (f64::from(times) + 1.0) * x.to_f64_approx();
    let least = x.try_mul(&Q::from_u128(times.into()))?;
    if Q::from_f64(bound)?.try_cmp(&least)?.is_lt() {
        return Err(Fault::Rounding);
    }
    Ok(bound)
}

#[cfg(test)]
mod tests;
