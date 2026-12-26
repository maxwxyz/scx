I tested whether the round also works when the bosses do not stand on a plate. Yes: with pull request #620 at `575ae0f6d6` it does, as long as both walls belong to one body that is joined somewhere else. Every such case with straight, parallel walls and flat ends that are square to them has the right volume, wherever the seams lie and at different heights of the two walls. Still open are ends on a slanting, curved or rounded face, other walls than parallel cylinders, and walls that touch in a line.

I ran 78 cases: 38 are right, 26 are refused with a good reason, 13 are refused although there is a solid, and 1 is right but its full check stays undecided.

All expected numbers below come from formulas or from numeric integration, not from scx. Lengths in mm, volumes in mm³. "Added" is what the round adds to the body. R is a wall's radius, r the ball's.

### Joined at the far sides, no plate: right

R 15 and 15, axes 40 apart, r 10 on both sides. A bracket behind the bosses joins them over the heights in the third column.

| Wall A, z | Wall B, z | Joined over z | Round over z | Added |
|---|---|---|---|---:|
| 0 to 30 | 0 to 30 | 0 to 30 | 0 to 30 | 3748.963723 |
| 0 to 30 | 0 to 30 | 0 to 8 | 0 to 30 | 3748.963723 |
| 0 to 30 | 0 to 30 | 10 to 20 | 0 to 30 | 3748.963723 |
| 0 to 30 | 10 to 40 | 12 to 28 | 10 to 30 | 2499.309149 |
| 0 to 50 | 15 to 25 | 16 to 24 | 15 to 25 | 1249.654574 |
| 0 to 30 | 0 to 50 | 0 to 10 | 0 to 30 | 3748.963723 |
| 0 to 10 | 9.999 to 20 | 0 to 20 | 9.999 to 10 | 0.124965 |

- **Seams.** The first row was built with both seams facing each other, at 37°, at 90°, facing away, exactly on the line where the round touches the wall (36.8699°), and 1e-5° and 1e-3° beside it. All seven are right.
- **Overlap of 0.0001.** With wall B from 9.9999 the round is built in 0.02 s and its volume is right, but the full check takes 41 s and ends undecided. That is the check, not the round, see #{check-thin-gaps}.

| Joined over z 0 to 8, both walls 30 high | Result | Added |
|---|---|---:|
| R 15 and 15, 40 apart, r 5.8334333, 1e-4 above the limit | right | 541.299902 |
| the same with r 1e-3 above the limit | right | 542.648548 |
| the same with r 100 | right | 12169.964824 |
| the same with r 10000, rounds almost flat | right | 14762.321406 |
| R 15 and 0.5, 20 apart, r 10 | right | 604.604725 |
| R 200 and 2, 206 apart, r 5 | right | 805.257749 |
| R 15 and 15, 40 apart, r 10, at x = 100000 | right | 3748.963723 |
| all lengths times 0.01 | right | 0.003748964 |
| all lengths times 100 | right | 3748963723.281 |

### Refused with a good reason

| Case | Answer | |
|---|---|---|
| Wall A ends at z = 10, wall B starts at z = 10 or 12 | `Apart` | no common height |
| R 15 and 15, 40 apart, r 5, 5.5 and 5.8333 | `TooSmall`, `RollsThrough` with `above` 5.8333 | the limit (c² − R²)/(2R) is right; 1e-4 above it the round is built and right |
| Two flat parallel walls 10 apart, r 5 | `Wall` | the ball fits exactly, no round can close the gap |

### Two separate solids

The issue text leaves this open. Now two bosses that touch nowhere are refused with `TwoSolids`. The state before (`588a3ef781`) joined them to one solid, with the right volume: two free posts R 15, height 30, 40 apart, r 10 gave 46160.464547. So joining would work if it is wanted. The refusal with this reason is fine too, and I would keep it: a round should not turn two solids into one without being asked.

### Refused, but there is a solid

| Case, r 10 where not named, 30 high | Answer | Added |
|---|---|---:|
| Both ends on the plane z = 30 + 0.2 y | refused: `EndNotSquare` | 3748.963723 |
| Both ends on the plane z = 30 + 0.2 (x − 20) | refused: `EndNotSquare` | 3748.963723 |
| Both ends on the plane z = 30 + 0.000001 y | refused: `EndNotSquare` | 3748.963723 |
| Both ends on a ball of radius 60 about (20, 0, −10) | refused: `EndNotSquare` | 6222.436 ± 0.002 |
| All four rims rounded first with 2: round from z 2 to 28 | refused: `EndNotSquare` | 3249.101894 |
| Both bosses lean by 10° along y, axes parallel, cut flat at z 0 and 30 | refused: `EndNotSquare` | 3806.797532 |
| Boss R 15 and a flat wall 25 from its axis (two separate bodies in my case) | refused: `Wall` | 8097.864972 |
| Groove with a floor 4 wide, walls 30° off upright, ball swallows the floor | refused: `Wall` | 1846.713672 |
| Cones R 25 to 10, 30 high, 60 apart, r 14, on a plate | refused: `Wall` | 1902.31 ± 0.05 |

### Walls that touch or cross

Walls that cross share edges, so the normal edge round applies there, on `main` too. Walls that stay apart need this issue.

| R 15 and 15, height 30, r 4, axes apart | Result | Volume with the round |
|---|---|---:|
| 20 | right | 37849.490469 |
| 29 | right | 42774.686860 |
| 29.999 | right | 43111.941023 |
| 29.9999 | right | 43112.218881 |
| **30, without a plate** | refused: `NotTwoFaces`, `SharedEdge` | 43112.249751 |
| **30, joined at the far sides over z 0 to 8** | refused: `SharedEdge` | 59157.466027 |
| 30, on a plate 120 × 80 × 10 | right | 139112.249751 |
| 30.0001 | right | 59157.504896, joined over z 0 to 8 |
| 30.001 | right | 59157.854694, joined over z 0 to 8 |
| 30.0001, on the plate | right | 139112.280620 |
| 30.001, on the plate | right | 139112.558418 |

The two rows with "refused" are the only gap in this series. Below and above 30 the volume runs smoothly through the expected value, so the solid exists.

- On the plate the union joins the posts over the strip in which they are closer than the resolution. It is 0.0245 wide and has an ordinary edge on each side, so the edge round works.
- Without a plate the union keeps a single line with four faces at it. The edge round answers `NotTwoFaces`, and `blend_between` with the two walls answers `SharedEdge`. So neither call takes this case.

`blend_between` could take it: the line of contact is a gap of zero.

### Suggested order

1. Walls that touch in a line, as a gap of zero.
2. Ends on a slanting plane, which also covers bosses that lean, then on a sphere or a cone. The round stays the same cylinder and is only cut by another face.
3. A flat wall against a boss, and two flat walls over the floor of a groove. The rounds are still exact cylinders.
4. Tapered bosses, traced.

### How it was run

The cases are in [`a1_between.rs`](https://github.com/maxwxyz/scx/blob/claude/kernel-edge-cases/edge-cases/src/bin/a1_between.rs) on the branch `claude/kernel-edge-cases` of the fork, with the results in [`a1-between-pr620.tsv`](https://github.com/maxwxyz/scx/blob/claude/kernel-edge-cases/edge-cases/results/a1-between-pr620.tsv). They need a tree with this pull request:

```bash
cargo run --release --features between --bin a1_between
```

🤖 Generated with [Claude Code](https://claude.com/claude-code)
