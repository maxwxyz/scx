# PR 745: answer to brett19

You are right, the loop was only measured half way round. On your plate that point is 9.8e-6 mm from the crossing, while the loop reaches 0.104 mm to each side of it.

With `m ± h` the two parameters of the crossing, the loop at `m + u` is `(u² − h²) (3 m a + b + u a)` from it. I now read it where that is greatest, and refuse where that is proved to be more than the resolution. The greatest distance has one place on the loop, which I find in doubles; the distance there is worked out in intervals.

| side of the 10 x 5 plate, handles | half way round | furthest | before | now |
|---|---|---|---|---|
| (−1, 5.0001) and (11, 5.0001), your test | 9.8e-6 mm | 0.104 mm | built | `Touching`, side named twice |
| (−5, 5.00003) and (15, 5.00003) | 9.6e-6 mm | 0.945 mm | built | `Touching` |
| (−0.001, 5.0001) and (10.001, 5.0001) | 1.1e-8 mm | 3.5e-6 mm | built | built, all of it within the resolution |

Your test passes. I added one with five thin loops that reach from 0.945 mm down to 1.8e-5 mm along the plate and less than 1e-5 mm across it, and one for the last row.

On the open end: you are right about the text as well. Whether the crossing lies on the curve is now read from exact signs instead of intervals, so nothing is left open there. The curve with the crossing at −1.0e-9 and 1 + 1.0e-9 is built again and has its own test. I ran that one of the six.

Loops made of two cubics and curves of degree 4 and more are as before.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

# PR 745: changed passages of the description

## "What it does now", from "The curve is refused where" to "go on to the checks as before."

> The curve is refused where `h² > 0`, both parameters lie in [0, 1], and some point of the loop is further from the crossing than the resolution. Whether there is a crossing on the curve is read from exact signs. At `m + u` the loop is `(u² − h²) (3 m a + b + u a)` from the crossing; that is read where it is greatest, in intervals, and only a proved distance refuses. A loop that stays within the resolution all round goes on to the checks as before.

## "Expected, before and now", three more rows

The heading of the table's third column stays; these are the top side of a 10 x 5 plate, a cubic from (10, 5) to (0, 5).

> | scale | e | loop, tall x wide | expected | before | now |
> |---|---|---|---|---|---|
> | 1 | handles (−1, 5.0001) and (11, 5.0001) | 9.8e-6 x 0.2085 | refused | built, 50.00027 mm² | `Touching` |
> | 1 | handles (−5, 5.00003) and (15, 5.00003) | 9.6e-6 x 1.89 | refused | built | `Touching` |
> | 1 | handles (−0.001, 5.0001) and (10.001, 5.0001) | 1.1e-8 x 7.1e-6 | built, within the resolution | built | built |

## "Tests"

> `crates/scx-planar/tests/own_crossing.rs`, 9 tests:

and after the last point of that list:

> - thin loops of five lengths, from 0.945 mm down to 1.8e-5 mm to each side of the crossing and less than the resolution across, and brett19's plate
> - a loop within the resolution all round is built
> - a curve that would cross itself at −1.0e-9 and 1 + 1.0e-9 of its length is built in an open chain

## "What ran"

> `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask lint` and the nine tests of `own_crossing.rs` are clean here. The other tests are left to the CI.

## "Limits", the fourth point

> - A loop no point of which is further from its crossing than the resolution (1e-5 mm) is not refused by this and goes on to the other checks as before.

# PR 727: answer to hint 5063194687 (`full.rs`, `reach`)

Correct, and fixed: a curved lower edge that only passes under the middle face was missed, and such a rib was built. `reach` now cuts the curve down to the stretch under the middle face's edges and takes the least depth there, 11.716 mm in the example, so `TooShort` answers. The new test has that arc, a parabola and both seen from the other side; the outline as described crosses itself where the straight lines join the arc, so the test joins them through one more corner on each side.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
