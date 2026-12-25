scx-step: the text notes of a part's PMI are written and read

Part of #425 (its first pull request). On `main` at 3d2378facc.

A drawing's text notes were dropped on import and could not be exported. A part's `Pmi` now has `notes`. Each note has its lines and what it is on: the part, faces, edges and vertices, or another PMI record.

In the file a note is a `PROPERTY_DEFINITION` named `semantic text` with one `DESCRIPTIVE_REPRESENTATION_ITEM` per line (CAx-IF recommended practice for PMI 4.1, section 7.4, Figure 77).

**Decisions**
- An item with line breaks (`\X\0A`) reads as several lines, and each line is written as an item of its own.
- No `GENERAL_PROPERTY` is written. Figure 77 has none, and a reader that does not know the name would take the note for a user attribute.
- A note on a tolerance or an ordinary size is a `PROPERTY_DEFINITION` on that record, which AP242 takes only from edition 2 on. It takes the file there, as a validation property does, and is left out of a file named to be edition 1.
- A note goes with the record it is on when that is left out of an export, and is listed in `Written::omitted`.
- A note on a feature of which only a part names items is skipped, by the rule of #467. A note on a shape aspect of the part that names nothing at all is a note of the whole part, and counts as one. Five NIST files write their general notes that way. A note on another property or on an occurrence's aspect is skipped.
- For the counts of Table 17, a note on a shape aspect described `NOTE` is one on PMI, because the aspect was made for the note. `stc_08` counts its notes so.
- A note's name is kept per line, as the file has it, not once per note as the issue sketches.
- `Pmi::map` keeps a note with its record when indices move, and leaves it out with the record's own refusal. Its error type must now be `Clone`.
- The text and items read for notes are limited to a small multiple of the file's size, so notes that share one long text do not multiply it.

**Changes to what `main` has**
- A component of a feature that names no item makes the feature `NoItems`, also where another component comes before it. Before, that depended on their order.
- The items of a feature are kept in a set beside the list. 400,000 different ones took 50 s before.
- A feature that refers to a component or an item the file does not have is skipped as `Skip::Broken`, for every record on it. Before, a tolerance, dimension or pattern was read on what was left.
- `Reader::gather`, which finds the items of every record, goes through nested features in a loop. A deep chain of them overflowed the stack. #467 has a loop of its own, which can take this one's place.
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
| A note does not come back as an attribute (#420) | met in a trial merge of an earlier head with the attribute reader of #420 (0b17a93f): none in the 17 files or in a file written here. That test is not in this branch, because the attribute reader is not |

**Limits**
- In a file that numbers an entity `#0`, a reference left out of a usage or a relationship is taken for that entity. ISO 10303-21 allows no such number.
- Notes whose features together go past the limit on what is read are skipped with `TooManyNotes`. `check` can then count them on geometry though they are on the part.
- The four note counts are stated only for a part that has a note, then with their zeros. A part with PMI and no note states none of them. The issue asks for zeros there too, but the existing test `the_pmi_validation_counts_are_the_files_own` fixes the exact list of counts for such a part, and its expected values were not changed.
- `nist_ctc_01` has two more texts, in unnamed properties on an aspect described `NOTE`. They are not in the practice's form and are not read. The attribute reader leaves them out too, as notes, so for now neither reader returns them.

**Changed since 39f86dc4** (all in 215b90c4)
- A note on another property, or on an aspect of an occurrence's shape, is skipped with `NotePlace`. It was read as a note of the whole part, or of a part of its own.
- A note on an aspect without items counts as one on the part, as it is read.
- A tolerance or dimension on a feature with a component that has no items is skipped in either order of the components.
- The items of a feature are held in a set, so very many different ones are read quickly.

**Validation**
- Whole tests of `scx-step`, with the NIST files in place: 1188 passed, 0 failed, 9 ignored (215b90c4).
- Clippy for all targets of `scx-step`, warnings as errors: clean (215b90c4).
- The test for the overflow on 32-bit targets, built for `i686-unknown-linux-musl`: failed on d7320ab9, passed on 4bf9b1ef.
