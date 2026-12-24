scx-step: an import names what the file holds and no reader takes

## What changes

An import now says which content of the file it did not use. Each kind of content gives one warning, `ImportWarning::Unused { what, count, first }`: a name, the number of records and the entity id of the first one. For NIST's `nist_ctc_01_asme1_ap242-e1.stp`:

```
not used: drawn annotations, 23 record(s), first #607
not used: saved views, 1 record(s), first #16
not used: curves, 1 record(s), first #634
not used: attributes, 5 record(s), first #4296
```

- At most 100 groups are given (`MAX_UNUSED`). Past that, `ImportWarning::UnusedInAll { groups, records }` gives the totals.
- A kind without a group of its own is given by its entity name.
- A record counts once, as the outermost thing it belongs to. A callout with its annotations, curve sets and text is one drawn annotation.
- Points, units, styles, dates and link records are not given.
- Files `scx` wrote give no group.

## Why

Until now such content was dropped without a word. A file with only free curves, or only a `FACE_BASED_SURFACE_MODEL`, gave `NoBodies` and no reason.

## How

- `unused.rs` holds the search. It is one call at the end of `read`, so `import` reports it too. It uses loops and no recursion, and visits each record a fixed number of times.
- `unused/kinds.rs` holds the tables. **A change that adds a reader moves the kind's line from `GROUPS` to `KNOWN`.** A unit test checks that the lists are sorted and that no kind stands twice.
- Four things the kind alone does not tell are looked up: bodies that belong to no product, the items of a constructive geometry representation, curves, surfaces, faces and shells a shape representation lists by themselves, and documents that stand for a product (dimensioning standards). A listed curve or surface that a body of the read is made of is used and not reported.

## Decisions to check

- `nist_ctc_01` gives two groups more than the 23 callouts and the one view named in the issue. Its curve set (#634, a set that holds one point) and its five `GENERAL_PROPERTY` records are in the file and no reader takes them.
- Construction geometry is reported even where PMI refers to it. The PMI reader gives its entity id, but nothing gives its shape.
- An unknown kind does not hide the records it refers to, because it may only point at them.

## Limits

These are not reported:

- a property without a `GENERAL_PROPERTY`
- placements in a constructive geometry representation
- a point a shape representation lists by itself (a centroid for validation is given so)
- a shell, face or curve that no representation lists, in a file that also has listed bodies
- the link records themselves

Steps 2 to 4 of the issue are not part of this change.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050313660: fixed in `57483c5b`. All curve kinds of the table count as free curves where a shape representation lists them; a basis curve that is not listed stays unreported. A unit test keeps the two lists together.
- 5050324719: fixed in `57483c5b`, the same fault.
- 5050324720: fixed in `559bca11`. The items of a `GEOMETRICALLY_BOUNDED_2D_WIREFRAME_REPRESENTATION` are looked at.
- 5050313666: fixed in `572ab640`. A ring that a record outside it holds counts with that record; a ring nothing holds still gives one record.
- 5050324722: fixed in `b4d12b38`. `ASSEMBLY_COMPONENT_USAGE` is a known kind. It was the only entity name the readers take that the table lacked.
- 5050503035 and 5050508878: fixed in `63b27f62`. The search for what a record holds no longer looks at the group, and goes on through curves, edges and what joins them. A listed curve counts with its callout, its curve set or the composite curve it is part of.
- 5050503030: fixed in `2dfe6b12`. A surface, face or shell a shape representation lists by itself gives the group "surfaces". One that a body of the read is made of gives none.

Each has a test that fails without its fix.

## Checks

final: `2dfe6b127dcedfa0214d40ec2e1c8de2ddb6aef6`

Based on main `3e3dc893`. The branch merges with main `b5333a66` without conflicts; the two commits since the base touch neither `scx-p21` nor `scx-step`.

All on `2dfe6b12`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 856 passed, 0 failed, 11 ignored (none of the ignores is new). Among them `unused` (18 tests) and `write` (60 tests), which also check that no file the writer wrote gives a group.
- `cargo test -p scx-p21`: 120 passed, 0 failed
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

The review fixes change one group in the 33 NIST files and none in the 123 STEP files of the repository. In `nist_stc_07_asme1_ap242-e3.stp` the curve #56 stands in the geometric set #46, which is reported, and no longer counts beside it.

Not run: the tests of the other crates, and CI.

`nist_ctc_01` is checked only where `SCX_CORPUS_CACHE` is set. Without the file the test says so and passes, as the other NIST tests do.
