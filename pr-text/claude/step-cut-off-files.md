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
- Only the end may be missing. A syntax error that no further text could mend is refused as ever, also where it stands last (`#2=()`, `1E--2`), and so is a file that ends before its first whole record. Each refusal in the parser says where it is made whether more text could have mended it.
- After `END-ISO-10303-21;` no record can be missing. A signature or comment the file ends within is ignored with `Warning::TextAfterEnd`, and the file does not count as ending early.
- `parse` and `parse_with` keep their signatures and results.
- `write` writes a file with its end. `ends_early` is not part of the file.

Whether the result is still a part is the caller's decision.

## One change in `scx-step`

A file cut just before its `BREP_WITH_VOIDS` record leaves the solid's outer shell as a shell that nothing refers to. The reader takes such a shell for a closed solid, so the part came in without the faces of its voids. In a file that ends early, a shell on its own is now read as a surface and never as material (`skeleton::unlisted_body`). Files with their end read as before.

## Why

One cut-off file used to give nothing at all, even where only the last two lines were missing.

## Limits

- `parse_as` takes text, as `parse` does. A caller whose file is cut inside a multi-byte character converts it first.
- `references` counts every reference without a record in what was read (header, ANCHOR section, DATA sections with their parameters), including any the file had wrong by itself. A name the REFERENCE section gives stands for an instance of another file and does not count.
- The counts `Limits` allows follow the size of the text, as before. A cut text whose remaining part is much denser than the whole file can be refused for that, as `Exhausted`.
- The STEP `ImportReport` does not repeat the finding; the caller has it on the exchange.

Steps 1 to 3 of the issue are not part of this change.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050312784: fixed in `b1b08b22`. An error no further text could mend is refused at the end of the file too (`#2=()`, `1E--2`).
- 5050320270: fixed in `b1b08b22`, the same fault (`#2=A(T()`); `T(1` is still taken as cut off.
- 5050320277: fixed in `05995e85`. After `END-ISO-10303-21;` nothing sets `ends_early` any more; the unfinished text gives `Warning::TextAfterEnd`.
- 5050446278: fixed in `80397b03`. References in header records count, and those in a DATA section's own parameters as well.
- 5050446289: fixed in `e252febf`. A cut at the 64th level or after the 64th part is taken; a 65th part or a value on the 65th level is refused.
- 5050454965: fixed in `e252febf`, the same fault (64 parts).
- 5050517207: fixed in `3baa9984`. The end is no parameter too many at the limit, and no record either.
- 5050517960: fixed in `cc1049a2`. References in the ANCHOR section count. All that the exchange keeps was gone through: header, ANCHOR and DATA parameters are counted, a SIGNATURE section holds no references. A name of the REFERENCE section was wrongly counted as missing; that is fixed in the same commit.

Each has a test that fails without its fix. `a9c28ede` changes only the form of one function, for Clippy.

## Checks

final: `cc1049a279371196fa1725770585aa8f606a8466`

Based on main `3e3dc893`. The branch merges with main `b5333a66` without conflicts; the two commits since the base touch neither `scx-p21` nor `scx-step`.

All on `cc1049a2`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-p21`: 134 passed, 0 failed. Among them `cut_off` (14 tests). One cuts a file after every byte and compares the records and the missing references with the list the file is made of. Another tries every text of up to three grammar characters at the end of a file and takes exactly those that some ending makes whole.
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 839 passed, 0 failed, 11 ignored (none of the ignores is new)
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

`scx-step --test cut_off` holds the checks of the issue. A 40 x 24 x 10 plate with a 6 mm hole and without its last two lines gives 7 faces and 9317.257 mm³ with 0 missing records. That plate and a block with a cavity, cut within every record and in both record orders, never give a solid with faces missing.

Not run: the tests of the other crates, and CI.
