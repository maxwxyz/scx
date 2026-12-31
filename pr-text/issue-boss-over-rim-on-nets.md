scx-blend: A bar's rim chamfered under a boss is refused on nets, at one seam or beside a second chamfer

A bar with a boss off its axis on one end, the bar's rim chamfered so wide that the chamfer runs in under the boss on one side.
Held as planes and cylinders the body is built, the boss carried down to the chamfer. The same body as nets is refused with the
bar's seam at one place, and at every place if a second bar's rim is chamfered in the same call.

## Shape (mm)

1. Bar: a cylinder of radius 12 and height 24 on the origin, axis +z.
2. Boss: a cylinder of radius 7 from z = 21 to z = 27, its axis at x = -2, united with the bar. Its nearest side is 3 from the
   bar's rim, at -x.
3. A second bar of radius 12 and height 24 at x = 40, united too.
4. `scx_bodyq::nurbs_twin` of the body, no options.
5. Equal chamfer of 5 on the first bar's upper rim alone, or on both bars' upper rims, each in an ask of its own or in one ask.

The bar's seam is at the angle below, from +x toward +y. The boss's and the second bar's are at +x.

## Result

Release 0.6.0 (623d5272bd), geometry promotion on. `Prove`; `Sample` differs only where it is said.

| Bar's seam | Planes, both rims | Nets, the first rim alone | Nets, both rims, two asks | Nets, both rims, one ask |
| --- | --- | --- | --- | --- |
| 0° | 20576.118933 | `Kept` (`GapUnder`) | `Kept` (`GapUnder`) | `TooLarge { fits: 2.99 }`, `Sample`: `IntoMaterial` |
| 90° | 20576.118933 | 21387.697035 | `IntoMaterial` | `IntoMaterial` |
| 180° | 20576.118933 | 21387.697035 | `IntoMaterial` | `IntoMaterial` |

A chamfer of 4 does the same (planes: 21108.299858). One of 2 stays clear of the boss and is built everywhere.

## Expected

20576.118933 for both rims and 21387.697035 for the first alone, at every seam. An integration without the kernel gives the same: the
bars and the boss less the chamfers, the boss's circle left standing down to the chamfer.

At 0° the rim's middle is under the boss. The trace starts there, is told off the face, and the blend is taken as off the top all
round. The gap that leaves is found by the check at the end. From a start on the top the trace runs into the boss's foot, which
`IntoMaterial` says; with one rim on nets, and always on planes, the blend is then built.

Found while working on #3605. Starting the trace on the top at 0° too builds the first case there, and turns the two sizes and
gaps named for both rims into `IntoMaterial`, so the second case has to be built first.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
