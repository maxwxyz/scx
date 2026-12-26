// Written for solidcorex. Apache-2.0.
//! The tree of a solid a file gives by its construction: what its operations are done on, down to
//! the solids that are given by themselves.
//!
//! [`read()`] makes a list of the tree's nodes, each after those it is made of, so that neither the
//! read nor the build goes down a tree by calling itself. A node that several have is in it once.
//! [`build()`] makes the body of each in that order, keeps it until the last that is made of it, and
//! gives the last. `scx-boolean` does the operations.
//!
//! A file writes a plate with a thousand holes as a thousand differences, each of the one before.
//! One by one, each goes through all that is made so far again. Operations of one kind that follow
//! one another so are one for [`boolean_all`] ([`Tree::joined`]).

use std::collections::{BTreeMap, BTreeSet};

use scx_boolean::{BooleanDefect, BooleanError, BooleanOp, NoItems, boolean, boolean_all};
use scx_brep::Brep;
use scx_brep::op::{Cx, Done};
use scx_num::budget::Budget;
use scx_num::error::ErrorKind;
use scx_p21::error::{EntityCause, Limit};
use scx_p21::part42::geom::{Solid, SolidOperator};
use scx_p21::part42::read::Reader;
use scx_p21::product::{BodyKind, body_kind};
use scx_p21::{Exchange, P21Error};

use super::Plan;
use crate::assemble::Assembled;
use crate::import::{BuildError, Built, TreeFault};
use crate::units::Resolved;
use crate::{ClosedModels, ImportedBody, ShellPlan, SolidOrSheet, skeleton};

/// Most nodes read of one tree, each counted once however many are made of it.
pub const MAX_TREE_NODES: usize = 10_000;
/// Most operations of a tree that are each done on what the one before gives, those of one kind that
/// are done as one counted once.
pub const MAX_TREE_DEPTH: usize = 1_000;
/// Most work of the operations of one tree together, in the units of [`Budget`], where the caller's
/// budget leaves as much. 5,000 holes drilled one after another take half of it.
pub const MAX_TREE_WORK: u64 = 200_000_000;
/// Most nodes of a file's trees that are read again for a further tree, after the first read of
/// each, with the faces of those given by faces.
const MAX_AGAIN: usize = 1_000_000;

/// The nodes of a tree, each after those it is made of: the last is the solid.
pub(super) struct Tree {
    nodes: Vec<Node>,
}

/// A node that a body is made of.
struct Node {
    /// The entity.
    entity: u64,
    what: What,
}

/// What a node is made of: others by their place in [`Tree::nodes`].
enum What {
    /// A solid by its construction alone.
    Solid(Plan),
    /// One by its faces, in these shells.
    Shells(Vec<ShellPlan>),
    /// What an operation makes of the first and each of the others in turn, these with the entity
    /// of the operation.
    Result(SolidOperator, usize, Vec<(u64, usize)>),
    /// An operation that is done with the one that is made of it.
    Joined,
}

impl What {
    /// The nodes it is made of.
    fn operands(&self) -> impl Iterator<Item = usize> + '_ {
        let (first, rest) = match self {
            Self::Result(_, first, rest) => (Some(*first), &rest[..]),
            Self::Solid(_) | Self::Shells(_) | Self::Joined => (None, &[][..]),
        };
        first.into_iter().chain(rest.iter().map(|(_, at)| *at))
    }
}

/// The nodes read of a file's trees so far: what a further tree has of them is read again for it.
#[derive(Default)]
pub(crate) struct Met {
    nodes: BTreeSet<u64>,
    again: usize,
}

impl Met {
    /// Counts the node `#id` of the solid `#of`, before it is read: whether it was read before.
    fn count(&mut self, id: u64, of: u64) -> Result<bool, P21Error> {
        if self.nodes.insert(id) {
            return Ok(false);
        }
        self.again = self.again.saturating_add(1);
        if self.again > MAX_AGAIN {
            let limit = MAX_AGAIN;
            return Err(Limit::TooManyInstances { id: of, limit }.into());
        }
        Ok(true)
    }
}

/// What is still to be done of a tree.
enum Step {
    /// To read the node.
    Read(u64),
    /// To place it after those it is made of, which are read.
    Place(u64, Made),
}

/// What a node is made of, by entity.
enum Made {
    /// What the root of its tree is.
    Root(u64),
    Result(SolidOperator, [u64; 2]),
}

/// The tree of the solid `#id`.
///
/// # Errors
///
/// What the data has wrong, at the node that has it and within `#id`: the causes of
/// [`Reader::solid`] and [`super::planned`], and of the shells of a solid that has faces;
/// [`EntityCause::Cycle`] for a node made of itself; [`Limit::TooManyInstances`] past
/// [`MAX_TREE_NODES`], before more is read, and [`Limit::TooDeep`] past [`MAX_TREE_DEPTH`].
pub(super) fn read(
    ex: &Exchange,
    id: u64,
    context: &Resolved,
    met: &mut Met,
) -> Result<Tree, P21Error> {
    let tree = nodes(ex, id, context, met).and_then(Tree::joined);
    tree.map_err(|e| e.within(id))
}

fn nodes(ex: &Exchange, id: u64, context: &Resolved, met: &mut Met) -> Result<Tree, P21Error> {
    let mut reader = Reader::new(ex, context.units);
    let mut tree = Tree { nodes: Vec::new() };
    // The place of each node, none while what it is made of is still read.
    let mut placed: BTreeMap<u64, Option<usize>> = BTreeMap::new();
    let mut steps = vec![Step::Read(id)];
    while let Some(step) = steps.pop() {
        let node = match step {
            Step::Read(node) => node,
            Step::Place(node, made) => {
                let of = |id: u64| placed.get(&id).copied().flatten();
                let cycle = || P21Error::entity(node, EntityCause::Cycle);
                let place = match made {
                    Made::Root(root) => of(root).ok_or_else(cycle)?,
                    Made::Result(operator, [first, second]) => {
                        let first = of(first).ok_or_else(cycle)?;
                        let rest = vec![(node, of(second).ok_or_else(cycle)?)];
                        tree.add(node, What::Result(operator, first, rest))
                    }
                };
                placed.insert(node, Some(place));
                continue;
            }
        };
        match placed.get(&node) {
            Some(Some(_)) => continue,
            Some(None) => return Err(P21Error::entity(node, EntityCause::Cycle)),
            None if placed.len() >= MAX_TREE_NODES => {
                let limit = MAX_TREE_NODES;
                return Err(Limit::TooManyInstances { id, limit }.into());
            }
            None => placed.insert(node, None),
        };
        let again = met.count(node, id)?;
        let made = if let Some(shells) = shells(ex, node)? {
            if again {
                let faces = shells.iter().map(|s| s.faces.len()).sum::<usize>();
                met.again = met.again.saturating_add(faces);
            }
            What::Shells(shells)
        } else {
            match reader.solid(node)? {
                Solid::Csg { root } => {
                    steps.push(Step::Place(node, Made::Root(root)));
                    steps.push(Step::Read(root));
                    continue;
                }
                Solid::Boolean {
                    operator,
                    first,
                    second,
                } => {
                    steps.push(Step::Place(node, Made::Result(operator, [first, second])));
                    steps.extend([Step::Read(second), Step::Read(first)]);
                    continue;
                }
                solid => What::Solid(super::planned(ex, node, &solid, &mut reader, context)?),
            }
        };
        let place = tree.add(node, made);
        placed.insert(node, Some(place));
    }
    Ok(tree)
}

/// The shells of the solid `#id`, where it is one by its faces.
fn shells(ex: &Exchange, id: u64) -> Result<Option<Vec<ShellPlan>>, P21Error> {
    let name = ex.get(id).map_or("", |e| e.name());
    match body_kind(name) {
        Some(
            kind @ (BodyKind::ManifoldSolidBrep | BodyKind::BrepWithVoids | BodyKind::FacetedBrep),
        ) => Ok(Some(skeleton::body(ex, id, kind, ClosedModels::Solids)?.1)),
        Some(BodyKind::ShellBasedSurfaceModel | BodyKind::FaceBasedSurfaceModel) => {
            let why = EntityCause::WrongType {
                expected: "a solid or a BOOLEAN_RESULT",
                found: name.to_owned(),
            };
            Err(P21Error::entity(id, why))
        }
        _ => Ok(None),
    }
}

impl Tree {
    /// Adds a node made of those before it, and its place.
    fn add(&mut self, entity: u64, what: What) -> usize {
        self.nodes.push(Node { entity, what });
        self.nodes.len() - 1
    }

    /// How many nodes are made of each.
    fn uses(&self) -> Vec<usize> {
        let mut uses = vec![0; self.nodes.len()];
        for at in self.nodes.iter().flat_map(|n| n.what.operands()) {
            if let Some(uses) = uses.get_mut(at) {
                *uses += 1;
            }
        }
        uses
    }

    /// The tree with each operation whose first operand is one of the same kind, that nothing else
    /// is made of, joined with that: `(a - b) - c` is `a` less both.
    fn joined(mut self) -> Result<Self, P21Error> {
        let uses = self.uses();
        // How many operations stand one on the other up to each node.
        let mut heights = vec![0; self.nodes.len()];
        for at in 0..self.nodes.len() {
            let (done, open) = self.nodes.split_at_mut(at);
            let Some(Node { entity, what }) = open.first_mut() else {
                continue;
            };
            let entity = *entity;
            let height = |of: usize| heights.get(of).copied().unwrap_or(0);
            let mut under = what.operands().map(|of| height(of) + 1).max();
            if let What::Result(operator, first, rest) = what
                && uses.get(*first) == Some(&1)
                && let Some(before) = done.get_mut(*first)
                && matches!(&before.what, What::Result(of, ..) if of == operator)
                && let What::Result(_, start, mut others) =
                    core::mem::replace(&mut before.what, What::Joined)
            {
                let beside = rest.iter().map(|(_, of)| height(*of) + 1);
                under = beside.chain([height(*first)]).max();
                others.append(rest);
                (*first, *rest) = (start, others);
            }
            let under = under.unwrap_or(0);
            if under > MAX_TREE_DEPTH {
                let limit = MAX_TREE_DEPTH;
                return Err(Limit::TooDeep { id: entity, limit }.into());
            }
            if let Some(height) = heights.get_mut(at) {
                *height = under;
            }
        }
        Ok(self)
    }
}

/// How the body of a solid by its faces is built, on what is left of a budget.
pub(crate) type ByFaces =
    fn(&Exchange, &ImportedBody, &mut Cx<'_>, &mut Budget) -> Result<Built, BuildError>;

/// What the build of a tree may still do.
struct Left<'a> {
    /// All of it: what is left of the build's budget.
    all: &'a mut Budget,
    /// Its operations.
    operations: Budget,
}

/// What a node of a tree is once it is built.
enum Space {
    /// This much.
    Body(Brep),
    /// Nothing: the operation left none of its operands.
    Empty,
}

impl Space {
    const fn body(&self) -> Option<&Brep> {
        match self {
            Self::Body(body) => Some(body),
            Self::Empty => None,
        }
    }
}

/// The body of `tree`, that of `body`, and what the builds of the solids in it changed in the
/// file's data.
///
/// # Errors
///
/// [`BuildError::Tree`] with the operation that refuses, the solid by faces that is not built or
/// not sound, or an operation that leaves nothing of the whole; the errors of [`super::made`]. Each
/// names its node. [`BuildError::Cancelled`] once `cx.stop` is set.
pub(super) fn build(
    ex: &Exchange,
    body: &ImportedBody,
    tree: Tree,
    by_faces: ByFaces,
    cx: &mut Cx<'_>,
    work: &mut Budget,
) -> Result<(Brep, Assembled), BuildError> {
    let mut parts = Assembled::default();
    let mut left = Left {
        all: work,
        operations: Budget::new(MAX_TREE_WORK),
    };
    // How many nodes are still to be made of each, and those built that some are.
    let mut uses = tree.uses();
    let mut held: Vec<Option<Space>> = Vec::with_capacity(tree.nodes.len());
    let mut last = body.entity;
    for Node { entity, what } in tree.nodes {
        if cx.stop.is_set() {
            return Err(BuildError::Cancelled);
        }
        last = entity;
        let used: Vec<usize> = what.operands().collect();
        let space = match what {
            What::Joined => None,
            What::Solid(plan) => {
                let (made, notes) = super::made(ex, entity, plan, &body.context, cx, left.all)?;
                parts.notes.extend(notes);
                Some(Space::Body(made))
            }
            What::Shells(shells) => {
                let solid = ImportedBody {
                    entity,
                    number: ImportedBody::UNNUMBERED,
                    name: String::new(),
                    kind: SolidOrSheet::Solid,
                    shells,
                    ..body.clone()
                };
                let made = faces(ex, &solid, by_faces, &mut parts, cx, left.all)?;
                Some(Space::Body(made))
            }
            What::Result(operator, first, rest) => {
                // Each stands before this one, and is kept until its last use.
                let of = |at: usize| held.get(at).and_then(Option::as_ref);
                let rest = rest.iter().map(|&(node, at)| Some((node, of(at)?)));
                let (Some(first), Some(rest)) = (of(first), rest.collect::<Option<Vec<_>>>())
                else {
                    let missing = BooleanError::Defect(BooleanDefect::Build);
                    return Err(of_boolean(entity, missing));
                };
                Some(operate(operator, first, &rest, cx, &mut left)?)
            }
        };
        for of in used {
            if let (Some(uses), Some(done)) = (uses.get_mut(of), held.get_mut(of)) {
                *uses = uses.saturating_sub(1);
                if *uses == 0 {
                    *done = None;
                }
            }
        }
        held.push(space);
    }
    match held.pop().flatten() {
        Some(Space::Body(made)) => Ok((made, parts)),
        Some(Space::Empty) | None => Err(BuildError::tree(last, TreeFault::Empty)),
    }
}

/// The body of `solid`, one by its faces, which an operation can only be done on where it is sound.
fn faces(
    ex: &Exchange,
    solid: &ImportedBody,
    by_faces: ByFaces,
    parts: &mut Assembled,
    cx: &mut Cx<'_>,
    work: &mut Budget,
) -> Result<Brep, BuildError> {
    let fault = |cause| BuildError::tree(solid.entity, cause);
    let built = by_faces(ex, solid, cx, work).map_err(|e| match e.kind() {
        ErrorKind::Cancelled => BuildError::Cancelled,
        _ => fault(TreeFault::Operand(Box::new(e))),
    })?;
    if !built.findings.list.is_empty() {
        return Err(fault(TreeFault::Unsound(built.findings.list.len())));
    }
    parts.recognized.extend(built.recognized);
    parts.raised.extend(built.raised);
    parts.notes.extend(built.notes);
    Ok(built.body)
}

/// What `operator` makes of `first` and each of `rest` in turn, these with the entity of the
/// operation. An operation on nothing is none for `scx-boolean`.
fn operate(
    operator: SolidOperator,
    first: &Space,
    rest: &[(u64, &Space)],
    cx: &mut Cx<'_>,
    left: &mut Left<'_>,
) -> Result<Space, BuildError> {
    let bodies = rest
        .iter()
        .filter_map(|(node, space)| Some((*node, space.body()?)));
    let mut bodies: Vec<(u64, &Brep)> = bodies.collect();
    let (op, first) = match (operator, first.body()) {
        (SolidOperator::Union, Some(first)) => (BooleanOp::Union, first),
        (SolidOperator::Union, None) if !bodies.is_empty() => {
            (BooleanOp::Union, bodies.remove(0).1)
        }
        (SolidOperator::Difference, Some(first)) => (BooleanOp::Subtract, first),
        (SolidOperator::Intersection, Some(first)) if bodies.len() == rest.len() => {
            (BooleanOp::Intersect, first)
        }
        _ => return Ok(Space::Empty),
    };
    let mut made = None;
    // Several of one kind are one operation. Where that is refused, it does not say by which of
    // them, and may be for what none has alone: each half of them is then done by itself.
    let mut parts = vec![&bodies[..]];
    while let Some(part) = parts.pop() {
        let so_far = match &made {
            None => first,
            Some(Space::Body(made)) => made,
            Some(Space::Empty) => break,
        };
        let next = if let [(_, by)] = part {
            metered(cx, left, |cx| boolean(so_far, by, op, cx))
        } else {
            let all: Vec<&Brep> = part.iter().map(|(_, b)| *b).collect();
            metered(cx, left, |cx| boolean_all(so_far, &all, op, cx))
        };
        match (next, part) {
            (Ok(next), _) => made = Some(next),
            (Err(BooleanError::Cancelled), _) => return Err(BuildError::Cancelled),
            (Err(why), [(node, _)]) => return Err(of_boolean(*node, why)),
            (Err(_), _) => {
                let (before, after) = part.split_at(part.len() / 2);
                parts.extend([after, before]);
            }
        }
    }
    Ok(made.unwrap_or_else(|| Space::Body(first.clone())))
}

/// What `operation` makes on what is `left`.
fn metered(
    cx: &mut Cx<'_>,
    left: &mut Left<'_>,
    operation: impl FnOnce(&mut Cx<'_>) -> Result<Done<NoItems>, BooleanError>,
) -> Result<Space, BooleanError> {
    let most = left.all.remaining().min(left.operations.remaining());
    let settings = cx.settings.with_budget(most);
    let before = cx.scratch.unreported();
    let done = operation(&mut Cx::new(
        cx.doc, &settings, cx.scratch, cx.stop, cx.trace,
    ));
    // What a refused operation spent is in no report.
    let unreported = cx.scratch.take_unreported(before);
    for of in [&mut *left.all, &mut left.operations] {
        of.record(unreported);
        of.record(done.as_ref().map_or(0, |done| done.report.work));
    }
    let done = done?;
    Ok(if done.body.faces().len() == 0 {
        Space::Empty
    } else {
        Space::Body(done.body)
    })
}

fn of_boolean(node: u64, cause: BooleanError) -> BuildError {
    match cause {
        BooleanError::Cancelled => BuildError::Cancelled,
        cause => BuildError::tree(node, TreeFault::Boolean(Box::new(cause))),
    }
}

#[cfg(test)]
mod tests {
    use scx_brep::Document;
    use scx_brep::op::{NoTrace, Scratch, Settings};
    use scx_num::budget::Stop;
    use scx_num::frame::Frame;
    use scx_num::vector3d::{Point3, Vec3};

    use super::super::{Primitive, primitive};
    use super::*;

    /// The operations of a tree end at their own limit too, whatever the build's budget is, and
    /// what they do counts for both.
    #[test]
    fn operations_have_a_limit_of_their_own() {
        let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
        let mut scratch = Scratch::default();
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let mut ball = |x: f64| {
            let at = Frame::new(Point3::new(x, 0.0, 0.0), Vec3::Z, Vec3::X).unwrap();
            Space::Body(primitive(Primitive::Sphere(at, 3.0), &mut cx).unwrap())
        };
        let (one, other) = (ball(0.0), ball(2.0));
        let mut done = |limit: u64| {
            let mut all = Budget::unlimited();
            let mut left = Left {
                all: &mut all,
                operations: Budget::new(limit),
            };
            let rest = [(7, &other)];
            let made = operate(SolidOperator::Difference, &one, &rest, &mut cx, &mut left);
            let used = left.operations.used();
            assert_eq!(all.used(), used);
            (made.map(|space| space.body().is_some()), used)
        };
        let (made, used) = done(MAX_TREE_WORK);
        assert_eq!(made, Ok(true));
        assert!(used > 0);
        let why = done(0).0.unwrap_err();
        assert_eq!(why.kind(), ErrorKind::Exhausted, "{why}");
        assert!(matches!(why, BuildError::Tree { entity: 7, .. }), "{why:?}");
    }
}
