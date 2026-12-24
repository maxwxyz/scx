scx-p21: a second REFERENCE section takes the place of the first in the count of missing records

Follows https://github.com/tangency-labs/scx/pull/458, which has to land first: this branch starts at its head `355583b3`.

## What changes

`EndsEarly` counts the references of a cut-off file that name a missing record. A name its REFERENCE section gives is not missing. In a file with two REFERENCE sections the exchange keeps the last one, but the names of the first stayed in the count where the last holds no whole entry, so `references` and `records` were too low. The names are now forgotten where a REFERENCE section begins.

Only the two counts of a file read with `taking_cut_off()` change, and only for a file with two REFERENCE sections.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050927303: this is right and fixed in `c8853e56`. `given` is emptied where a REFERENCE section begins. Where the file ends within the second section, the exchange still has the first, and its names count as before.

It has a test that fails without the fix.

## Checks

final: `c8853e564068a48a1a8bdfdaac6498c13dfaa8f7`

All on `c8853e56`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-p21`: 136 passed, 0 failed. The new cases are in `cut_off` (16 tests), in `a_cut_reference_section_names_its_whole_entries`.
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 839 passed, 0 failed, 11 ignored (none of the ignores is new)
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

Not run: the tests of the other crates, and CI.
