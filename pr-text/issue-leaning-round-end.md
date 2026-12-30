Title: A round beside a larger, earlier round does not roll onto it where the top cuts it off there

Sizes in mm, volumes in mm³.

## What happens

A block 20 deep and 10 high, 20 wide at its foot, its side at `x = 20` leaning in by 45 degrees. The upright edge across from that side is rounded `R`, then the leaning edge beside the same wall is rounded or chamfered `r`.

A ball smaller than the first round rolls on over it ([docs/12](https://github.com/tangency-labs/scx/blob/main/docs/12-solidcore-bugs.md), `round-over-the-last-of-a-top-edge-refused`: "A second ball smaller than the first round rolls over it"). In the corner under the top it does not do so. The blend runs straight on, as if the wall were flat there, and the check is clean.

| R | r | Built | Rolled over R | Too large by |
|---|---|---|---|---|
| 5 | 4.5 | 2884.897511 | 2884.5137 | 0.384 |
| 5 | 4.8 | 2876.439801 | 2874.929 | 1.510 |
| 6 | 5 | 2846.988488 | 2842.323 | 4.666 |
| 6.4 | 5 | 2836.413837 | 2830.743 | 5.671 |
| 6.5, 7, 8 | 5 | refused | | |

"Rolled over R" is integrated without a kernel: the material that no ball of `r` between the walls reaches is taken away, on a grid of 400 x 400. Its last digit given is uncertain by a few units.

The limit is at `R` 6.46. Below it, the section at which the foot passes from the wall onto the first round is cut by the top. Above it, that section lies inside the body, and the blend is refused.

## The same with a chamfer

A chamfer of 5 changes its shape at the same place:

| R | Built | Against a chamfer held to the flat wall |
|---|---|---|
| 5 | 2769.690218 | 0 |
| 6 | 2746.417724 | 0 |
| 6.4 | 2736.002944 | 0 |
| 6.5 | 2732.069053 | -1.233 |
| 7 | 2717.404788 | -1.821 |
| 8 | 2684.869288 | -3.392 |

From 6.5 on, the 5 are measured along the round, which takes 1.233 more at 6.5, 1.824 at 7 and 3.345 at 8 by hand. At 6.4 the same measure would take 1.132 more, but nothing more is taken.

## Question

For the chamfer the flat value is held by a test: `leaning_round_past_upright::a_leaning_round_beside_an_upright_one_does_not_hang_on_the_order` expects 2769.690217946784 at `R` 5. Measured along the round it would be 0.218 less. Which one is meant? If the chamfer is held to the flat wall, the bodies from 6.5 on are too small. If it is measured along the round, that expected value and the bodies up to 6.4 are too large.

## Where

Seen on the branch of #3156. Its new check for a changed support finds nothing at that end for the round, and leaves the chamfer of a straight edge between two planes as it is, so these bodies come from the code that `main` has. The value at `R` 5 with a chamfer of 5 is the one that test holds on `main`. The others were not run on `main` itself.
