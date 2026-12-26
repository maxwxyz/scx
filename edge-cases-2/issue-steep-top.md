Turning or drafting a face until it reaches the opposite edge is refused, while lowering it there works

## What happens

Tilt the top of a block about one of its edges. Up to just under 45° a slanting top is made. At 45° the top reaches the opposite foot edge, one side face is used up and a wedge should be left. `move_faces` with a turn and `draft_faces` refuse this and every steeper angle with `EdgeVanishes`. When the same end is reached by lowering a top that slants already, both `move_faces` and `offset_faces` build the wedge.

![A block whose top is turned by 30, 45 and 60 degrees](https://raw.githubusercontent.com/maxwxyz/scx/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2/images/steep-top.png)

## Smallest example (mm)

- Block 10 x 10 x 10 with a corner at the origin.
- Turn the top about its edge at x = 0 by 45°, falling towards x = 10. Or draft it by 45°, with the pull along x and held at the plane x = 0.

## Expected

A wedge with five faces and 500 mm³. At 60° a wedge of 288.675135 mm³, whose foot is 5.7735 long.

## Actual at ab25196efe0128a8fde98d4703dfd9d38e8ada3c

| asked | expected | `move_faces` (turn) | `draft_faces` |
|---|---|---|---|
| 30° | 711.324865 | right | right |
| 44.99° | 500.174502 | right | right |
| **45°** | 500 | refused, `EdgeVanishes` | refused, `EdgeVanishes` |
| **45.01°** | 499.825498 | refused, `EdgeVanishes` | refused, `EdgeVanishes` |
| **60°** | 288.675135 | refused, `EdgeVanishes` | refused, `EdgeVanishes` |

For comparison, the same block with a top that already falls from 10 to 5, lowered along z:

| lowered by | expected | `move_faces` (shift) | `offset_faces` |
|---|---|---|---|
| 4.99 | 251 | right | right |
| 5 | 250 | right | right |
| 6 | 160 | right | right |

## Where

A shift and an offset first read which faces close on the way and take them off. A turn does not: [`level_asks`](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-local/src/motion.rs#L543) answers nothing for a rotation, so the faces are met as they are. The edge at the end of the side face then has its two ends in one place or crossed over, and [the replacement refuses it](https://github.com/tangency-labs/scx/blob/ab25196efe0128a8fde98d4703dfd9d38e8ada3c/crates/scx-local/src/replace.rs#L6899). The draft ends at the same refusal.

## Suggested steps

1. After a turn or a draft of plane faces, know the planes of the result before the body is closed. For a neighbour whose edge would vanish, ask whether its plane still bounds the body: between the planes round it, some part of it is left, or none.
2. If none is left, take the face off as the shift does, and let its neighbours meet each other. Say so with the same warning (`FaceUsedUp`).
3. Start with bodies of planes. The code for shifts reads the way of each plane at an even pace. A turn has no such pace, but the end alone decides what is left.
4. Tests: the first table, a turn that uses up two faces at a corner (a block whose top is turned about a diagonal), and a top turned so far that nothing is left, which must stay a refusal.

## Done when

- The rows for 45°, 45.01° and 60° give the wedge, with a clean full check.
- At 45° the body has five faces and no edge of length zero.

## Run it

The case is a small program, [`edge-cases-2`](https://github.com/maxwxyz/scx/tree/95a69131122f95c5d54ed43e73ee11c9d55e52be/edge-cases-2). In a checkout of scx:

```bash
git fetch https://github.com/maxwxyz/scx 95a69131122f95c5d54ed43e73ee11c9d55e52be
```

```bash
git checkout FETCH_HEAD -- edge-cases-2
```

```bash
cargo run --release --manifest-path edge-cases-2/Cargo.toml -- steep-top
```

## Related

#646 is a round post whose drafted walls meet in a point, #96 a second draft of a face that slants already. Neither uses up a plane side face.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
