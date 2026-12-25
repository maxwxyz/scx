scx-algo: build a datum system from an ordered list of planes, axes and points

Closes #525. Part of #526.

## Problem

"Position to A, B, C" is an order: A is seated first, B takes what A leaves, C the rest. scx could build the single datums and one 3-2-1 alignment, but nothing took a list in order, took an axis first, or said which motions stay free. Every caller that measures in such a frame would have had to write that rule again, and with it the choice of what counts as parallel.

## Change

`scx_algo::geom::datum_system::datum_system(references, tolerances) -> Result<DatumSystem, DatumSystemError>`, a file of its own beside `datum`.

- **References**: one to three `DatumReference`s in order, each a plane (`Frame`), an axis (`Line`) or a point.
- **Result**: the frame, for each reference the motions it takes (`taken`), and what is left (`left`). A `Motion` is a shift along or a turn about an axis of the frame, by name.
- **Axes**: z is the first direction in the list, x the next one that is not along z, its part square to z, and y is z × x. Directions keep the sign they are given. Where the last turn is about z, a point gives x by its place, and so does an axis that is parallel to z by the tolerance or within about 26 degrees of it: a second hole that leans a little still gives the x axis a straight one gives.
- **Origin**: where the references meet, moved only along what the earlier ones left free. What stays free is as near the first reference's given point as it can be. Where nothing is left free, the frame does not depend on the point or x axis a plane or axis is given by, also where the references lean within the tolerance: the place of an axis is read at the origin the whole list gives. The given points only say, right at the tolerance, what counts as parallel or as one and the same axis. The module text holds the whole rule.
- **Refusals**: a reference that takes nothing is named by its place (`TakesNothing { reference }`). So are an empty list, more than three references, a coordinate that is not finite, and tolerances that decide nothing. A direction of no length is refused where the plane or axis is made (`DatumError::NoDirection`).
- **Parallel, square, coincident** are decided by `datum`'s own functions. A tilt is read over the extent of the two given points farthest apart, so turning the whole list changes no decision but by rounding. Once the tolerance has taken two directions as not parallel, no fixed angle refuses them again.
- **Position**: the system is worked out from the first reference's given point, which is added at the end. A part 1e12 from the world's origin, its points exact there, has the same axes to the bit, and its origin is off by no more than one step between two numbers at that distance.
- **`datum.rs`**: four private helpers are now visible to the module beside it, and the formula in `line_meets_plane` is a function of its own that both use. No existing result changes.

## Values

Lengths in mm. "Taken" is the count for each reference in order.

| References in order | Taken, issue | Taken, measured | Left, issue | Left, measured |
|---|---|---|---|---|
| plane, plane, plane, square to each other | 3, 2, 1 | 3, 2, 1 | none | none |
| plane, axis square to it | 3, 2 | 3, 2 | turn about the axis | turn z |
| axis, plane square to it | 4, 1 | 4, 1 | turn about the axis | turn z |
| plane, axis square to it, second axis parallel to the first | 3, 2, 1 | 3, 2, 1 | none | none |
| plane, axis lying along it | 3, 2 | 3, 2 | shift along the axis | shift x, x along the axis |
| axis | 4 | 4 | shift along it, turn about it | shift z, turn z |
| point | 3 | 3 | three turns | turns x, y, z |
| point, axis that misses it | 3, 3 | 3, 3 | none | none |

| Acceptance | Issue | Measured |
|---|---|---|
| (10, 20, 100) from the third axis of A, B (B leans 0.1°) | 0 | 0 |
| the same for B, A | 0.174533 | 0.174532837 |
| holes at (10, 20) and (60, 20) after z = 0 | origin (10, 20, 0), first axis toward the third | origin (10, 20, 0), x = (1, 0, 0) |
| two parallel planes 5 apart | second refused | `TakesNothing { reference: 1 }`, "the second reference fixes nothing the ones before it leave free" |
| the same, tilt 0.999 and 1.001 of the tolerance over the extent (1e-5 over 55) | refused, seated | refused, seated with 3, 2 |
| one rigid motion of all references | same motion, same counts | the same, tested to 1e-10 for the origin and 1e-12 for the axes, over 13,466 lists |
| zone ⌀0.20, axis off by (0.06, 0.08) | 0.10, on the edge | 0.1 to 1.1e-15 |
| zone ⌀0.20, axis off by (0.08, 0.08) | 0.1131, outside | 0.113137, outside |

The counts are also compared with the exact rank of the equations for a small motion, worked out in whole numbers, for every list of one to three out of 32 references: 13,466 lists are built and 20,358 refused, each at the reference where the rank stops growing. In each list that is built, the motions left keep every reference in place, and the ones a reference takes keep those before it and move it.

Beside the table, tested by name: an axis at a slant to a plane (3, 3 and 4, 2, nothing left), a point on an axis and off it, crossing and skew axes (4, 2), three points (3, 2, 1), and a point first with a plane after it (3, 2, turn z left).

## Limits

- An axis that leans off square to the first plane by more than the tolerance takes the turn about the normal too, so it leaves nothing and a third reference is refused. This is the definition in the issue, and it holds for the 0.1° hole above. Its x axis then points where the hole leans. A caller who means a square axis has to give one.
- A rigid motion moves the frame exactly with the references, except for a turn that is left free where no plane is in the list. An axis or a point alone has no direction to read x from, so x is picked.
- The 26 degrees (`PLACE_COS`, a cosine of 0.9) is a choice, the value `sketch_plane` uses. At 45°, tried first, rounding decided which rule applied.
- `datum::three_planes` reads a tilt over the box round its three origins, whose diagonal changes with a rotation and is at most √3 times the longest way between two of them. It is left as it is, because changing it would move an existing result. Right at the tolerance it can therefore give a point for three planes whose third is refused here.
- With a linear tolerance of 0 only what is exactly parallel is parallel. Two directions that are parallel but for rounding then meet wherever the rounding says.
- On the edge of a zone rounding decides: the 0.10 above is 1.1e-15 short of the radius. The comparison and its tolerance are the caller's.
- Not included: which face a letter means, the play of a datum at its material limit, fitting to measured points, and references told to leave a motion free.
- `docs/api` is not regenerated: it does not list `datum` either yet.

On the open question in the issue: this belongs in the kernel, because the rule for what counts as parallel already lives in `scx_algo::geom::datum`, and a second copy in an application could seat the same drawing differently.

## Checks

At commit 42af59f1:

- `cargo xtask tests scx-algo`: 484 passed, 0 failed, 0 skipped. 26 of them are for the datum system: 19 with values worked out by hand, 7 truth tests.
- `cargo xtask tests` for the seven crates that use `geom::datum`, 0 failed: `scx-curve`, `scx-surface`, `scx-bodyq`, `scx-planar` and `scx-profile` 4753 passed, `scx-make` and `scx-step` 3820 passed. The 50 tests these crates mark `#[ignore]` were not run.
- `cargo clippy --workspace --all-targets -- -D warnings`: no findings.
- `cargo xtask lint`: passed.

Left to CI: the tests of the other crates that use `scx-algo`, the ignored tests, the differential suite, and the other targets.
