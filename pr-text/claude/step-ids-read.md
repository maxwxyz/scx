scx-step: read the persistent identifiers of AP242 edition 4

Part of #429. Base: `main`. The writer is stacked on this one (`claude/step-ids-write`).

AP242 edition 4 gives products, versions, faces, edges and PMI records UUIDs that last from one version of a design to the next. `scx-step` passed over them. The new module `scx_step::ids` reads them.

## What changes

- `ids::read` gives each `V4_UUID_ATTRIBUTE` and `V5_UUID_ATTRIBUTE` with what it stands on: product, version, occurrence, face, edge, supplemental geometry, PMI record, attribute, or another entity. One UUID on both halves of a cylinder is one entry with two faces. An ordered list keeps its steps.
- `UUID_RELATIONSHIP` is returned as the file gives it, with its role and direction.
- `ids::on_bodies` carries faces and edges onto the imported bodies.
- `pmi::Read::sources` is new: the file entity each PMI record was read from. It joins an identifier with its record.
- What is not taken is said in a note: text that is no UUID, a missing entity, a repeated UUID, an unknown role.

## Decisions

The sources are the CAx-IF practice *Persistent IDs for Design Iteration and Downstream Exchange* 1.8 and the published edition 4 long form.

- The version is the entity's, not the digit in the text. The practice's own examples from shipping systems disagree with the digit, and it says to ignore the schema's rule on it.
- Identifiers in the ANCHOR section, `ID_ATTRIBUTE` and `HASH_BASED_V5_UUID_ATTRIBUTE` are not read. The first and the last give a note.
- The entities are read whatever edition the file states.
- A `SHAPE_ASPECT` that names several pieces of supplemental geometry is given as a feature, so that a small file cannot ask for a large result.

## Limits

No public test file we know of holds a UUID, so the tests write their own files. Nothing was tested against another system's export.

## Checks

At 27548a01:

- `cargo fmt` and `cargo clippy -p scx-step --all-targets -- -D warnings`: clean.
- Every `scx-step` test program, unit tests included: 848 passed, 0 failed, 11 ignored (none of them added here).
- 12 of these are new, in `tests/ids.rs`. One changes characters in a file 4,000 times and reads whatever still parses.

`cargo xtask lint` ran on the stacked branch (97e869f6), which contains this one, and passed. It did not run on this commit alone.
