Chamfering an edge past a bore mixes up the names of the front faces, and the bore's wall loses its name

**What you do**

You chamfer one top edge of a block that a bore cuts into two pieces. The bore also cuts the front face below that edge into a left and a right one.

To build it (mm):

- Block from (0, 0, 0) to (70, 25, 15).
- Bore of radius 5, straight through, its axis at (20, 2).
- Chamfer both pieces of the top front edge by 8.

**What comes out**

The body is right. The names of the faces are not:

- The left front face leads to both front faces of the result, and so does the right one. The history says that the right one was merged into the left one, and that this one was then split in two.
- The bore's wall leads to nothing. The wall of the result is a new face that comes from nothing (`Free`).

If you chamfer only the left piece, the wall keeps its history, but the two front faces are mixed up in the same way. The chamfer doesn't touch the right one at all there.

**What you expect**

- The left front face leads to the left one only, the right one to the right one only. There is no merge and no split in the history.
- The bore's wall leads to what is left of it.

**Why it matters**

A later step that refers to one of the front faces now finds two, and one that refers to the bore's wall finds none.

**Where it seems to come from**

The bore is filled for the chamfer and cut again after it (`past_opening` in `crates/scx-blend`). Filling joins the two front faces, cutting splits the joined face again and makes the wall anew. The same happens to the edges, that is #3373.

**Version**

Main at `54e2907924`, release 0.5.0. The fixes for #2998 and #3373 don't change it.

**Done when**

- In the block above each front face and the bore's wall lead to what is left of them and to nothing else.
- A test holds it, with the bore's seam in several places.
