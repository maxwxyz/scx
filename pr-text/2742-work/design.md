# Working notes for issue 2742 (not a pull request text)

Nothing in the kernel is changed yet. The two programs beside this file are examples of
`scx-surfacing` (`cargo run -p scx-surfacing --example ...`): `reproduce.rs` measures main,
`corner_of_no_speed.rs` tries the corner below.

## Measured on main 04d36cc6ec

Block 20 x 10 x 10 with a flat top beside one whose top is tilted by 5 degrees, the chain along
both top front edges, a line 20 in front and at the bottom as the other section.

| Case | `loft_blend` today |
|---|---|
| tilted across the chain, 11 stations | one face, 0.538 and 4.917 degrees off the tops |
| tilted across the chain, 41 stations | one face, 0.537 and 4.632 degrees off |
| tilted along the chain, 11 stations | one face, 2.320 and 2.470 degrees off |
| tilted along the chain, 41 stations | one face, 1.847 and 2.379 degrees off |

`section_frames` refuses both chains (`NoSupport`): the front face bounds both edges and keeps
none of the way the loft leaves.

## What geometry allows at a joint of the chain

- The tangent planes meet in a line across the chain: a common way to leave exists, both strips
  take it (`ChainLine::corner`), and each stays tangent to its own face.
- The planes are turned about the chain (or share a plane but not the curvature asked for): both
  hold only the chain's own direction. No regular shared edge is tangent to both faces there. What
  is exact: both strips leave that one vertex at no speed. Each is then tangent to its own face
  everywhere along its edge, and the shared edge leaves between the two.
- Planes turned about the chain at G2 or G3: the shared edge would need a second derivative of
  zero too, which the curve check refuses. A refusal by name.

Tried: two strips whose first two rows meet at the joint sew into one sheet, and the full check
finds nothing in it (two faces, seven edges). One strip alone fails the check at that end
(`StartPoles`), since only an edge between two tangent faces may stop there. So the result has to
be the sewn sheet.

## Plan

1. `scx_make::blend`: a blend whose stations lie where the caller says along `v` and whose ends
   leave each station with a share of their speed. The station's curve is its own curve in the face
   run through as `s(u)` with `s' = f v`, `s'' = 2 (m - 1) (1 - f) v / h`, so the higher terms stay
   exact: `c' = s' d`, `c'' = s'^2 k + s'' d`, `c''' = s'^3 k' + 3 s' s'' k` square to `d`. The
   share falls as `1 - (1 - x / r)^3` to the joint. With no shares given the result is bit for bit
   today's.
2. `ChainLine`: the joints with the faces either side, the angle between them and the difference of
   curvature; frames at given places.
3. `scx_surfacing::bridge`: a loft over sections that are chains or points, a strip per edge, one
   fit across joints that are smooth (split after), broken where they are not, sewn into one sheet,
   the full check on it; and the query where the face beside the chain changes.
4. `loft_blend` and `blend_between` keep their results and refusals.
