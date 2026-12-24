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
- Four things the kind alone does not tell are looked up: bodies that belong to no product, the items of a constructive geometry representation, curves a shape representation lists by themselves, and documents that stand for a product (dimensioning standards).

## Decisions to check

- `nist_ctc_01` gives two groups more than the 23 callouts and the one view named in the issue. Its curve set (#634, a set that holds one point) and its five `GENERAL_PROPERTY` records are in the file and no reader takes them.
- Construction geometry is reported even where PMI refers to it. The PMI reader gives its entity id, but nothing gives its shape.
- An unknown kind does not hide the records it refers to, because it may only point at them.

## Limits

These are not reported:

- a property without a `GENERAL_PROPERTY`
- placements in a constructive geometry representation
- a shell, face or curve that no representation lists, in a file that also has listed bodies
- the link records themselves

Steps 2 to 4 of the issue are not part of this change.

Part of https://github.com/tangency-labs/scx/issues/427

## Checks

Based on main `3e3dc893`, head `e469664b`. Status 2026-12-24 21:00 UTC.

Still running on `e469664b`: `cargo test -p scx-step` with the NIST files in `SCX_CORPUS_CACHE`, among it the two `coil_groove_tip` tests, then `scx-iges` and `scx-cadir`. So far 330 tests in 21 test binaries passed and none failed.

Passed before the last commit, which changed one line of a test for Clippy:

- `cargo test -p scx-step --test unused --test write`: 11 and 60 passed, 0 failed.

Not run yet: `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` on this commit.
