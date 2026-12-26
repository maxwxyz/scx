<!-- For the project centre: no new issue is needed. This is issue 638 and is fixed by PR 661. -->

# A closed smooth path that crosses itself is swept without an error

**Already covered.** Issue 638 describes the fault for paths of lines. PR 661 also names closed paths
with an arc ("neither was a closed one with an arc") and has a figure of eight of lines and arcs among
its tests, `closed_paths_that_cross_are_refused_or_united` in
`crates/scx-make/tests/sweep_crosses.rs`. The values below were measured on both states and can go to
PR 661 as a check of it. They are no reason for an issue of their own.

## Smallest example

A disc of radius 2 along a closed path of four pieces that meet tangentially, all in `z = 0`:

1. line (-10, 0) to (10, 0)
2. arc about (10, 10) from (10, 0), three quarters of a turn to the left
3. line (0, 10) to (0, -10), which crosses the first at the origin
4. arc about (-10, -10) from (0, -10), three quarters of a turn to the right, back to the start

`scx_make::sweep(&disc, &plane, &path, &PathFrame::Shaped(Shape::PLAIN), cx)`

The volume of what the disc passes over is `4π·(40 + 30π) - 16·2³/3 = 1644.340686`.

## Measured

"Findings" are those of `scx_check::check` with `Scope::Import` and with `Scope::Full`.

| Path, radius 2 | main `ab25196efe` | Findings, import / full | PR 661 `02a8c88584` |
| --- | --- | --- | --- |
| the figure of eight above | built, 1687.007352705: the crossing counted twice | 0 / 1 `FacesCross` | `pieces_meet`, pieces 0 and 2 |
| the same, a ring with a hole of radius 1 | built, 1265.255514529 | 0 / 4 `FacesCross` | `pieces_meet`, pieces 0 and 2 |
| the same disc, the last arc 0.5 rad shorter, so open | built, 1581.508832967, which is right | 0 / 0 | the same |
| four arcs R 10 round a waist, half width 1 | built, 1783.248668613 | 0 / 1 `FacesCross` | `pieces_meet`, pieces 1 and 3 |
| the same waist, half width 1.999 | built, 1721.850012734 | 0 / 1 `FacesCross` | `pieces_meet`, pieces 1 and 3 |
| the same waist, half width 2.1, clear of itself | built, 1715.489160052, which is right | 0 / 0 | the same |
| four half circles R 10 that touch at the origin | built, 1579.136704174 | 1 / 1 `VerticesWithinCoincidence` | the same |

For the figure of eight and the waist the import check finds nothing, so on main a caller that runs no
full check gets the body without a word. The full check left some pairs of walls undecided for the paths
of arcs alone: four round the waist, two for the half circles.

## Code on main

- `crates/scx-make/src/sweep/ends.rs:94`: a closed path goes to `walls::build` before
  `sections_apart` is asked. That guard is asked for smooth open paths only.
- `crates/scx-make/src/sweep/walls.rs:80`: the module says that pieces that are not neighbours are not
  compared there.

## Left after PR 661

The last row of the table. The path passes the origin twice, each time at a joint, and `sweep` still
gives the body, with the shared part counted twice. The import check does report it, by
the two vertices that fall together. It could be a line under the limits of PR 661.
