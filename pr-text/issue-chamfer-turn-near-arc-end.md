A chamfer is refused in a band of sizes where its edge turns close to a curved end face

**What happens.** Take a plate 30 high with the lower outline `(0, 0)`, `(2, 0)`, `(5, 3)`, `(5, 12)`, `(0, 12)`, closed by the arc of 6.5 about `(-2.5, 6)` the long way round. The edge turns by 45° at `(2, 0)`. Chamfer the two lower edges, `(0, 0)` to `(2, 0)` and `(2, 0)` to `(5, 3)`, as one chain with the same distance on both sides.

Sizes from about 1 to 1.4 are refused. Smaller and larger ones are built.

| Size | By hand | `main` at 54e2907924 (release 0.5.0) |
|---|---|---|
| 0.8 | 1.84041 | 1.84041 |
| 0.95 | 2.56105 | 2.56105 |
| 1 | 2.82264 | refused |
| 1.2 | 3.94460 | refused |
| 1.4 | 5.16790 | refused |
| 1.6 | 6.47726 | 6.96178, wrong, see #3241 |

The refusal is `CornerSolve { vertex, at: (2, 0, 0), cause: Trim { edge } }`. It names the vertex, but not a size that fits.

The band starts where the arc, carried on over the chamfer, meets the mitre of the turn: at a distance of about 0.96 from the edge the arc is at `x = 1.60`, and so is the mitre. Past that, the first piece's outer rail has no length left. With the turn at `(3, 0)` the same happens at 1.8 and 2, and at 1.6 and 2.2 it is built. With a turn of slope 0.5 or 0.2 at `(2, 0)` no size was refused.

By hand: for each of the two edges, the length of the line at the distance `t` from it, from the arc or the mitre to the mitre or the far side, times the depth left there, summed over 100000 steps of `t`.

The change for #3241 makes 1.6 right (6.47726) and leaves the band as it is.

**Where to look.** The chain is built directly first, and only some of its failures go on to the way that cuts the blend's region with the end face (`crates/scx-blend/src/crease.rs`). From 1.45 up it goes there and is built. It looks as if the failure at the corner does not. This was not checked in the code.

**Done when**
- The sizes from 1 to 1.4 are built with the volume by hand, or are refused with a size that fits.
- A test holds 0.8, 1, 1.2, 1.4 and 1.6 with the turn at `(2, 0)`, and 1.6, 2 and 2.2 with the turn at `(3, 0)`.

**Way round.** Use a size outside the band.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
