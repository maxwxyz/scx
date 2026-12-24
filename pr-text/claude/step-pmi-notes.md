scx-step: the text notes of a part's PMI are written and read

Part of #425. Stacked on `claude/pmi-model-crate` (#445).

A drawing's text notes were dropped on import and could not be exported. A part's `Pmi` now has `notes`. Each note has its lines and what it is on: the part, faces, edges and vertices, or another PMI record.

In the file a note is a `PROPERTY_DEFINITION` named `semantic text` with one `DESCRIPTIVE_REPRESENTATION_ITEM` per line (CAx-IF recommended practice for PMI 4.1, section 7.4, Figure 77). All 96 notes of the 17 NIST AP242 files are read, every line of them.

**Decisions**
- No `GENERAL_PROPERTY` is written. Figure 77 has none, and a reader that does not know the name would take the note for a user attribute.
- A note on a shape aspect without geometry is a note of the whole part. Five NIST files write their general notes that way.
- `Pmi::map` keeps a note with its record when indices move, and leaves it out with the record's own refusal. Its error type must now be `Clone`.
- The note counts of Table 17 are stated only for a part with notes. Other exports are unchanged.
- The text and items read for notes are limited to a small multiple of the file's size, so notes that share one long text do not multiply it.

**Limits**
- `nist_ctc_01` has two more texts, in unnamed properties on an aspect described `NOTE`. They are not in the practice's form and are not read. The attribute reader of `claude/step-attributes-read` leaves them out too, as notes, so for now neither reader returns them.
- #444 lists a file's notes as not read (`Skip::Notes`). Whichever of the two lands second has to drop that entry.
- The session that wrote this could not open the issue. The change follows the task description and the recommended practice, and has not been compared with the issue's own list of checks.

**Checks**
- `cargo test -p scx-step --test write` with the NIST corpus: 67 passed (67c85831).
- `cargo clippy -p scx-step -p scx-pmi-model --all-targets -- -D warnings`: clean (67c85831).
- After that commit only documentation and comments changed, including the merge of the base (head 55f857f6).
- The whole tests of `scx-step` and `scx-pmi-model` ran on the top of the stack (e51025ac), which contains this branch, not on this branch alone: 865 passed, none failed, 11 ignored.
