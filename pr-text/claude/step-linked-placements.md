scx-p21: placements listed in plainly linked representations say which side they are on

Part of #418 (https://github.com/tangency-labs/scx/issues/418), case 3.

## What was wrong

Some programs write the two items of an `ITEM_DEFINED_TRANSFORMATION` the other way round. `scx_p21::product::read` finds that out by looking which of the two representations lists which item, but it looked only in the two representations the relationship names. Where the items are listed in representations that are plainly linked to those two, crossed items went unnoticed: the part of the issue's example is placed at x = -50 instead of x = +50, with nothing left out and no warning. solidcore also asks the linked representations (`plain_link_groups`).

## What changes

- `src/product/sides.rs` (new): the representations are put into groups joined by relationships without a transformation, once per file (union-find, so a ring ends). Each group's items are sorted once and looked up by binary search.
- `src/product.rs`: the question "is this item listed on one side only" goes to the two groups instead of the two representations.
- An item that both sides list still says nothing about the order, as before.
- A link that a `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` uses to place a part never joins a group, even if it carries no transformation.
- Where both sides are in one group, the group cannot tell them apart. Then only the two named representations are asked, as before this change.

## Decisions to review

- The last two rules are stricter than solidcore's. They keep a placing relationship from merging an assembly with its part.
- The change is in `scx-p21` only. `product.rs` is touched in one place, because the work for #420 changes other parts of it.

## Limits

- An item listed only in a linked representation whose length unit differs is still read in the unit of the named representation, as before.
- The ledger rows 39958 and 39959 are not changed here.

## Base

`main` at 3e3dc893. Not stacked, independent of the branch for case 2.

## Checks

On 0f350de8:

- `cargo test -p scx-p21`: all pass (28, 30, 6, 36, 6, 14 and 6 tests).
- `cargo fmt --all --check` and `cargo clippy -p scx-p21 --all-targets -- -D warnings`: clean.

On b8a4593b, which differs only in the form of one test expression:

- With `product.rs` of 3e3dc893 five of the six new tests in `tests/linked_placements.rs` fail. The sixth holds behaviour that stays the same (sides linked to each other).

The new tests cover: crossed items listed only in linked representations, the usual order, one side listed, two links away, a shared origin on both sides, a ring of representations (three, 20000, and one linked to itself) and a placing relationship without a transformation.

Not run yet: `cargo xtask lint` over the whole workspace (running) and the tests of the crates above `scx-p21`.
