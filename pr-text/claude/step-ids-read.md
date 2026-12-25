scx-step: read the persistent identifiers of AP242 edition 4

final: cca6f970

Part of #429. This builds on #444: `claude/step-pmi-losses` is merged in at 03a74c20, so #444 has to land first. What this PR adds is the difference to that branch. That includes four review findings on code that came with #444; they are fixed here to keep #444 small. The writer is stacked on this one (`claude/step-ids-write`).

AP242 edition 4 gives products, versions, faces, edges and PMI records UUIDs that last from one version of a design to the next. `scx-step` passed over them. The new module `scx_step::ids` reads them.

## What changes

- `ids::read` gives each `V4_UUID_ATTRIBUTE` and `V5_UUID_ATTRIBUTE` with what it stands on: product, version, occurrence, face, edge, supplemental geometry, PMI record, attribute, or another entity. One UUID on both halves of a cylinder is one entry with two faces. An ordered list keeps its steps.
- What counts as a face, an edge, an occurrence, a product definition or a body is decided by the functions the geometry and product readers use themselves. An oriented face or edge is given as the one it wraps, which is the id the import lists it under.
- `scx_p21::product` makes `occurrence_kind` public and gains `is_definition` for this.
- `UUID_RELATIONSHIP` is returned as the file gives it, with its role and direction.
- `ids::on_bodies` carries faces and edges onto the imported bodies.
- Each PMI record says which entity of the file it is: `Dimension::entity`, `Tolerance::entity`, `Target::entity`, and `Datum::feature` for the `DATUM_FEATURE` beside the `DATUM` that #444 brings. The frames below a composite tolerance say their own. `Pmi::find` gives the record of an entity, which joins an identifier with its record.
- A PMI record on items written as complex instances is read, so an identifier on it finds it.
- What is not taken is said in a note: text that is no UUID, a missing entity, a repeated UUID, an unknown role.

**Public API.** `Datum`, `Dimension`, `Tolerance` and `Target` have a new field each. It is `None` for PMI that is made and not read, and the writer does not use it.

## Decisions

The sources are the CAx-IF practice *Persistent IDs for Design Iteration and Downstream Exchange* 1.8 and the published edition 4 long form.

- The version is the entity's, not the digit in the text. The practice's own examples from shipping systems disagree with the digit, and it says to ignore the schema's rule on it.
- Identifiers in the ANCHOR section, `ID_ATTRIBUTE` and `HASH_BASED_V5_UUID_ATTRIBUTE` are not read. The first and the last give a note. Only the names of anchors count: a UUID in a comment, a string or an anchor's value does not.
- The entities are read whatever edition the file states.
- A `SHAPE_ASPECT` that names several pieces of supplemental geometry is given as a feature, so that a small file cannot ask for a large result.

## Limits

No public test file we know of holds a UUID, so the tests write their own files. Nothing was tested against another system's export.

## Review findings

- 5051797398 (`ids.rs`, one lookup per DATA section): correct, fixed in cca6f970 and the two commits before it. Every entity an identifier names, wraps or leads to is now looked up in the merged index. `scx_p21` gains `InIdOrder::get` for it, and the PMI reader uses the same function. A test counts the ids asked for: as many with 2048 instances in 2048 sections as in one, at most 12 each. Another reads the same identifiers from a part in one section and with each entity in its own.
- 5051803358 (`pmi.rs`, kinds neither read nor reported): correct. The three simple kinds are now a `Skip::Kind` and account for the file's counts. A fourth had the same gap and is covered too: `DIMENSIONAL_LOCATION_WITH_DATUM_FEATURE`. The list in `is_record` no longer repeats the names of the skipped kinds. The tests for this fail without the fix.
- 5051803359 (research note): correct. The note no longer claims this for placed datum targets, names the 17 identifiers with their two causes, and also names the simple kinds above, which are skipped while their complex forms are read.

Round before:

- 5051059774 (`Pmi::find` and a `DATUM` without a datum record): correct for a size that is its own datum feature, fixed in 79b169bb: its `DATUM` finds the size. Not taken over for datum targets and tolerances. They name the datum and are not it, and several may name the same one, so an identifier on the datum would be bound to the wrong record. `find` gives `None` there and says so.
- 5051059784 (`counts.rs`, code from #444): correct, fixed in 0d1fb931. A simple tolerance subtype that the reader skips now accounts for the file's counts. #444 has since fixed the same in its own way, and the merge keeps that version. The test here covers all eight subtypes.
- 5051059797 (`losses.rs`, code from #444): correct, fixed in 89fc584f. A common datum's own Ⓜ or Ⓛ is listed with the skipped tolerance. The merge keeps #444's own fix for this too, and the test here holds with it.
- 5051059803 (research note, text from #444): correct, fixed in a5ed5a49, also in the documentation of `Read::partial`.
- 5051059809 (research note, text from #444): correct, fixed in a5ed5a49. An empty name is no loss, a name that is not given is one.

The tests for the first three fail without the fix. The last two were wrong only in the text, so their tests pass with the old code too and hold the reader to what the text now says.

Earlier rounds:

- The maintainers' point on `Read::sources` (24 December): correct. The places named other records once `on_bodies` had left one out. Shown first by a test in which the first of three tolerances has no place on the body and the identifier is on the last: the old place pointed past the end of the list. `sources` is gone, and each record keeps its own entity instead (d5d0be93). #444 has such an id for datums only, so the other records and the lower frames get theirs here.
- Supplemental geometry named by an `ITEM_IDENTIFIED_REPRESENTATION_USAGE`: correct, fixed in b893a3ce. One item in such a set is that geometry, several are a feature.
- 5050391617 (simple spline subtypes read as another entity): correct, fixed in b87120d5. The fix also covers the other simple curve and surface types the geometry reader knows, such as cones, spheres and tori.
- 5050393231 (comments in the ANCHOR section): correct in both directions, fixed in ecc30220.
- 5050393235 (UUID on a lower frame of a composite tolerance): correct. Each frame read now says its own entity, so the identifier can be joined instead of only noted (d5d0be93, in place of 4edfc13b).
- 5050525734 (UUID on a `FACE_SURFACE`): correct, fixed in e0bddded. Also covered: `ORIENTED_FACE`, `ORIENTED_EDGE` and `SEAM_EDGE`, which the build reads through.
- 5050525740 (`ASSEMBLY_COMPONENT_USAGE` and `SPECIFIED_HIGHER_USAGE_OCCURRENCE`): correct, fixed in c0e1b385. The shape of such an occurrence was even given as a product. The shape of something that is neither a definition nor an occurrence is now another entity.
- Found while comparing with the readers' lists: an identifier on a `FACETED_BREP` or `SHELL_BASED_SURFACE_MODEL` was another entity, one on a solid was geometry. All four are geometry since e683209a.

`pmi::read` has two of these gaps itself: a PMI feature that names a simple spline or a `FACE_SURFACE` is skipped with `NotAnItem`. That was so before this PR and is not changed here.

## Cross-check with complex instances

A simple instance names its own type only, a complex one every supertype too, and an identifier has to stand on the same thing either way. A script outside the repository checked this on the 17 AP242 files of the NIST PMI corpus. It put a UUID on up to 200 entities of each kind in each file, 87,927 in all, and rewrote every simple instance as a complex one: 212,448 instances of 188 kinds, supertypes taken from the published edition 4 schema.

| Compared | Before | Now |
| --- | --- | --- |
| Identifiers that read differently | 4,242 | 0 |
| Identifiers on one of 824 PMI records that find another record, or none | 801 | 17 |

- The differences in the first row came from oriented edges, tolerance zones, datum systems and references, centres of symmetry, views, leader line points and usages of supplemental geometry.
- The 17 are placed datum targets in the fully rewritten files. 15 lose the angle unit, whose conversion measure `scx-p21` reads as a simple instance only, and 2 their placement. Both are readers for the whole file and not changed here.
- Run again with the changes in cca6f970: the same numbers.
- `tests/ids.rs` holds the fixed cases, each written both ways.

## Checks

At cca6f970, with `SCX_CORPUS_CACHE` set and the NIST PMI files read:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- Every `scx-step` test program, unit tests included: 900 passed, 0 failed, 11 ignored (none of them added here).
- `cargo test -p scx-p21`: 121 passed, 0 failed.

No expected value of an existing test was changed. Expected records gained the ids their entities have in the file under test.
