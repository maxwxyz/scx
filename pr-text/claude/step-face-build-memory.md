scx-step: a small STEP file whose faces share edge loops can no longer use up the memory

Base: `main` at 3d2378facc, merged in (the branch was cut from f61b022f77). No prerequisite. Independent of `claude/p21-instance-index` and `claude/step-sliver-memory`.

## The problem

A STEP file may bound many faces by one `EDGE_LOOP`, let one face list one bound many times, and list one face many times in its shell, each in a few bytes. The import made every one of these faces with edge uses of its own. The memory and the time then grow with faces times edges, and only after all faces were made was the body refused, since its edges have more than two faces. 0.24 MB of text took more than 25 s and 710 MB.

## What changes

- **The uses are counted before anything is built.** Every face and every loop is read once for this, however often the file names it. A loop counts as what the build reads it as: both ask the one new function `Loop::of`, so an empty `EDGE_LOOP` in the same instance hides no side of a `POLY_LOOP`. Where the `EDGE_LOOP` is the longer one it counts instead, since the searches for edges to join read that.
- **A body may have four times the edge uses that its loops list, and 10,000 more.** A loop of a sound body bounds one face, or two where the body has both sides of it, so four times leaves room, and a small body may share its loops freely.
- **Past that the body is refused** with `Limit::TooManyItems`, as a face with more than 10,000 bounds is already. What is counted is the new `Counted::Uses`. No work is charged for such a body.
- **All ways to build a body ask first:** as written, with its gaps closed, and as surfaces. Where a refused body is built as surfaces, a single face past the limit, or with more than 10,000 bounds, is left out and does not count. Where the rest is past the limit together, no face is tried alone and no corner of the body is read.
- A face with more than 10,000 bounds is still the one named, as before.
- **The walk over a body's edges reads a loop once**, however many faces it bounds. The search for edges of no length, which is new in `main` and uses the same walk, still sees a loop for every face, since one of its faces may be left out. This is where the two met in the merge (`each_edge_loop` in `build.rs`).

## Measured

Development profile, one run each, the whole process: wall time and peak memory. Measured before `main` was merged in.

| File | Before | After |
|---|---|---|
| 1,000 faces on one loop of 1,000 edges (0.24 MB) | 27.9 s, 709 MB | 0.01 s, 13 MB |
| one face listing its bound 1,000 times, the same loop | 20.0 s, 1,195 MB | 0.01 s, 13 MB |
| one face listed 1,000 times, the same loop | 28.4 s, 709 MB | 0.01 s, 13 MB |
| 8,000 faces on one loop of 8,000 edges (1.98 MB) | not run | 0.06 s, 26 MB |
| 600 faces on one polygon of 600 points that is an empty `EDGE_LOOP` too | 2.7 s, 293 MB | 0.01 s, 13 MB |

With `main` merged in: 600 faces on one loop of 600 edges take 11.2 s and 300 MB on `main` at 3d2378facc, and 0.01 s and 13 MB here.

The tests count and use no clock: with 100 edges, 10,400 uses are read as before and 10,500 are refused with no work charged; four million uses are refused with no work by each of the three ways.

## Limits

- **Some files that were built are now refused.** An open sheet may have more than two faces on an edge, and the import gives the further ones copies of it. A sheet with 256 faces on one loop of 256 edges was built before (12.5 s, 2 GB) and is past the limit now. No file in the repository or its tests is past it.
- **Flat cavities count, though the import drops them.** They are found by reading every loop of theirs for every face, which is part of what the limit is for, so the count comes first. A block with 60 flat cavities whose two faces each are all on one polygon of 100 points was built before and is refused now; with 50 it is built as before. Cavities with loops of their own are within the limit at any number.
- **The reason given changes** for a body past the limit that was refused before: too many edge uses, not an edge of too many faces.
- **Three neighbours of this problem stay as they are**, each measured on a file made for it:
  - The step before this one keeps a plan of every face for every time a shell is listed: a shell of 1,000 faces listed 20,000 times (1.07 MB) takes 1.7 GB in `scx_step::read`.
  - Every face holds its own copy of its spline surface: 400 faces on one surface of 10,000 control points (1.47 MB) take 720 MB.
  - The check of the finished body lists every pair of edges that lie on each other: 400 faces in one place with 25 edges each (3.27 MB, no shared loop) take 490 MB.

## Checks

Run at 59cb2fd892f56113cdfd8bb532eb539b8b4347ec, with `main` at 3d2378facc merged in:

- `cargo nextest run` over all of `scx-step` and `scx-p21`: 1,337 passed, 0 failed. No expected value changed.
- Seven of the tests are new: the last count that is read and the first that is refused, for each of the three ways to share a loop; four million uses refused with no work; a polygon with an empty `EDGE_LOOP` beside it refused; the face of too many bounds named first; that face left out and the faces beside it built; a body of its own loops within the limit at any size; and, for the merge, a loop still asked of its other faces where the first is left out.
- `cargo xtask lint` (format, clippy with `-D warnings`, layers, headers): passed.
- By hand, outside the tests: the import by `main` at 3d2378facc and by this branch over 3,446 files, comparing the bodies, the notes and the work charged: 127 STEP files of the repository, 926 files the tests of `tp_step` write and 2,393 made from those with faces, bounds, loops, edges or vertices listed again or in another's place. All the same.

Run at f48594dd3b01651d93e5cbe8b79584ed47a99241, before the merge, and not again since:

- `scx-rig`, `scx-iges`, `scx-cadir` and the test files of `scx-difftest` that reach the changed crates (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`), with `scx-p21` and `scx-step`: 1,260 passed, 0 failed. The rest of `scx-difftest` was not run on this branch.

final: 59cb2fd892f56113cdfd8bb532eb539b8b4347ec
