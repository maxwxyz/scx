scx-blend: Both ends of a bar in one call are refused on planes where a boss stands over the first rim's chamfer

A short bar with a boss off its axis on one end. The rim at that end is chamfered so wide that the chamfer runs in under the boss, and
the rim at the other end is chamfered in the same call. The two are 24 apart and do not come near each other. The call is refused
with the second rim's blend named as in the way of the boss. One after the other both are built, and so they are in one call where the
bar is longer, or where the same body is held as nets.

## Shape (mm)

1. Bar: a cylinder of radius 12 and height 24 on the origin, axis +z, its seam at +x.
2. Boss: a cylinder of radius 7 from z = 21 to z = 27, its axis at x = -2, united with the bar.
3. Equal chamfer of 5 on the bar's upper rim and a second one on its lower rim, each in an ask of its own.

## Result

Release 0.9.0 (6a39924916), `Prove` and `Sample` alike. Rounds of the same sizes do the same.

| Height of the bar | Upper rim | Lower rim | One call | One after the other |
| --- | --- | --- | --- | --- |
| 24 | 5 | 5 | `Kept` (`OtherRound`) | 9718.774722 |
| 24 | 5 | 1 | `Kept` (`OtherRound`) | 10493.700910 |
| 24 | 5 | 0.1 | `Kept` (`OtherRound`) | 10529.976880 |
| 24 | 4 | 4 | `Kept` (`OtherRound`) | 10250.955647 |
| 24 | 2, clear of the boss | 5 | 10365.161362 | 10365.161362 |
| 60 | 5 | 5 | 26004.791038 | 26004.791038 |

The place of the bar's seam makes no difference (0°, 90°, 180°). Both rims in one ask are refused the same way.

The `scx_bodyq::nurbs_twin` of the body, 24 high with 5 and 5, is built in one call: 9718.774722 at 90° and 180°. At 0° it is
refused for #3841.

The same on main 40e3be1075 (release 0.10.0) with the change for #3841 merged in. There the nets are built at 0° too.

## Expected

The bodies of the last column in one call too. 9718.774722 is the bar and the boss (π · (144 · 24 + 147)) less 811.578102 for each
chamfer, plus the 22.772596 that stay under the boss.

The boss is kept by a column of its foot carried down into the bar. The refusal looks as if that column, or the box it is read by, were
taken to reach the lower rim's blend at the bar's other end: with the bar 60 high it does not.

Found while working on #3841.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
