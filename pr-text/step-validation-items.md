scx-step: validation values of single bodies, faces and edges, a part's bounding box, and a limit for each kind of value

Part of #428 (points 4, 7 and 8).

Base: `claude/step-validation-assembly` (`18d82809`, merged in). Head: `claude/step-validation-items`. Third of the stack.

final: `11314ada73a8e259d5ce7d5aa013e6aba4ab1a8f`

## What changes and why

**Values of a part's items (point 4).** A file can state the volume of one body, the area of some faces or the length of an edge. It does so on a `SHAPE_ASPECT` that names the items. `compare` now reads both ways of naming them (section 4.5 of the CAx-IF practice): `GEOMETRIC_ITEM_SPECIFIC_USAGE` or `ITEM_IDENTIFIED_REPRESENTATION_USAGE`, and the older `SHAPE_DEFINITION_REPRESENTATION`. The answer is on `On::Aspect`. `measure_items` measures the faces and edges the file states a value of and no others.

When writing, `WriteOptions::item_validation` asks for bodies, faces or edges. It is off by default, because each item costs about ten entities.

**Bounding box of a part (point 7).** The writer states the tight box of each part by two `bounding box corner point`s. `compare` judges the two corners together, in either order, when the caller gives the boxes (`Found::boxed`).

**Limits by kind of value (point 8).** `Limits` has one for volume, area, length, centre, box corner and notional centroid. The defaults are the practice's examples (section 4.13.3): 0.5 % for volume, area and length, 0.02 mm + 0.1 % of the size for a centre, 0.5 % of the diagonal for a box corner. The caller changes them with `Found::within`.

## Decisions

- The size a centre's limit goes by is the diagonal of the part's box. Without boxes it is the least diagonal the volume allows, which is stricter.
- `check` keeps its one limit of 0.1 %. `compare` can therefore say `Matches` where `check` reports a mismatch.
- Bodies the file hides (`INVISIBILITY`) are left out of a part's box: section 4.11 asks for visible elements only. The NIST file FTC 07 needs this, it differed by 35 mm otherwise.
- The box is written by default, since it is two points for each part. A box that cannot be found, and an item that cannot be measured, are listed in `Written::omitted`; the other values are written.
- The box is written by the points the bodies reach (`tight_body_boxes`), not by the certified box. That one is grown by the body's zone, 0.00001 mm on every side, and would put points outside the part into the file. Where the two are more than 0.001 mm apart, the certified side is written: the search may not have proved a bulge there.
- An edge's length is stated on its `EDGE_CURVE`. A body written as several solids is named in one `ITEM_IDENTIFIED_REPRESENTATION_USAGE`.
- An aspect that lists something that is no reference is not checked, since the total of the rest is not its value.

## Limits

- Centres of faces and of edges are `NotChecked`: `scx-mass` has no centre of a face or an edge.
- An edge that several edges of the built body stand for is not measured, and its length is `NotChecked`.
- The box of an assembly or an occurrence is not compared; the practice has boxes for parts only.
- Subtypes of `SHAPE_ASPECT` written as a simple instance are `NotChecked` (`NotOfAPart`).
- `scx-bodyq` moves from a dev-dependency to a dependency of `scx-step`. It was already below it through `scx-check`. The lock files of `scx-bench` and `scx-pin-record` were changed by hand, because they need the pin's checkout to be resolved.

## Checks

On `11314ada`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 890 passed, 0 failed, 11 ignored (those the crate marks so), in 45 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 121 passed, 0 failed.
- In the NIST files no value differs. The 37 values `main` finds right match, and so do 41 values of single items and 4 bounding boxes, which were not compared before.

`cargo metadata --locked` for `prototypes/motor-demo` passed on `95985d2a`; its lock file and the manifests are the same since.
