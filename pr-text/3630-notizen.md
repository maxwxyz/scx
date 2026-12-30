# Notes for #3630

What I know beyond the text of the issue. I did not trace the cause of the refusals; what is a guess is marked.

## Where to start

- The shape is in `crates/scx-offset/tests/leaning_chamfered_end.rs` on #3233 (commit `19208e7535`): `Bar::leaning(lean)`, `Bar::mirror(lean)` and `start` for another first corner of the outline, `chamfered(kit)` for the body, `hollow(kit, body, wall)` for the shell. That file is not on 0.6.0. The rows of #3630 only need other walls and volumes there. The helper `off_the_wall` measures how far the cavity's edges stand from the wall.
- The numbers of #3630 were measured without #3233. Walls below the first limit at a leaning end need #3233, so the two belong on one base.

## What #3233 changed at the same corner

- Four faces meet where the top, the round and the two parts of the chamfer come together. Two smooth edges cross there. Moved in by the wall they miss each other, and the corner comes apart into two with a short edge between them. `Work::came_apart` in `crates/scx-local/src/replace/split.rs` does that, called from `replace.rs` where the vertices are placed.
- It does so only for a vertex of four edges, and only where the new faces still touch along an edge that the vertex misses.
- The part of the chamfer over the round is a ruled net. Its offset is refitted. With sampled answers and a wall of 1 it took 696 knots and missed; certified it takes 92 (`crates/scx-offset/src/meets.rs`).

## What the refusals have in common

- They start at the wall where the first part of the chamfer has nothing left inside: 1.0243 along the top, or the upright corner's own limit where that is smaller.
- At a square end all parts go at one wall, and the bodies build. So taking away a whole chamfer works today. Taking away one part of it while the next one stays, or parts with limits of their own, does not.
- Above both limits the cavity is that of the bar without the chamfer. The volumes in the issue are worked out so.

## Guesses

- `Delete(Surface { face })` names a face of the chamfer that is to be removed. Above both limits it may be enough to remove all parts of the chamfer in one step, as at the square end, and not one after another.
- Between the limits the part over the round has to end somewhere along the round: a new corner, where the top or the side meets the round and the chamfer's ruled part. There is no expected volume for these walls yet. The section integral in the test file can give one: it takes the area of the section at each y, with the chamfer's part cut off where nothing of it is left.
