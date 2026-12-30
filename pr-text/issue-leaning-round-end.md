Title: A blend beside an earlier round has the wrong shape where the top cuts it off on that round

Sizes in mm, volumes in mm³. All values are from `main` 0.6.0 (`623d5272`), Sample.

## What happens

A block 20 deep and 10 high, `w` wide at its foot, its side at `x = w` leaning in by 45 degrees. The upright edge at `x = 0`, `y = 20` is rounded `R`. Then the leaning edge at `y = 20` is rounded or chamfered `r`.

The contact line of the second blend runs up the wall `y = 20` and passes onto the first round a little below the top. If the first round is larger, a ball rolls on over it ([docs/12](https://github.com/tangency-labs/scx/blob/main/docs/12-solidcore-bugs.md), `round-over-the-last-of-a-top-edge-refused`). scx runs the blend straight on instead, as if the wall were flat there.

## Round

| w | R | r | Built | Too large by |
|---|---|---|---|---|
| 22.5 | 8 | 5 | 3286.832505 | 0.609 |
| 21 | 6 | 4.5 | 3061.290903 | 0.096 |
| 22.2 | 6 | 5 | 3286.870894 | 0.024 |
| 24 | 8 | 5 | 3586.783146 | 0.017 |
| 25 | 8 | 5 | 3786.781618 | 0 |

The check is clean for all five. The last column is integrated without a kernel: the material by the wall that no ball of `r` reaches, less what the straight round takes, on a grid of 1200 x 1200. What is built is the straight round in each row.

At `w` 25 the ball stays on the wall up to the top, and the body is right.

At `w` 20 the ball would not come off the first round below the top at all, so there is no such value there. scx builds the straight round for `R` 5 with `r` 4.5 (2884.897511) and for `R` 6 with `r` 5 (2846.988488), and refuses `R` 6.5, 7 and 8 with `r` 5.

## Chamfer

With `w` 20 and a chamfer of 5, the shape jumps between two sizes of the first round:

| R | Before the chamfer | Chamfered |
|---|---|---|
| 6.45 | 2910.720271 | 2734.657467 |
| 6.46 | 2910.443220 | 2734.387215 |
| 6.47 | 2910.165740 | 2732.914323 |
| 6.5 | 2909.330724 | 2732.069053 |

From 6.45 to 6.46 the volume falls by 0.270, from 6.46 to 6.47 by 1.473. The first round itself changes by 0.277 each time.

At 6.4645 the section where the foot passes onto the first round comes to the top. Below that size the top cuts this section, and the chamfer is held to the flat wall. Above it the section lies inside the body, and the 5 are measured on the round.

## Question

Which measure is meant for the chamfer? `leaning_round_past_upright::a_leaning_round_beside_an_upright_one_does_not_hang_on_the_order` holds the flat one, 2769.690217946784 at `R` 5. If it stands, the bodies above 6.4645 are too small. If the chamfer is measured on the round, that value and the bodies below 6.4645 are too large.

## Relation to #2724

It is the same cause as in #2724, a support that changes in a section cut by the end face, on a straight edge instead of a hole's rim. With #3156:

- The rounds at `w` 22.5 and 24 beside `R` 8 are refused by name (`RollWhy::PartedEnd`) instead of built too large.
- The rounds at `w` 21 and 22.2 are still built too large. The check of #3156 finds no change at the top end there.
- The chamfer keeps the shapes above.
