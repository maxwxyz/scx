scx-step: the representations that are one shape are found once for a file

Part of #436.

## Problem

A STEP file can write one shape in several representations and join them by relationships without a transformation. The walk of the product tree looked for all that are joined at every use of a part, at every mapped item and at every placement of an occurrence. Each search asked a list whether it had a representation already, so it cost the square of their number. A file needs few bytes for a representation and few for a use: 500 joined representations in a part used 96,000 times are a file of 63 kB, and reading it took 6 seconds, 10.6 with placements.

## Change

- `products::related::Related` (new) forms the groups of joined representations in one pass over the relationships, before the walk. Every question about them is answered from it: all that are one shape, the representations of a part, whether a representation is one of a part's. `external.rs` had a pass of its own for the same groups and now uses this one.
- The walk of a mapped item goes in the order of a search from the representation that is copied. That order says which body is placed first and which warning comes first, so it is kept: the search is made once for each representation it starts at.
- The representations of a part, and the placement of an occurrence, are worked out once and used for each instance.
- A body listed in several of a part's representations is placed once. The pass that takes out the others went over all bodies placed so far at each instance; it now goes over those of the instance.
- Nothing is walked any more after a limit has ended the walk. Before, each further instance still did its searches.
- A shape copied more than 32 deep is said once. The message was made and compared with all others at each copy.
- Rings and long chains need no limit of their own: each representation joins one group, and a search looks at each relationship from either side at most once.

`scx-p21` is not changed. It uses the same relationships to tell the two sides of a placement apart, and forms its groups once per file there since the change for placements listed in plainly linked representations (`product/sides.rs`).

## Before and after

Time of `scx_step::read` on a file already parsed, in the build the tests use (opt-level 2). Before is `main` at 3d2378fa. The slow runs before were made side by side, once each.

| File | Size | Before | After |
|---|---|---|---|
| chain of 500 representations, used 96,000 times | 63 kB | 6.04 s | 0.012 s |
| the same, each use with a placement | 108 kB | 10.6 s | 0.014 s |
| ring of 500, used 96,000 times | | 6.06 s | 0.012 s |
| 500 joined to one, used 96,000 times | | 2.97 s | 0.013 s |
| chain of 500, used 2,000 times | | 0.121 s | 0.002 s |
| chain of 500, used once | | 0.0015 s | 0.0013 s |
| no relationship, used 96,000 times | 11 kB | 0.54 s | 0.012 s |
| shape of 500 copied by a mapped item, used 96,000 times | | 0.039 s | 0.012 s |
| chain of 20,000, used once | 2.1 MB | 0.138 s | 0.056 s |

The times are not in a test. The tests count representations looked at: for a part of 500 joined representations it is the same number for 1 use and for 32,768.

## Result and order are the same

The whole result of `read` (bodies, product tree, warnings, in their order) was compared with that of `main` at 3d2378fa, as a hash of its debug output:

- 6,000 random product structures with chains, rings, mapped items, nested parts and faults: the same. 3,269 of them place bodies.
- The 128 STEP files in the repository: the same.
- The 33 STEP files of the NIST PMI set: the same.

## Limits

- The walk still visits every representation of a part at every use, up to its limit of 100,000 visits. Only the search for them is made once.
- #492 and this change touch the same functions of `products.rs`. Whichever lands second has to be merged by hand; both have tests that hold what they changed.

## Tests

In `src/products/related/tests.rs`:

- `the_groups_and_searches_are_those_of_a_plain_search`: 400 random sets of relationships against the search as it was made before, with its order.
- `a_part_used_many_times_has_its_representations_looked_for_once` and `a_shape_copied_many_times_is_searched_once`: the counted work does not grow with the uses.
- `a_long_chain_a_ring_and_a_star_are_searched_in_one_pass`: 20,000 representations each.
- `shapes_that_copy_themselves_end_at_the_limits`: 400 representations in a ring, each with a copy of another.

## Checks

On 85a28a5d, which is on `main` at 3d2378fa:

- `cargo metadata --locked` for the workspace and for `crates/scx-lab`, `cargo xtask lint`, `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- The whole tests of `scx-step`, `scx-p21`, `scx-iges`, `scx-cadir`, `scx-cadir-model` and `scx-rig`, with the 33 NIST files: 1,531 passed, 0 failed, 10 not run (those the crates mark as ignored). The six long ones of `coil_groove_tip_chamfer` and `coil_groove_tip_feet` are among them.
- The cases of `scx-difftest` for STEP files, their replays and recorded calls (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`): 29 passed, 0 failed.

The comparison with `main` and the times above were made on e473e462. The commit after it changes only the tests, their counter and a comment.
