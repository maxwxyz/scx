scx-step: join external files into one assembly, and write one file per part

Part of #430. Base: `claude/step-external-files` (stacked; that PR lands first).

## What changes and why

**Joining.** `scx_step::external::join` puts files the caller has already read into one assembly. A part that has no body in its own file and names a file that was read gets that file's product, wherever the part is used. The result points into the product trees and copies nothing. `join` matches names from the folder of the file that states them; `join_with` takes the caller's own rule. The kernel still opens no file.

**Writing.** `write::write_files` writes an assembly as a structure file (products and placements, no bodies) and one file per part with bodies. `FileNames::of_parts` makes safe, distinct file names. The structure file names the others as the CAx-IF recommended practices for external references 3.1 (sections 5.2, 6.1, 6.4) say. The files are returned as text.

What cannot be joined is left out and reported once per part, and the rest is kept:

- a file that was not read: the part stays in the tree, placed and empty;
- files that name each other;
- files nested deeper than 32, or more than 100,000 instances or 10,000 bodies, the limits a single file already has.

## Decisions

- A part with bodies of its own keeps them and the named file is not joined, so nothing stands there twice. A part with components of its own takes only the bodies of the file's top-level product.
- If a file has several top-level products, the one with the part's number is taken, else the one with its name, else all become components of the part, with a warning.
- If several files of one part were read, the one stated to define its shape is joined, else the first.
- File names passed to `write_files` must be distinct (ignoring case) and stay below the structure file's folder; anything else is refused with `WriteError::FileName`.
- Colours, layers, materials, PMI and validation properties of a part's bodies are in that part's file.

## Limits

- The structure file carries no validation properties for the assembly as a whole.
- `join` works on product trees. The caller builds each file's bodies with `import` as before.
- This overlaps with `claude/step-attributes-write` in `write.rs` and `write/error.rs`. Whichever lands second needs a small merge: the inner write function takes the external file names, and the practices line goes into the file description.

## Checks

At `ed038f2b`:

- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_join` (new): 13 passed. `external_files`: 9 passed.
- The whole `scx-step` tests, at `0b36e0ce`: all 44 test programs passed, 858 passed, 0 failed, 11 ignored. The one commit after it changes only the new test file (rerun at the tip, above) and two doc links.
- `cargo xtask lint-static` passes.

Not run: `scx-difftest` tests, and the other crates' tests.
