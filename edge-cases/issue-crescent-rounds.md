Rounding both rims of an off-centre hole near the wall is refused as soon as the two rounds overlap

## What happens

A disc has a hole close to its edge. Between hole and edge the top face is a crescent that gets very narrow at one place. Rounding both rims works as long as the two rounds stay apart. Where the crescent is narrower than two radii, the rounds run into each other for a short stretch and should be trimmed against each other. scx refuses instead.

## Smallest example (mm)

- Disc: radius 15, height 5.
- Through hole: radius 5, axis 9.9 off the disc's axis. The wall is 0.1 at its thinnest.
- Round both top rims with r = 0.5 in one call.

## Expected

Both rounds are cut away. Where they overlap the wall ends in a rounded ridge. By numeric integration over the height (accuracy 1e-5):

| axis off by | thinnest wall | volume (mm³) |
|---|---|---|
| 9.9 | 0.1 | 3135.087086 |
| 9.99 | 0.01 | 3135.193930 |

A refusal that names the largest size that fits would be a first step.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

Both are refused with `Unrolled { why: Interacts { chain: 1 } }`. The message names neither a size nor the place where the rounds meet.

## Where

The planner finds that one round runs over the other's rail and stops with [`Interacts`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-blend/src/overflow.rs#L424). Trimming two rounds against each other exists for two rounds that share a corner, but not for two that only meet along the way.

## Suggested steps

1. In the refusal, name the size at which the two rounds just touch (half the thinnest wall) and the place.
2. Trim the two rounds against each other: find their crossing curve, which starts and ends where the two rails cross, and drop the crescent's piece between these points.
3. Test with the two rows above and with #41, which needs the same step between two foot rounds.

## Done when

- Both rows give the volumes above with a clean full check, or a refusal that names the size.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a2_edges -- --only crescent
```

## Related

#41 asks for two foot rounds that cross; I ran it at this commit and it is refused as well (`TooLarge { fits: 1.5 }`, a good refusal, expected 5400.841734). If the trimming there is built generally, this case may come with it. #38 has a boss at the rim of a disc, one round only, and builds up to an offset of 4.99.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
