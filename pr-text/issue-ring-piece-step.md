# Offset or move one piece of a cut ring alone: build a step between curved faces

## What happens

A ring cut by a plane through its axis has pieces of one torus as faces. Offsetting one of them alone is refused, by the face offset and by the direct move. No wrong body is built.

Between flat faces scx already does what is asked for here: a block whose faces are cut in two gets a step wall when the top piece on one side is moved up. A block of 10 with the 4 wide piece of its top moved up by 0.5 is built with 1020 mm³, as it should be.

## Shape

- Ring: `scx_make::torus`, axis Z, radius of the middle circle 10 mm, tube radius 3 mm.
- Cut: `split_faces` with the plane X = 0. The body has three faces, all on the torus: the half with x < 0, and two quarters with x > 0, because the seam at y = 0 stays an edge.
- Request: move the half with x < 0 out by 0.5 mm.

Seen on 0.6.0, the same for the half and for each quarter:

| Call | Answer |
|---|---|
| `offset_faces` | `Unsupported(TopologyChanges)`: "the offsets change the body's topology" |
| `direct::move_faces` with `Motion::Offset` | `Refused(Move(TouchesBlend))`: "the move would tear faces tangent to the curved faces: remove the fillets first, or move with reblend" |

The second message doesn't fit: there is no fillet in this body.

## Why there is no edge to keep

The moved face has the tube radius 3.5 mm, the others still have 3 mm, about the same middle circle. The surfaces are 0.5 mm apart everywhere and never meet. At each end of the piece a new flat ring between the radii 3 and 3.5 has to close the body.

## Expected

| | Value |
|---|---|
| Area of each new flat ring | π · (3.5² - 3²) = 10.210176 mm² |
| Whole ring, r = 3 | 2π² · 10 · 3² = 1776.528792 mm³ |
| Whole ring, r = 3.5 | 2π² · 10 · 3.5² = 2418.053078 mm³ |
| The half moved, with its two steps | (1776.528792 + 2418.053078) / 2 = 2097.290935 mm³ |

The ends of the piece lie in planes through the axis, so it has exactly its share of the volume of its ring.

The new body has five faces: the three pieces and the two steps.

## Cases beside it

- One quarter moved out by 0.5 mm: 3/4 · 1776.528792 + 1/4 · 2418.053078 = 1936.909864 mm³. One of its ends is the seam, so the step stands on an edge that no cut made.
- The half moved by -0.5 mm has (1776.528792 + 1233.700550) / 2 = 1505.114671 mm³.
- A cut round the ring, in the plane Z = 0: the normals along the cut lie in that plane too, so the steps are flat rings, between the radii 13 and 13.5 and between 7 and 6.5.
- A cut beside the axis: the normals along the cut don't lie in one plane. The step is a ruled surface along them and not flat.
- If this isn't to be built, the direct move should refuse with a message that names the cut and not a fillet.

Part of what #1252 (t8) asked about. That issue's volume of 2418.053078 is the one of the whole ring, with all pieces moved together.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
