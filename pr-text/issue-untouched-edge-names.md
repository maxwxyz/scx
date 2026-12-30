Chamfering an edge past a bore leaves an edge it doesn't touch with two names

**What you do**

You chamfer one top edge of a block that a bore cuts into two pieces. The bore also cuts the bottom edge below it into two pieces. The chamfer doesn't reach that far down.

To build it (mm):

- Block from (0, 0, 0) to (70, 25, 15).
- Bore of radius 5, straight through, its axis at (20, 2). It cuts the front edges at x = 15.417 and x = 24.583, at the top and at the bottom.
- Chamfer both pieces of the top front edge by 8.

**What comes out**

The body is right. The names of the bottom front edge are not:

- The right piece of the bottom edge, from x = 24.583 to 70, leads back to both old pieces.
- The history says that the right piece was merged into the left one, and that the left one was then split into two.
- Both vertices between them lead back to both pieces as well.

Neither piece was touched: each has the same ends and the same line as before.

**What you expect**

Each piece of the bottom edge keeps its own identity, or leads to itself only. There is no merge and no split in the history.

**Why it matters**

A later step that refers to the right piece now finds two edges, and one that refers to the left piece too. This is the same trouble as in #2998, there for the edges that were picked.

**Where it seems to come from**

I think the bore is filled for the chamfer and cut again after it (`past_opening` in `crates/scx-blend`). Filling joins the two pieces of the bottom edge, and cutting splits the joined edge again. #2998 gives the picked edges their own names back, but not the others.

**Version**

Main at `54e2907924`, release 0.5.0. The fix for #2998 doesn't change it.

**Done when**

- In the block above, the bottom edge's pieces keep their identity, with no merge and no split in the history.
- A test holds it, with the bore's seam in several places.
