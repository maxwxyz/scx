# A chamfer that fits is refused where its rail crosses a line that splits the bottom face

**What happens.** Take a plate 5 long, 12 wide and 30 high, closed on the left by an arc of 6.5 about `(-2.5, 6)` the long way round, from `(0, 12)` to `(0, 0)`. Split the bottom face along a line from `(2, 0)`, so the lower edge at `y = 0` is in two parts that lie on two bottom faces in one plane. Chamfer both parts with the same distance on both sides.

Without the split every size from 1 to 8 is built with the volume by hand. With it, many of the same sizes are refused with `PassesOverEndFace`, and the size named is far too small.

| Line from (2, 0) to | 1 | 2 | 3 | 4 | 6 | 8 | Size named |
|---|---|---|---|---|---|---|---|
| no line | built | built | built | built | built | built | |
| (5, 4) | built | built | built | built | built | built | |
| (5, 8) | built | built | refused | refused | built | built | 2.359 |
| (3, 12) | built | refused | refused | refused | refused | refused | 1.427 |
| (2, 12) | built | refused | refused | refused | refused | refused | 1.309 |

With a line from `(1, 0)` to `(4, 12)` even 1 is refused, and the size named is 0.626.

By hand the volumes are 2.17559, 7.74972, 15.72698, 25.45644, 48.66665 and 76.08398 for 1, 2, 3, 4, 6 and 8, with or without the line: it does not change the solid.

**Expected.** The line lies in one plane and is no edge of the shape. The chamfer is built as on the plate without it.

**Where to look.** The size named is where the arc carried on comes to the line. By hand that is at 2.35933, 1.42661, 1.30958 and 0.62599 from the edge for the four lines. From there on the first part's rail on the bottom starts past the line, on the other bottom face. It looks as if its end is only looked for on the first part's own bottom face. This was not checked in the code.

**Seen on** `main` at 54e2907924 (release 0.5.0): the refusals and the sizes named in the table are from there. The change for #3336 on top of #3248 gives the same ones.

On `main` some of the sizes marked "built" take too much, for example 2 with the line to (5, 8): 7.80287 for 7.74972. That is #3241, and with #3248 they are right. The refusals are not changed by it.

**Way round.** Merge the two bottom faces first, or chamfer before the split.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
