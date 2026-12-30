# Plan for #936: the other instructions for a region of a ply

Work branch: `claude/ply-local-instructions-179863445632351`, on main at `54e2907924` with the head of PR #2565 (`cda36e4949`) merged in. Nothing is pushed to the branch of #2565.

## What the standard says

Checked in the edition 4 long form (ISO/TS 10303-442 ed-7, `mim_lf.exp`) and in the CAx-IF practice "Composite Materials" 4.4, section 4, figures 31 to 37.

| Group | Kinds | Location |
|---|---|---|
| Area | `NO_SPLICE_AREA`, `DARTING_AREA`, `FIBER_ORIENTATION_ANGLE_TOLERANCE_DEVIATION_AREA`, `MANUFACTURING_EDGE_OF_PART`, `MANUFACTURING_EDGE_OF_PLY`, `PLY_DROP_OFF_STAY_OUT_AREA`, `PLY_WRINKLE_ALLOWANCE_AREA`, `POTTING_AREA`, `STITCHING_AREA`, `SURFACE_POROSITY_ALLOWANCE_AREA`, `SURFACE_PREPARATION_AREA` | outline and frame |
| Line | `GUIDE_CURVE`, `EDGE_SEALING` | curve |
| Point | `STRATEGY_POINT`, `CORE_SAMPLE` | point |

- **The two manufacturing edges are areas, not lines.** The schema has them under `area_based_llai`, and figure 34 lists them with the areas. So they need an outline and a frame here.
- All kinds have no attributes of their own. The ply, the location and the document hang on them the same way as on a no-splice area.
- The document is a product of the category `document`. A `PRODUCT_DEFINITION_RELATIONSHIP` joins its definition to the instruction. The figures don't say which end is which. The schema also has a definition of its own for each kind, such as `GUIDE_CURVE_LLAI_SPECIFICATION`.

## Not interpreted, but named

- `BUTT_SPLICE_AREA` and `OVERLAP_SPLICE_AREA`: they also state a gap or an overlap width, a stagger distance, a direction and a number of repeats (figures 35 and 36). Without these the rule would look complete and not be.
- `USER_DEFINED_LLAI`: its meaning is free text.
- An instruction written only as one of the general kinds, and a specification that no instruction names.

Each goes to `Composites::unread` with its name and entity number.

## Change

1. **Reader.** `NoSpliceArea` becomes `Instruction` with a `kind`, and `Composites::no_splice_areas` becomes `instructions`. How the ply is found stays as it is. A line needs one curve, a point needs one point, an area needs its outline and frame. What is missing is reported on the instruction, and it never moves to a ply that looks the same.
2. **Documents.** The link is read from either end. Three answers: no document, a document with its id, name and version, or a link that leads nowhere, which is also reported. No document is ever opened.
3. **Writer.** The same kinds, in the form of #2565, with the document if one is given. Edition 4 only: in edition 3 the instruction is listed as left out, and strict mode refuses.
4. **API.** `NoSpliceArea`, `AreaLocation`, `no_splice_areas` and the three `NoSplice...` causes of release 0.5.0 get the general names. That is an API break, and the text will say so.

## Tests, first

- Two plies P and Q that are alike. Q has a no-splice rectangle, a guide curve and a strategy point at (4, 2). The plate is placed at 0 and at 80 mm: the point is at x = 84 in the second place.
- Move the point to (5, 2), swap P and Q, write edition 4, read it again: all three are still on Q, the point is at x = 85, and the thickness is 0.25.
- Remove Q: three findings, none of them on P.
- Edition 3: listed, and strict mode refuses.
- Document there, not given, and leading nowhere: three answers.
- Every kind of the table goes out and comes back as itself, simple and complex. Every other kind is named with its number.
- The tests of #2337 and #2565 stay, with the new names only.
