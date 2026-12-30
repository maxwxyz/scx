# Plan: write trees and copies (#705)

Base: main 54e2907924 (0.5.0).

## What is there

- `solids/tree.rs` reads and builds `CSG_SOLID`, `BOOLEAN_RESULT`, half spaces and `SOLID_REPLICA`, without
  recursion and within `MAX_TREE_NODES`, `MAX_TREE_DEPTH` and `MAX_TREE_WORK`.
- `Built::source_solid` keeps the root of a tree (`Solid::Boolean`) or the copy (`Solid::Replica`) by entity id.
- `write/primitive.rs` writes one primitive as a `CSG_SOLID`, `write/sweep.rs` one planar sweep. Both try the
  records in a file of their own, rebuild them, and compare with `Brep::same_content` before the output is touched.

## What is added

- `write::Tree { source, exchange, context }`, asked for with `WriteOptions::with_tree(part, body, tree)`. The three
  requests for one body replace one another. `TreeCause` and `Omitted::Tree` say why the faces went out.
- `write/tree.rs` goes through the nodes of the source in the order `solids::tree` gives them, each after those it is
  made of, so without recursion. The read has the limits on nodes and depth and pays for each node.
- A node that several operations use is written once. Two equal nodes stay two, so that operations are joined on the
  rebuild as they were on the import.
- Primitives and sweeps go through the writers that are there, split so that they give a record for an operand. Half
  spaces are written by their surface, a boxed one with its `BOX_DOMAIN`, a copy with its operator.
- The root of an operation is a `CSG_SOLID` with the name of the body. A copy is a `SOLID_REPLICA` with it. A copied
  primitive or operation gets a `CSG_SOLID` of its own, as the parent of a copy has to be a solid.
- The trial is read and built by `solids::tree` on the budget of the body and compared to the bit.

## What is not

- Operands by their faces (`MANIFOLD_SOLID_BREP`) and discs swept along a curve have no such writer. A tree with one
  keeps its faces, and `TreeCause::Operand` names the node.

## Tests

- 10 x 20 x 30 less a cylinder of r 3 through it: one `CSG_SOLID`, one `BOOLEAN_RESULT`, 6000 - 270 pi mm3
- union, intersection, a tree of three, half spaces, a sweep as an operand, a mirrored copy, a node used twice
- two occurrences, in one file and in files of the parts, and a file in inches
- edited bodies, another tree, records on the boundary, a spent budget, a stop, limits: the ordinary file to the byte
