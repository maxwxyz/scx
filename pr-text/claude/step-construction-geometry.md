scx-step: construction geometry is a list of its own for each part

Part of #427 (step 2) and #436 (decision 5).

**Stacked** on #489 (`claude/step-unused-content-findings`, 8ad43439), which lands first.

A surface in a `CONSTRUCTIVE_GEOMETRY_REPRESENTATION` came in as a body of the part, and everything else in one was only reported as not used. Now all of it is a list of its own for each part, and none of it is a body.

## What a caller gets

- **`ProductTree::construction`**: one `ConstructionItem` for each item and part, with the entity id, the name, a kind (body, surface, curve, set, point, placement, tessellated), the representation that lists it, the one whose units it is read in, and its placement in the part. `construction_of(instance)` gives the items of one use of the part, placed in the world.
- **`Imported::construction` and `Import::construction`**: the solids and surface models among them, read and built as before.

## Body numbers

Saved designs refer to bodies by number, so every way of counting still resolves:

| What was counted | Now |
|---|---|
| place in `Imported::bodies` | `ImportedBody::number` on every body, `Imported::numbered(n)`, `ConstructionItem::numbers` |
| place in `Import::built` | `Import::all_built()`, in the old order |
| place in `ProductTree::placed` | `PlacedBody::number`, with `ProductTree::placed_construction` |

A product body after a construction surface keeps its number; the gap belongs to the surface.

## Decisions

- **What is construction geometry**: a representation of that kind (simple, complex or tessellated), what a relationship of construction geometry names second, and what their mapped items place. A representation that is the part's own shape is never one, whatever its kind.
- **An item the part's own representation lists too** stays a body, with its old number, and is now read in the units of the part's own representation. It is in the list as well.
- **PMI** keeps pointing at entity ids. `FileItem::Geometry` finds the item in the list. For PMI on the face of a construction surface, `on_bodies` takes `Import::all_built()`.
- **Units** are those of the representation. If a sketch's context names no units, only its surfaces are skipped, with that cause. Before, the whole file was refused.
- **Shared lists**: at most 100,000 items for a file and a bounded walk. What is left out is said.
- **`unused.rs`** no longer reports what is in the list, nor what it is made of. Tessellated items are listed and still reported, as nothing reads their triangles.

## API changes

New fields on `ProductStructure`, `Link`, `ImportedBody`, `Imported`, `Built`, `Import`, `PlacedBody` and `ProductTree`. `on_bodies` takes any iterator of `&Built`; existing calls compile unchanged. #444 changes the same function, so whichever lands second has a small conflict there.

## NIST files

All 33 files have the same bodies in the same order as before, counted with the construction surfaces. The one difference is `nist_ctc_04_asme1_rd.stp`: 2 bodies (a solid of 517 faces and a sheet, numbers 0 and 1) and 2 construction surfaces (`#14574` and `#14624`, which were 2 and 3).

## Limits

- An item gives its id, kind, units and placement, not its shape: a caller reads a plane or a curve by its id. Solids and surface models are built.
- The writer writes no construction geometry beyond what PMI needs, as before.
- `docs/api` is not regenerated.

## Checks

At 5056eb3a, with the NIST files present:

- The whole tests of `scx-p21` and `scx-step` (library, every test program, documentation; `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included): 987 passed, 0 failed, 11 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `cargo xtask lint-static`: clean.

At 4dede536, before #489's last commit was merged in: the tests of `scx-iges`, which imports through `scx-step`: 41 passed, 0 failed. Bodies, placements and warnings of the 33 NIST files compared line by line with a9980f3d44: the "construction geometry" warnings are gone, nothing else differs.

New tests are in `crates/scx-step/tests/construction.rs`: product bodies before, between and after a construction surface; an item in both representations, in either order and in two units; a part used twice in an assembly; PMI on a construction plane and on the face of a construction surface; a sketch in inches and one without units; complex instances and other forms of the records; shared lists against the bounds; the NIST files. In `tests/unused.rs` the cases that expected a "construction geometry" warning now expect none.

final: 5056eb3aee38ebe19cdf9f42b484a43dfd81870b
