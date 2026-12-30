# A hole's rim beside a rounded edge cannot be blended in a range of sizes

**What happens.** A block has a rounded top edge, and a hole near that corner cuts the side of the block. Chamfering or rounding the hole's upper rim works for small sizes and for large ones, but is refused for a range in between.

**Example** (mm):

- Block 60 x 50 x 30, the top edge at `x = 0` rounded 10
- Hole of radius 2.5 through it, its axis at `x = 14.5`, `y = 2.4`, so that it cuts the side `y = 0`
- The hole's upper rim chamfered with equal distances, or rounded

| Size | Chamfer | Round |
|---|---|---|
| 1.95 and 2.0 | builds | builds |
| 2.05 to 2.59 | refused, `blend_via_setback` | refused, `blend_via_setback` |
| 2.6 and more | builds (wrong by up to 0.08 mm³ on `main`, #2724) | the same |

A boss in the same place is refused for the same sizes.

**What is right.** Between 2.0 and 2.6 the blend's foot crosses the round's edge inside the block, close to the side. The blend exists there. Its volumes by hand, taken off by the hole's blend:

| Size | Chamfer | Round |
|---|---|---|
| 2.1 | 34.421294 | 14.245493 |
| 2.3 | 41.767944 | 17.230145 |
| 2.5 | 49.931540 | 20.557636 |

**Version.** `main` at `04d36cc6`. Not caused by the change for #2724, which leaves these sizes as they are.

**Done when**

- [ ] The rim builds at every size from 2.0 to 2.6, with the volumes above.
- [ ] A test holds the hole and the boss, chamfered and rounded.
