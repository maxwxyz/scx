scx-step: the external files a part names, as text the kernel never opens

Part of #430. Base: `main`. First of two stacked PRs; `claude/step-external-join` builds on this one.

## What changes and why

An assembly is often sent as a structure file that holds the products and placements and names one file per part. Until now a read of such a file gave parts with no bodies and nothing that says where they are.

`Part` gets one new field, `external_files`: the files the STEP file names for that part, in file order. The code is in a module of its own, `scx_step::external`. It follows the CAx-IF recommended practices for external references 3.1 (sections 5.2, 6.1, 6.2):

- a document given to a part, its version or its product by `APPLIED_DOCUMENT_REFERENCE` (or AP203's `CC_DESIGN_SPECIFICATION_REFERENCE`), or listed by `PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS`;
- file name and folder from `APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT` and `EXTERNAL_SOURCE`, falling back in the order section 5.2.3.1 gives;
- managed documents (`DOCUMENT_PRODUCT_EQUIVALENCE`);
- the document's type, its data format, and whether the file says the document defines the part's shape.

**No file is opened.** `ExternalFile::location()` returns either `Location::Below(text)` or `Location::Marked { text, why }`. `../../x.stp` comes back unchanged and marked `Climbs`. Absolute paths, drives, servers, home folders, addresses, percent-encoded steps up, control characters and empty names are marked too.

## Decisions

- Any `..` step is marked, also one that would stay inside the folder: links make a check on the text alone unsafe.
- Printouts (`'physical'`) and documents with only a title are not listed.
- The practices' own example in section 6.2 swaps the two ends of the document reference; both orders are read.
- A read follows at most 100,000 references and keeps at most 16 MiB of their text. Past that the rest is left out with `ImportWarning::ExternalFilesLeftOut`.

## Limits

- The REFERENCE section of Part 21 edition 3 files, which names single entities in other files, is not read.
- A document linked only to a shape representation (`external definition`), and not to the product, is not listed.
- `Part` has a new public field, so code that builds a `Part` literally must set it.
- `docs/api` is not regenerated: on `main` it is already behind the code for most crates.

## Checks

At `641ba79f`:

- `cargo fmt --all --check`, `cargo xtask lint-static` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_files` (new): 9 passed.
- The whole `scx-step` tests: **still running at this commit.** At the parent commit `99d859a4`, which differs only in the position of a doc paragraph, an enum variant and its match arm, all 43 test programs passed: 845 passed, 0 failed, 11 ignored.

Not run: `scx-difftest` tests, and the other crates' tests.
