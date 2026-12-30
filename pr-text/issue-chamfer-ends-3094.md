Two more wrong chamfers found while working on #3094. Both are on `main` at 9d933c0baf, both come back as a clean body with no warning, and the change for #3094 does not touch either.

---

## Issue 1: A chamfer takes too much where its edge is split in two near a curved end face

**What happens.** Take the plate of #3094, 5 long: 30 high, outline `(0, 0)`, `(5, 0)`, `(5, 12)`, `(0, 12)`, closed by the arc of 6.5 about `(-2.5, 6)` the long way round. Draw the side at `y = 0` as two lines that meet at `(2, 0)`. Chamfer both lower edges at `y = 0` as one chain, with the same distance on both sides.

The end face at the arc is carried on into the plate. It cuts the first piece only. The part of the second piece that it should cut is taken off whole.

| Size | Edge in one piece | Edge in two pieces | Too much |
|---|---|---|---|
| 1.3 | 3.54504 | 3.54504 | 0 |
| 1.4 | 4.06317 | 4.06330 | 0.00013 |
| 2 | 7.74972 | 7.80287 | 0.05315 |
| 4 | 25.45645 | 28.06810 | 2.61165 |
| 8 | 76.08401 | 104.59857 | 28.51456 |

It starts where the carried on end face passes the joint, at size 1.31. What is taken too much is the prism between `x = 2` and the end face: 2.61165 for 4 and 28.51456 for 8 by a plain sum of strips, the same digits.

Exact and sampled proofs give the same. The full check finds nothing. With the joint at `(4, 0)`, the farthest the end face reaches, 1.3, 4, 5 and 8 are right. A round with `SurfaceExtension::Follow` on the same two edges is right: 40.23660 for a radius of 8, in one piece and in two.

**Done when**
- The chamfer takes the same from an edge in two pieces as from one, or is refused by name.
- A test holds sizes 1, 2, 4 and 8 with the joint at 0.5, 2 and 4.

**Way round.** Merge the two pieces of the edge first.

---

## Issue 2: A chamfer beside a leaning cylinder adds a bump outside the plate

**What happens.** The same plate, 3.9 long, but the round end is a cylinder of 6.5 whose axis leans by 0.05 in `x` per 1 in `z`, away from the plate: through `(-2.5, 6, 0)` along `(-0.05, 0, 1)`. Chamfer the lower edge at `y = 0` with 10 on both sides.

On the bottom the carried on cylinder passes the far side at `x = 3.9` by 0.108. Higher up it does not, so it never meets the chamfer's other end. The chamfer itself is whole. But the end face is left standing past the far side, and the body has material where the plate had none.

| Size | By hand | scx | By hand with the bump left on |
|---|---|---|---|
| 4 | 17.14663 | 17.14663 | 17.14663 |
| 10 | 62.15336 | 62.00589 | 62.00589 |
| 11 | 73.02763 | 72.88016 | 72.88015 |

The full check finds nothing: the body is sound, only not the plate's chamfer. At 8 the ends do cross, and #3094 covers it.

**Done when**
- Such a size keeps the body inside the plate, or is refused by name.
- A test holds 4, 10 and 11 on this plate, and a plate 5 long beside it (117.00589 for 10).

**Way round.** Stay below the size at which the cylinder passes the far side on the bottom, 4.82 for this plate.
