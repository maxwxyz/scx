scx-p21: an option to take the whole records of a file without its end

## What changes

A STEP file that ends before `END-ISO-10303-21;` (a download that stopped, a full disk) can now be read as far as its records are whole. The option is off by default, and without it such a file is refused with `MissingEnd` as before.

```rust
let options = ParseOptions::default().taking_cut_off();
let parsed = parse_as(text, &options, &Unwatched)?;
if let Some(early) = parsed.exchange.ends_early {
    // early.line, early.references, early.records
}
```

- `Exchange::ends_early` says that the file ends early, on which line, how many references name a missing record and how many records those are. `Warning::EndsEarly` says the same.
- Only the end may be missing. A syntax error before it is refused as ever, and so is a file that ends before its first whole record.
- `parse` and `parse_with` keep their signatures and results.
- `write` writes a file with its end. `ends_early` is not part of the file.

Whether the result is still a part is the caller's decision.

## One change in `scx-step`

A file cut just before its `BREP_WITH_VOIDS` record leaves the solid's outer shell as a shell that nothing refers to. The reader takes such a shell for a closed solid, so the part came in without the faces of its voids. In a file that ends early, a shell on its own is now read as a surface and never as material (`skeleton::unlisted_body`). Files with their end read as before.

## Why

One cut-off file used to give nothing at all, even where only the last two lines were missing.

## Limits

- `parse_as` takes text, as `parse` does. A caller whose file is cut inside a multi-byte character converts it first.
- `references` counts every reference without a record, including any the file had wrong by itself.
- The STEP `ImportReport` does not repeat the finding; the caller has it on the exchange.

Steps 1 to 3 of the issue are not part of this change.

Part of https://github.com/tangency-labs/scx/issues/427

## Checks

Based on main `3e3dc893`, head `aafd5368`. Main has moved to `b5333a66` since; the two new commits touch neither `scx-p21` nor `scx-step`, and the branch merges without conflicts.

All passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers) on `aafd5368`
- `cargo clippy --workspace --all-targets -- -D warnings` on `aafd5368`
- `cargo test -p scx-p21` on `aafd5368`: 126 passed, 0 failed. Among them `cut_off` (6 tests), which cuts a file after every byte and compares the records and the missing references with the list the file is made of.
- `cargo test -p scx-step` on `40d543c3`, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 838 passed, 0 failed, 11 ignored (none of the ignores is new). `aafd5368` differs from `40d543c3` only in one test file of `scx-p21`.
- The NIST tests of `scx-step --test write` on `aafd5368`, with the files in `SCX_CORPUS_CACHE`: 3 passed.
- `cargo metadata --locked` and the script tests in `.github/scripts` (32) on `aafd5368`

`scx-step --test cut_off` holds the checks of the issue. A 40 x 24 x 10 plate with a 6 mm hole and without its last two lines gives 7 faces and 9317.257 mm³ with 0 missing records. That plate and a block with a cavity, cut within every record and in both record orders, never give a solid with faces missing. This second test fails without the change in `skeleton.rs` (6 faces in place of 12).

Not run: the tests of the other crates, and CI.
