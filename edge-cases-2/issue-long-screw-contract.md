The result contract cannot be proved for a thread of 16 turns or more when its root is flat

## What happens

Cut a thread into a bar. Up to 15.9 turns everything is right. From 16 turns on the body is still right, with the right volume, a clean full check and a mesh, but `scx_check::contract` fails: it finds no box for one face. The contract is what a feature or an app has to prove before it keeps a result, so a bolt with a common thread length cannot be kept.

It happens with threads that have a flat root or crest, such as trapezoidal and metric ones. A V groove with a sharp root and a round groove pass.

## Smallest example (mm)

- The square with x from 5 to 6 and z from 0 to 1, carried round the z axis for 16 turns, rising 1.5 each turn (`sweep_helix`).
- `scx_check::contract` on the result.

## Expected

The body is proved. Its volume is 2π · 5.5 · 16 = 552.920307 mm³, and scx measures that.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

| body | turns | rise a turn | volume | full check | `contract` |
|---|---:|---:|---|---|---|
| square coil | 15, 15.9 | 1.5, 2, 5 | right | clean | proved |
| | 16 | 5 | right | clean | proved |
| | **16** | 1.5, 2 | right | clean | `Mass(Unsupported(NoBox))` |
| | **16.1, 20, 40** | 1.5, 2, 5 | right | clean | `Mass(Unsupported(NoBox))` |
| bar R6 less a square groove | 15 | 2 | right | clean | proved |
| | **20, 40** | 2 | right | clean | `Mass(Unsupported(NoBox))` |
| bar R6 less a V groove with a flat root | 15 | 2 | right | clean | proved |
| | **20, 40** | 2 | right | clean | `Mass(Unsupported(NoBox))` |
| bar R6 less a V groove with a sharp root | 15, 20, 40 | 2 | right | clean | proved |

A round groove of 120 turns (the case of #8) is cut and proved as well, in 97 s.

## Where

The face without a box is the cylinder at the root of the thread. Its long edges are curves seen through the cylinder's chart, and the box of such a curve is only finite over a piece of about a quarter turn. [`strip_box`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-mass/src/enclose.rs#L679) therefore halves the edge until each piece has a box, but at most [63 times](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-mass/src/enclose.rs#L674) for one edge. That makes 64 pieces, or 16 turns. With one halving more needed than allowed, the whole face has no box.

I raised the number to check this: with 127 halvings 20 turns are proved and 40 are not, with 1023 all rows of the table for the coil are proved.

## Suggested steps

1. Let the number of halvings follow from the edge: the limit is there for a circle that passes close to a pole, where the pieces get shorter and shorter without end. An edge that winds round a cylinder needs four pieces a turn and no more. Its interval, or its number of spans, says how many.
2. Better still, give a curve seen through a cylinder's or a cone's chart a box in closed form over any length, from the height of its control points and the full turn of the surface.
3. Charge the halvings to the budget instead of stopping at a fixed number, so that a very long thread ends as "budget spent" at worst.
4. Tests: the table above, and one thread of 200 turns.

## Done when

- Every row of the table is proved.
- The time grows no faster than the number of turns.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- long-screw
```

## Related

#8 asks for a round groove of 120 turns to be cut. That works and its result is proved, because a round groove has no cylinder at its root.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
