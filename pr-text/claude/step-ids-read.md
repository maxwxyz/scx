scx-step: read the persistent identifiers of AP242 edition 4

Final at e683209a.

Part of #429. Base: `main`. The writer is stacked on this one (`claude/step-ids-write`).

AP242 edition 4 gives products, versions, faces, edges and PMI records UUIDs that last from one version of a design to the next. `scx-step` passed over them. The new module `scx_step::ids` reads them.

## What changes

- `ids::read` gives each `V4_UUID_ATTRIBUTE` and `V5_UUID_ATTRIBUTE` with what it stands on: product, version, occurrence, face, edge, supplemental geometry, PMI record, attribute, or another entity. One UUID on both halves of a cylinder is one entry with two faces. An ordered list keeps its steps.
- What counts as a face, an edge, an occurrence, a product definition or a body is decided by the functions the geometry and product readers use themselves. An oriented face or edge is given as the one it wraps, which is the id the import lists it under.
- `scx_p21::product` makes `occurrence_kind` public and gains `is_definition` for this.
- `UUID_RELATIONSHIP` is returned as the file gives it, with its role and direction.
- `ids::on_bodies` carries faces and edges onto the imported bodies.
- `pmi::Read::sources` is new: the file entity each PMI record was read from, with one entry for every frame of a composite tolerance. It joins an identifier with its record.
- What is not taken is said in a note: text that is no UUID, a missing entity, a repeated UUID, an unknown role.

## Decisions

The sources are the CAx-IF practice *Persistent IDs for Design Iteration and Downstream Exchange* 1.8 and the published edition 4 long form.

- The version is the entity's, not the digit in the text. The practice's own examples from shipping systems disagree with the digit, and it says to ignore the schema's rule on it.
- Identifiers in the ANCHOR section, `ID_ATTRIBUTE` and `HASH_BASED_V5_UUID_ATTRIBUTE` are not read. The first and the last give a note. Only the names of anchors count: a UUID in a comment, a string or an anchor's value does not.
- The entities are read whatever edition the file states.
- A `SHAPE_ASPECT` that names several pieces of supplemental geometry is given as a feature, so that a small file cannot ask for a large result.

## Limits

No public test file we know of holds a UUID, so the tests write their own files. Nothing was tested against another system's export.

## Review findings

- 5050391617 (simple spline subtypes read as another entity): correct, fixed in b87120d5. The fix also covers the other simple curve and surface types the geometry reader knows, such as cones, spheres and tori.
- 5050393231 (comments in the ANCHOR section): correct in both directions, fixed in ecc30220.
- 5050393235 (UUID on a lower frame of a composite tolerance): correct, fixed in 4edfc13b. Each frame read has a `Source`, and `Source::frame` says which of the record's frames it is, so the identifier can be joined instead of only noted.

- 5050525734 (UUID on a `FACE_SURFACE`): correct, fixed in e0bddded. Also covered: `ORIENTED_FACE`, `ORIENTED_EDGE` and `SEAM_EDGE`, which the build reads through.
- 5050525740 (`ASSEMBLY_COMPONENT_USAGE` and `SPECIFIED_HIGHER_USAGE_OCCURRENCE`): correct, fixed in c0e1b385. The shape of such an occurrence was even given as a product. The shape of something that is neither a definition nor an occurrence is now another entity.
- Found while comparing with the readers' lists: an identifier on a `FACETED_BREP` or `SHELL_BASED_SURFACE_MODEL` was another entity, one on a solid was geometry. All four are geometry since e683209a.

`pmi::read` has two of these gaps itself: a PMI feature that names a simple spline or a `FACE_SURFACE` is skipped with `NotAnItem`. That was so before this PR and is not changed here.

## Checks

At e683209a:

- `cargo xtask lint` (format, Clippy with `-D warnings`, layers, headers): passed.
- Every `scx-step` test program, unit tests included: 854 passed, 0 failed, 11 ignored (none of them added here).
- `cargo test -p scx-p21`: 120 passed, 0 failed.
- `tests/ids.rs` has 18 of these tests, among them one for each finding.
