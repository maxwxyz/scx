scx-step: the external files a part names, as text the kernel never opens

Part of #430. Base: `main`. First of two stacked PRs; `claude/step-external-join` builds on this one.

## What changes and why

An assembly is often sent as a structure file that holds the products and placements and names one file per part. Until now a read of such a file gave parts with no bodies and nothing that says where they are.

`Part` gets one new field, `external_files`: the files the STEP file names for that part, in entity order of the records that give them. The code is in a module of its own, `scx_step::external`. It follows the CAx-IF recommended practices for external references 3.1 (sections 5.2, 6.1, 6.2):

- a document given to a part, its version or its product by `APPLIED_DOCUMENT_REFERENCE` (or AP203's `CC_DESIGN_SPECIFICATION_REFERENCE`), or listed by `PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS`;
- file name and folder from `APPLIED_EXTERNAL_IDENTIFICATION_ASSIGNMENT` and `EXTERNAL_SOURCE`, falling back in the order section 5.2.3.1 gives;
- managed documents (`DOCUMENT_PRODUCT_EQUIVALENCE`);
- the document's id, its version, its type, its data format, and whether the file says the document defines the part's shape.

`external::named` gives each file of an assembly once, with the parts that name it and how often they are used.

**No file is opened.** `ExternalFile::location()` returns either `Location::Below(text)` or `Location::Marked { text, why }`. `../../x.stp` comes back unchanged and marked `Climbs`. Absolute paths, drives, servers, home folders, addresses, percent-encoded steps up, Windows device names (`NUL.stp`), control characters and empty names are marked too, the same on every system.

## Decisions

- Any `..` step is marked, also one that would stay inside the folder: links make a check on the text alone unsafe.
- Representations joined by plain relationships count as one shape, by the rule the bodies are placed with.
- Printouts (`'physical'`) and documents with only a title are not listed.
- The practices' own example in section 6.2 swaps the two ends of the document reference; both orders are read.
- A read follows at most 100,000 references and keeps at most 16 MiB of their text. Past that the rest is left out with `ImportWarning::ExternalFilesLeftOut`, never given half read.

- Only an identification whose role says it is a location gives a file name: the role of section 5.2.3.2, the digital ones of section 6.3.6.1 (`URL`, `FTP`, `Technical Data Package`), or no role at all. Other identifications, such as a PDM number, are ignored.
- A document that several parts share defines the shape of the part its `external definition` is tied to. If it is tied to no part's shape, it counts for all of them.
- The field is called `external_files`, not `external` as in the issue, because the module has that name.

## Limits

- For a managed document the version of the document product is not given, only a version of the file itself.
- The REFERENCE section of Part 21 edition 3 files, which names single entities in other files, is not read.
- A document linked only to a shape representation (`external definition`), and not to the product, is not listed.
- `Part` has a new public field, so code that builds a `Part` literally must set it.
- `docs/api` is not regenerated: on `main` it is already behind the code for most crates.

## Checks

At `de213939`, which adds only a test to `0e7102c8`:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `a_part_written_with_a_standard_names_no_external_file` (new, in `tests/write/pmi.rs`) passes: a part written with a PMI standard (each of the three) lists no external file, as it is written and with the reference moved to the part itself.
- The test programs `write` (61 tests) and `external_files` (22 tests) pass.

At `0e7102c8`, with `SCX_CORPUS_CACHE` set to the fetched `nist-pmi` and `mfcad` files:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_files` (new): 22 passed.
- The whole `scx-p21` tests: 120 passed, 0 failed.
- The whole `scx-step` tests: all 43 test programs passed, 858 passed, 0 failed, 11 ignored. The corpus tests read the 16 NIST AP242 files and drew the 480 MFCAD files.

Not run: `scx-difftest` tests, and the other crates' tests.

final: de213939
