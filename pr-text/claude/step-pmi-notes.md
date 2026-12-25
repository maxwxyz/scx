scx-step: the text notes of a part's PMI are written and read

Part of #425 (its first pull request). On `main` at 3d2378facc.

A drawing's text notes were dropped on import and could not be exported. A part's `Pmi` now has `notes`. Each note has its lines and what it is on: the part, faces, edges and vertices, or another PMI record.

In the file a note is a `PROPERTY_DEFINITION` named `semantic text` with one `DESCRIPTIVE_REPRESENTATION_ITEM` per line (CAx-IF recommended practice for PMI 4.1, section 7.4, Figure 77).

**Decisions**
- An item with line breaks (`\X\0A`) reads as several lines, and each line is written as an item of its own.
- No `GENERAL_PROPERTY` is written. Figure 77 has none, and a reader that does not know the name would take the note for a user attribute.
- A note on a tolerance or an ordinary size is a `PROPERTY_DEFINITION` on that record, which AP242 takes only from edition 2 on. It takes the file there, as a validation property does, and is left out of a file named to be edition 1.
- A note goes with the record it is on when that is left out of an export, and is listed in `Written::omitted`.
- A note on a shape aspect without geometry is a note of the whole part. Five NIST files write their general notes that way.
- For the counts of Table 17, a note on a shape aspect described `NOTE` is one on PMI, because the aspect was made for the note. `stc_08` counts its notes so.
- A note's name is kept per line, as the file has it, not once per note as the issue sketches.
- `Pmi::map` keeps a note with its record when indices move, and leaves it out with the record's own refusal. Its error type must now be `Clone`.
- The text and items read for notes are limited to a small multiple of the file's size, so notes that share one long text do not multiply it.

**Changes to what `main` has**
- `Skip::Notes` is gone, since the notes are read. A note that cannot be read is an entry of its own, with its cause. The two rows of `each_entity_without_a_record_is_one_entry_with_its_kind` for it are removed.
- `the_nist_files_say_what_the_records_do_not_hold` now counts the notes read. Its expected numbers are unchanged.
- The `GENERAL_PROPERTY` that some systems give a note is no longer reported as an unused attribute.

**Checks of the issue**

| Case | Result |
|---|---|
| 96 notes in the 17 NIST files, with the issue's number for each file | met, `every_note_of_the_nist_files_is_read` |
| `ftc_06` `#9774`: `4X INDIVIDUALLY` | met |
| `ctc_04` `#20386`: U+2334 | met |
| `stc_08`: 3 notes stated, 0 on the part, 0 on geometry, 3 on PMI | met |
| Two lines with ⌀ and °, written and read | met, `a_line_is_an_item_whichever_way_it_came` |
| A note does not come back as an attribute (#420) | met in a trial merge with `claude/step-attributes-read` at 0b17a93f, before the move onto `main`, and not repeated since: none in the 17 files or in a file written here. That test is not in this branch, because the attribute reader is not |

**Limits**
- The four note counts are stated only for a part that has a note, then with their zeros. A part with PMI and no note states none of them. The issue asks for zeros there too, but the existing test `the_pmi_validation_counts_are_the_files_own` fixes the exact list of counts for such a part, and its expected values were not changed.
- `nist_ctc_01` has two more texts, in unnamed properties on an aspect described `NOTE`. They are not in the practice's form and are not read. The attribute reader leaves them out too, as notes, so for now neither reader returns them.

**Checks that ran**
- Whole tests of `scx-step` on this branch alone (9aad08a3), with the NIST corpus: 1174 passed, none failed, 9 ignored (none of them new).
- `cargo clippy -p scx-step --all-targets -- -D warnings` and `cargo fmt --check` (9aad08a3): clean.
- The top of the stack (10a6f4df), which contains this branch: 1391 passed over `scx-step`, `scx-iges`, `scx-cadir` and `scx-rig`, none failed; `cargo xtask lint` passed; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- The round trip over an assembly that the maintainers asked for is on the top of the stack: `each_part_of_an_assembly_gets_its_own_notes_symbols_and_general_tolerances_back`, passed.
