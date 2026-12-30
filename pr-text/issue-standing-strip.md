A standing strip lofted along a rail on its edge tips over in the turn

**What you do**

You loft an open sheet between two straight sections that stand upright, along one rail that runs on the strip's top or bottom edge and turns between them. The sections are equal, so the strip should keep its height and go along with the rail.

To build it (mm, tolerance 0.004), with `loft_rails_space`, `RailFit::Scale` and `SpaceEnds::Open`:

- Section 1: the line from (0, -30, -5) to (0, -30, 5), drawn in the plane through (0, -30, 0) with the normal (0, 1, 0).
- Section 2: the line from (-25.980762, 15, -5) to (-25.980762, 15, 5), drawn in the plane through (-25.980762, 15, 0) with the normal (-sin 60°, cos 60°, 0).
- Rail: at z = 5, straight from (0, -30) to (0, -11.547005), round an arc of radius 20 about (-20, -11.547005) to (-10, 5.773503), and straight on to (-25.980762, 15). It turns by 60 degrees and is smooth all the way.

**What comes out**

One face, no warning, and an area of 953.395 mm² instead of 578.499 mm².

The strip has the same height of 10 everywhere, so its area is its height times the length of the rail:

- Each straight run: 30 - 20 tan 30° = 18.452995
- The arc: 20 · π / 3 = 20.943951
- Area: 10 · (2 · 18.452995 + 20.943951) = 578.499

| Rail, in the plane z = 5 | Turn | Expected | Measured |
|---|---:|---:|---:|
| Arc of radius 20 | 10° | 599.911 | 624.562 |
| Arc of radius 20 | 60° | 578.499 | 953.395 |
| Arc of radius 20 | 90° | 514.159 | 893.046 |
| Corner | 10° | 600 | 624.670 |
| Corner | 60° | 600 | 996.143 |
| Corner | 90° | 600 | 1066.132 |

The 10 and 90 degree cases have the same 30 before and after the point where the straight runs would meet. A rail at z = -5 gives the same areas.

The strip tips over between the sections. In the middle of the turn its top edge is on the rail, at (-2.679, -1.547, 5), but its bottom edge is at (-23.301, -13.453, -5). It should be right below, at (-2.679, -1.547, -5), and is 23.8 mm off. The strip leans by 67 degrees there and is 25.8 wide instead of 10.

**How to notice it**

Nothing is reported. The height of the sheet and its two ends are right, so its bounding box looks right too. Look at the sheet from above: it should be a line, and you see a surface. Or compare its area with the height times the length of the rail.

**Way round**

- Give the opposite edge as a second rail: 578.499.
- Or put the one rail at half the height of the strip, here at z = 0: 578.499.

**Where to begin**

`met_planes` in `crates/scx-make/src/loft/space.rs`. A straight section lies in every plane through its line, so the plane it was drawn in is not used. With only straight sections each one faces along the loft, towards the middle of the next. Here both planes then face the same way, along the chord between the two lines. The loft sees two parallel sections and no turn, and its middle runs straight along that chord. The rail is up to 11.9 mm to the side of the chord. The loft turns and stretches the section between the middle and the rail to reach it, and that tips the strip over.

This is not the cause of #2607. That one was about where a rail turns between sections that lean to each other, and the loft of this strip is the same before and after it.

Taking these planes is a documented choice (see the comment on `met_planes`), so there is a decision to make. Two ways I see:

- For straight sections along a rail, use the drawn plane where it is square to the rail at the section.
- Or face the section along the rail there instead of along the chord.

**Done when**

- The strip above has 578.499 mm² within the tolerance, with the rail on the top edge and on the bottom edge, and a test holds it for turns of 10, 60 and 90 degrees, with an arc and with a corner.
- Its bottom edge is right below its top edge all along.
- A rail at half the height and two rails keep the results they have today. A strip lying flat along its rail keeps the one it has with #2607.
- What can't be built so is refused by name, and is no tipped sheet.
