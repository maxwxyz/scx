Build a datum system from an ordered list of planes, axes and points, and say which motions it leaves free

## Goal

A drawing says "position ⌀0.1 to A, B, C". The three letters are an order: A is seated first, B takes what A leaves, C takes the rest. The result is a frame to measure in, and the motions the references leave free. Swapping A and B gives another frame. A study, a check of a zone and a comparison with measured parts all need the same frame from the same list, so the rule should exist once.

## Today

At scx `f61b022f77`:

- `scx_algo::geom::datum` (`crates/scx-algo/src/geom/datum.rs`) constructs single datums: the line of two planes (`:448`), the point of three planes (`:487`), a line and a plane (`:515`), two lines (`:535`), the middle plane (`:636`). It decides when two directions count as parallel by the tilt over the extent and has no fixed angle tolerance (module text).
- `scx_algo::geom::align_321` (`crates/scx-algo/src/geom/align_321.rs:287`) makes a frame from a primary plane, a direction and an origin. It takes no axis as the first reference and does not say what stays free.
- `scx_step::pmi` reads the references of a tolerance in their order, with common datums as one entry (`crates/scx-step/src/pmi.rs:129`). It gives letters, not a frame.
- `three_planes` gives the same point for any order of its planes. No function depends on a precedence.

A text search for datum system, datum reference frame and degrees of freedom finds only STEP records and the sketch solver.

## Proposed

One function beside the constructions, in `scx_algo::geom`:

`datum_system(references, tolerances) -> DatumSystem`

- **References:** one to three, in order. Each is a plane (`Frame`), an axis (`Line`) or a point.
- **Frame:** the first reference fixes what it can, each later one only what is still free. The frame's axes lie along the free motions, so a free motion is always a shift along or a turn about one of them.
- **Motions:** for each reference the shifts and turns it takes, and what is left at the end. A motion is left when it keeps every reference in place.
- **Refusals:** a reference that takes nothing, such as a second plane parallel to the first, is refused by its place in the list. Whether it is parallel is decided with `Tolerances` as in the rest of the module.

| References in order | Taken | Left |
|---|---|---|
| plane, plane, plane, square to each other | 3, 2, 1 | none |
| plane, axis square to it | 3, 2 | turn about the axis |
| axis, plane square to it | 4, 1 | turn about the axis |
| plane, axis square to it, second axis parallel to the first | 3, 2, 1 | none |
| plane, axis lying along it | 3, 2 | shift along the axis |
| axis | 4 | shift along it and turn about it |
| point | 3 | three turns |
| point, axis that misses it | 3, 3 | none |

The counts are the ranks of the equations for a small motion that keeps the references in place, computed for each row.

A common datum A-B of two journals comes in as one axis. `line_through_points` (`:427`) already makes it.

## Not part of this

- Which faces a letter means, and reading a face as a plane or an axis. `scx-step` and `scx-bodyq` do that.
- Play of a datum at its material limit, bonus and the rules of a standard's edition. They belong to the application.
- Fitting a datum to measured points.
- References told to leave one of their motions free. The frame and the list of motions allow it later.

Checking a zone needs nothing new. The ends of a hole's axis come from `cylinder_extent` (`crates/scx-bodyq/src/cylinder_extent.rs:44`), and the rest is a distance in the frame.

## Acceptance

Lengths in mm.

- [ ] Every row of the table above, with the counts and the free motions named.
- [ ] A is the plane z = 0 and B a hole through (10, 20, 0) whose axis leans by 0.1° from square toward +x. The point (10, 20, 100) has an offset of 0 from the third axis of the system A, B and of 0.174533 from that of B, A.
- [ ] The hole at (10, 20) as second and the hole at (60, 20) as third reference after the plane z = 0: origin (10, 20, 0), first axis toward the third reference.
- [ ] Two parallel planes 5 apart: refused, naming the second reference. The same with a tilt just inside and just outside the tolerance over the extent.
- [ ] Moving all references by one rigid motion moves the frame by the same motion and changes no count.
- [ ] A position zone of ⌀0.20 in that frame: an axis shifted by (0.06, 0.08) is 0.10 away and on the edge, one shifted by (0.08, 0.08) is 0.1131 away and outside.

## Order

It depends on nothing. It is the least urgent of the tolerance issues: the geometry is small, and its worth is that every caller uses one rule.

## Open question

Should this live in scx at all? The recommendation is yes, in `scx-algo`, beside the datum constructions, because the choice of what counts as parallel is already made there. If the maintainers see it as an application rule, this issue can be closed without effect on the others.
