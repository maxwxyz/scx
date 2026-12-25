scx-p21: reading a STEP file with many DATA sections no longer slows down with their number

Base: `main` at f61b022f77. No prerequisite. Independent of `claude/step-sliver-memory`.

## What changes

A STEP file holds its entities in one or more DATA sections. Nearly every file has one, but the standard sets no limit, and a section takes as little as 12 bytes. `Exchange::get`, which finds an entity by its number, searched the sections one after another. With as many sections as entities, every look-up walked the whole list, and what is built on it (product tree, attributes, units) took time with the square of the file size.

- **One index over all sections.** `Exchange::sections` is now a `Sections`: the same list, with an index of where each number is first defined. `Exchange::get` is one binary search however many sections there are. The read fills the index.
- **Same answers.** The first section that defines a number still wins, a number repeated within a section still keeps its first entity, and empty sections change nothing.
- **Never stale.** Every mutable access to the sections empties the index, and the next look-up builds it again.
- **A file of one section holds no index.** Its entities are sorted already and are searched in place, as before.
- **The other loops over the sections in `scx-p21`:** `in_id_order` and the warning for a number defined again in a later section now read the index; each built a map or set of its own before. `instances`, `len`, `is_empty` and the writer visit each section once per call and stay as they are.
- **One loop in `scx-step`:** the first free entity number was found by asking every section, once for every body. It is `Exchange::last_id` now.

## Interface

`Exchange::sections` was a `Vec<DataSection>`. `Sections` reads and indexes as a slice, has `push`, iterates by reference and by mutable reference, and is made from a `Vec` with `.into()`. Other `Vec` methods, such as `insert` or `clear`, are not there. One line of one existing test needed the `.into()`; no expected value changed.

## Measured

Release build, one entity per section, `N` products:

| File | | every number looked up | product tree read | file parsed | parse peak |
|---|---|---|---|---|---|
| 1,000 products, 10,003 sections, 0.80 MB | before | 110.0 ms | 211.6 ms | 17.8 ms | 6.8 MB |
| | after | 0.3 ms | 3.0 ms | 10.6 ms | 6.8 MB |
| 4,000 products, 40,003 sections, 3.27 MB | before | 3,356.5 ms | 6,111.3 ms | 45.2 ms | 27.2 MB |
| | after | 5.2 ms | 19.2 ms | 41.5 ms | 27.3 MB |
| 40,000 products, one section of 400,002 entities, 27.96 MB | before | 23.8 ms | 194.9 ms | 256.0 ms | 175.3 MB |
| | after | 18.6 ms | 154.7 ms | 225.1 ms | 175.2 MB |

One run each on a machine with other work, so read the last file as "no slower", not as a gain. The tests count comparisons and use no clock: a look-up among 4,096 sections takes at most 13.

## Limits

- The index takes 24 bytes per entity in a file of two or more sections. It replaces a set the read built and dropped, so the peak of the read is about the same, but the index stays for as long as the `Exchange` does.
- `Exchange::instances` still visits empty sections, once per call.

## Checks

Run at 5000230116dc1ce0af4b0d05e94a1bfb615d3783:

- `cargo nextest run -p scx-p21 -p scx-step`: 1,039 passed, 0 failed, 9 ignored tests skipped. Four of them are new: a look-up is one counted search, 400 seeded exchanges answer as the walk over the sections does (also after a parse, with its warnings), a change of the sections is seen, and one section holds no index.
- `scx-difftest`, the test files that reach the changed crates (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`), with all tests of `scx-rig`, `scx-iges` and `scx-cadir`: 219 passed, 0 failed. Read against the records in the repository, without a solidcore checkout.
- The whole of `scx-difftest`, on a local merge of this branch and `claude/step-sliver-memory` (not pushed): 863 of 865 tests passed. The other two, `t_booleans::form_twin_booleans` and `t_fillets::form_twin_fillets`, did not finish: the first ran out of memory on a machine of 16 GB, and the second was stopped to keep the rest from the same. CI leaves both out of its `difftest` job.
- `cargo xtask lint` (format, clippy with `-D warnings`, layers, headers): passed.

final: 5000230116dc1ce0af4b0d05e94a1bfb615d3783
