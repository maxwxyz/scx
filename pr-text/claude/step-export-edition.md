scx-step: STEP export states the edition of AP242 asked for

Part of https://github.com/tangency-labs/scx/issues/422 (tracker: https://github.com/tangency-labs/scx/issues/436). The second half, leaving out PMI records that cannot be written, is the branch `claude/step-export-omitted`, stacked on this one.

## What changes

Every file the writer makes states AP242 edition 1, whatever the receiver asks for: the schema identifier and the protocol year are constants. Reading already knows all four editions.

`WriteOptions::edition` takes the existing `scx_p21::protocol::Ap242Edition` (builder: `WriteOptions::in_edition`). It sets two places in the file:

| Edition | Schema identifier | Protocol year |
|---|---|---|
| 1 (default) | `{ 1 0 10303 442 1 1 4 }` | 2014 |
| 2 | `{ 1 0 10303 442 3 1 4 }` | 2020 |
| 3 | `{ 1 0 10303 442 4 1 4 }` | 2022 |
| 4 | `{ 1 0 10303 442 7 1 4 }` | 2025 |

**The default stays edition 1, as today.** Which edition should be the default is an open decision in the tracker (decision 3), and this PR does not take it. A caller that asks for no edition gets the same bytes as before.

The new code is in `src/write/edition.rs`; `src/write.rs` only calls it. `docs/research/100-step-pmi.md` has a section on the editions.

## Decisions to look at

- **No "edition too early" error.** The issue asks for a typed cause when a record needs a later edition. Nothing the writer writes today does, so such a cause could never be returned and would be untested. The research note says which records will need it: persistent identifiers (edition 4) and placeholders for drawn PMI (edition 3).
- **Edition 2 is dated 2020**, after ISO 10303-242:2020.
- **The reference file has no validation properties**, so that a change to how those are computed does not have to touch it.

## Limits

- The entity names and attributes were compared with the schemas. The schemas' own rules (`WHERE`, `RULE`) were not evaluated.
- The files were not opened in another CAD system.

## Tests

`tests/write/edition.rs`:

- With no edition asked for, a plate with a hole and PMI is byte for byte `tests/data/plate_pmi.step`, which the unchanged writer wrote at `3e3dc89396`.
- The same part and an assembly in all four editions differ in the schema line and the protocol record only, and `Protocol` reads the edition back.
- Every entity in those files is one of a list read off the schema of edition 1.

## Checks run

On `141cee0c`, based on `main` at `3e3dc89396`:

- `cargo xtask lint` (format, Clippy with warnings denied, layers, headers): passed. The derivation records were not compared, because the pinned checkout they are compared with was not there.
- All 42 test programs of `scx-step` (library and `tests/`): 839 tests passed, 0 failed, 11 ignored (all marked so on `main`). The crate has no doctests.
- `cargo test -p scx-iges -p scx-cadir -p scx-cadir-model`: 95 passed, 0 failed.
- By hand, with a script that is not part of this PR: the 169 entity names the writer can use are in the published EXPRESS schemas of all four editions with the same attributes in the same order. Each instance of the plate and the assembly file has the number of parameters its entity has there.
- `cargo test -p scx-rig`: 100 passed, 0 failed.

`main` has moved to `b5333a66` since. Those commits do not touch `scx-step` or `scx-p21`, and the branch merges without conflict; the tests were not repeated on the merge.

Not run: the tests of `scx-difftest`, which uses `scx-step` too (it passes Clippy), and `scx-bench`, which was not built.
