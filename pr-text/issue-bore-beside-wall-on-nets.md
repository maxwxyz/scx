scx-blend: On nets a bore's rim blended just past a wall beside it gives a wrong body, without a refusal or a finding

A block with a raised wall on it and a bore beside the wall. The bore's rim is chamfered or rounded so wide that the blend runs a
little way into the wall. On planes the body is right. On the same body held as nets the blend takes too little away: for a chamfer
of 3 it takes 142.73 or 52.99 in place of 195.72, by where the bore's seam lies. The full check finds nothing.

## Shape (mm)

1. Block: 40 x 40 x 10, from (-20, -20, 0).
2. Wall: 12 x 40 x 15, from (-20, -20, 5), united with the block. Its flat side stands at x = -8 and goes up from z = 10.
3. Bore: radius 6 about the z axis, through the block, its seam at the angle in the table.
4. `scx_bodyq::nurbs_twin` of the body.
5. Equal chamfer or round of the bore's rim at z = 10, alone, with geometry promoted.

## Result

Release 0.9.0 (6a39924916), `Prove` and `Sample` alike. All bodies are given out as `Solid` without a finding (`Scope::Full`).

| Blend | Right (planes, all seams) | Nets, seam at 0°, 45°, 90°, 270° | Nets, seam at 180° (under the wall) |
| --- | --- | --- | --- |
| Chamfer 2 (touches the wall) | 19585.250841 | right | right |
| Chamfer 2.5 | 19535.237424 | **19587.809649** | **19616.454420** |
| Chamfer 2.9 | 19486.646502 | **19540.976420** | **19614.696727** |
| Chamfer 3 | 19473.305176 | **19526.292503** | **19616.039318** |
| Chamfer 3.1 | 19459.484009 | **19510.013484** | **19618.497169** |
| Chamfer 3.5 | 19399.368443 | right | right |
| Chamfer 4 | 19313.210595 | right | right |
| Round 2.5 | 19613.778171 | **19635.434577** | **19647.370238** |
| Round 3 | 19588.292873 | **19609.963425** | **19647.356092** |
| Round 3.5 | 19557.770138 | right | right |

- With the wall's side at x = -7 the same sizes go wrong: chamfer 3 gives 19920.069455 and 20032.128455 in place of 19883.171265.
- With promotion off the nets give the right body for the chamfer and the round of 3: 19473.305185 and 19588.292980.
- The wrong bodies have 12 faces, the right ones 10.
- The two wrong amounts add up to the right one at each size: 142.734142 + 52.987327 = 195.721469 for the chamfer of 3. It looks as if
  the blend's cut came in two pieces and only one of them was taken off, which one by the seam.
- Seams checked with promotion off: 0° and 90°.

The sizes were run again on main 40e3be1075 (release 0.10.0) with the change for #3841 merged in: the same wrong volumes.

## Expected

The volumes of the second column, at every seam, or a refusal by name. They are those of an independent integral: the block, the wall
and the bore, less the blend's ring about the bore, cut off at the wall's side.

The sizes that go wrong are those whose contact circle passes the wall's side by little. At a contact circle of 9.5 the body is
right, at 9.1 it is not.

Found while working on #3841, which does not change these bodies.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
