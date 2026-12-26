The full check cannot decide a groove whose depth changes along the way, such as a thread that runs out

## What happens

Cut a groove round a bar and let it get shallower over the last half turn, as a thread that runs out does. The body is right, but the full check leaves ten or eleven pairs of faces undecided (`SsiRefused`, `Procedural`). A groove of constant depth that starts and ends inside the bar is clean. A groove that runs out through both ends of the bar is clean with the bar's seam at 37° and undecided with the seam at 0°.

## Smallest example (mm)

- Bar of radius 6, 12 high, standing on the origin.
- A tool: the rectangle with x from 5 to 7 and z from 2 to 3, carried 2.5 turns round z and rising 2 a turn. Over the last half turn it moves outward by 0.9 (`Helix::law` with (2, 0) and (2.5, 0.9)).
- Subtract the tool, then `check` with `Scope::Full`.

## Expected

Nothing undecided. The volume is 1278.266927 mm³, and scx measures that.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

| groove | volume | contract | full check |
|---|---|---|---|
| 3 turns of constant depth, both ends in the bar | right | proved | clean |
| **2.5 turns, moving out by 0.9: ends in the bar** | right | proved | 10 pairs undecided |
| 2.5 turns, moving out by 1: ends at the bar's wall | right | proved | 11 undecided |
| 2.5 turns, moving out by 1.2: leaves the bar | right | proved | 11 undecided |
| constant depth, 9 turns through both ends, bar's seam at 0° | right | proved | 2 undecided |
| the same, bar's seam at 37° | right | proved | clean |

## Where

The walls of the groove are swept faces, and the check reads each of them on a spline that lies within a bound of the wall. A pair is refused when [the accuracy of the face plus twice that bound](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-check/src/cross.rs#L5273) reaches [what the check allows](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-check/src/cross.rs#L3272). I printed the numbers for the groove that moves out by 0.9:

- the spline lies within 3.227e-6 mm of the wall
- the accuracy of the face there is 3.916e-6 mm
- together 3.916e-6 + 2 · 3.227e-6 = **1.0371e-5 mm**, against 1.0000e-5 allowed

So every pair with these walls misses by 4 %, whatever the shape of the groove. The groove through both ends with the seam at 0° is the same: 2.341e-5 against 1.707e-5.

## Suggested steps

1. When a pair is refused for this reason, fit the wall's spline again with a smaller bound, for example a tenth of what the check allows, and ask the pair on that. The wall's definition is known, so nothing is lost.
2. Or let the sweep choose the bound smaller from the start. A third of the resolution leaves no room as soon as an edge has an accuracy of its own.
3. For two faces that share an edge the code can already read a wall by its definition instead of its spline (`by_definition`). It decides that from the bounds of the splines and the angle between the faces, without the accuracy of the edges. Including that accuracy may be enough. I have not tried it.
4. Tests: the table above.

## Done when

- Every row of the table is clean.
- The check of the first row takes no longer than before.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- run-out
```

## Related

#655 and #656 are other bodies the full check cannot decide: thin gaps, and a cone that lies on a face. They have no swept walls.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
