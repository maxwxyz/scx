The full check cannot decide a cone that lies on a flat face along one line of its side

## What happens

A cone lies on its side on a block and touches it along one straight line. scx joins them correctly. The full check of the result then answers "undecided", because along that line the cone and the face are tangent and it cannot say in which order the faces follow round the line. For a cylinder lying on a block the same question is answered.

## Smallest example (mm)

- Block: cube 20.
- Cone: base radius 5, height 10, tipped so that one line of its side lies on the block's top.
- Join, then `check` with the full scope.

## Expected

"Clean". Volume 8000 + 250π/3 = 8261.799387799 mm³, 8 faces, two lumps that touch along a line.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

The volume and the faces are right. The check answers, at all four seams (0°, 37°, 90°, 180°):

```text
undecided: RadialOrder { at: [0, 11.18], why: Tangent }
```

A cylinder in the same place is "clean".

## Where

[`radial.rs`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-check/src/radial.rs#L1538-L1571) sorts the faces round an edge by the angle at which they leave it. For tangent faces it needs the curvature as a tie breaker. The comment there lists what is covered, "a cone's on its ruling" among them, through [`sections`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-check/src/radial) and `sides`. In this case none of the readers gives an answer. I did not trace why. A likely reason is the tip: the line runs up to it, the cone's curvature grows without limit there, and no bound holds over the whole line.

## Suggested steps

1. Run the reader for cones on the line without its last piece at the tip, to see whether the tip is the reason.
2. If so: the order cannot change along the line, because the cone lies on one side of its tangent plane everywhere. One place away from the tip decides it for all.
3. Tests: this cone, a cone cut off below its tip, and a cone standing on its tip line in a groove.

## Done when

- The example is "clean" at all four seams.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a3_boolean -- --only cone-lying
```

## Related

Rows PF3355 and PF7645 added the readers for cones. I found no issue on this contact. The effect is small: the body is right, only the check does not confirm it.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
