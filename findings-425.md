# CodeRabbit findings on #454, #455 and #456 after they went Ready

Text of the review bot, for checking against the code. Heads: 39f86dc4, 71502d7d, 98addad0.

##### 454 5055967584 coderabb crates/scx-step/src/pmi.rs:1009 39f86dc alt=False antworten=0
** Minor** · **Functional Correctness** · **Quick win**
**Check this datum feature's own items before returning success.**
`out` can already contain items from an earlier sibling component. If a later component is a datum feature with neither direct usages nor usable datum usages, this check nevertheless succeeds. The composite then imports only the earlier sibling's geometry. Reversing the component order instead produces `Skip::NoItems`.
Collect the datum fallback's items in a local vector, require that vector to be nonempty, and only then merge it into `out`. Checking whether the shared vector grew would incorrectly reject components whose items duplicate an earlier component's.
This defect predates the PR. The note reader's separate `items_or_nothing` path is unaffected.
##### 454 5055967588 coderabb crates/scx-step/src/pmi/counts.rs:386 39f86dc alt=False antworten=0
** Minor** · **Functional Correctness** · **Quick win**
**Count empty-aspect notes as part notes.**
For an ordinary `SHAPE_ASPECT` without usages, the reader returns `NoteOn::Part` (crates/scx-step/src/pmi/notes.rs:278-285). The regression test also requires that result (crates/scx-step/tests/write/notes.rs:674-675). This branch instead assigns `NotesOnGeometry`.
If the file states one part note and zero geometry notes, `check` reports both placement figures as wrong even though the imported note has the stated placement. Removing the text also assigns the skipped note to the wrong placement count.
Use the resolved placement for these counts. Preserve the explicit PMI-count override for aspects described as `NOTE`.
##### 454 5055967591 coderabb crates/scx-step/src/pmi/notes.rs:285 39f86dc alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Reject non-aspect targets before the whole-part fallback.**
If a note targets another `PROPERTY_DEFINITION('semantic text',$,#pds)`, `shape(definition)` returns `#pds`. For simple instances, `aspect` does not check the entity type (crates/scx-step/src/pmi.rs:929-941). `items_or_nothing` then returns an empty list, and `is_record` does not identify a property definition as a record. This line imports the outer note as `NoteOn::Part`.
The reader changes an unsupported association into a whole-part association instead of reporting `Skip::NotePlace`. Validate that the fallback target is a shape aspect. Preserve the whole-part fallback for actual shape aspects without items.
##### 455 5055964809 coderabb crates/scx-step/src/pmi/notes.rs:267 71502d7 alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Check the entity kind before treating it as a shape aspect.**
If a note references another `PROPERTY_DEFINITION` attached to a part shape, `shape()` reads that property's parameter 2 as `of_shape`. With no geometry, this path returns `NoteOn::Part`. The `is_record` check does not reject properties.
The reader therefore changes an unsupported note-on-note attachment into a whole-part note. Verify that `definition` is a shape aspect before this fallback. Otherwise, return `Skip::NotePlace`. Preserve the fallback for actual shape aspects without geometry.
##### 455 5055964815 coderabb crates/scx-step/src/pmi/notes.rs:269 71502d7 alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Validate the owning part through the aspect path too.**
If a `SHAPE_ASPECT` references a `PRODUCT_DEFINITION_SHAPE` for an assembly occurrence, this filter accepts it. The note is then returned under that occurrence shape in `Read::parts`, without a skipped entry.
The direct shape path rejects the same occurrence because its definition is not a part (`crates/scx-step/src/pmi/notes.rs:249-252`). Apply that parent-part check here too. Checking only the shape entity's name does not establish that it belongs to a part.
##### 455 5055964820 coderabb crates/scx-step/src/pmi/symbol.rs:517 71502d7 alt=False antworten=0
** Minor** · **Functional Correctness** · **Quick win**
**Keep the outer-line boundary when detecting ASCII signs.**
For `WLD\w\w\wY\uidentifier\u`, the parser produces one line containing `Text("Y")` and a group. `welds()` passes `"Y"` separately to `signs()`, which reports a V-Butt. However, `Y` is not the complete line, as Lines 510–511 require.
Pass the outer-line context to `signs()`. Permit complete-text matching for ASCII signs only when the text occupies the complete line. Keep complete group-line matching and embedded Unicode-sign detection.
##### 455 5055964828 coderabb crates/scx-step/src/pmi/symbols.rs:160 71502d7 alt=False antworten=0
** Major** · **Performance & Scalability** · **Quick win**
**Charge the text budget before classifying shared text.**
If 1,000 properties share one long text without backslashes or line breaks, each `Kind::of_text()` call scans that text through `Symbol::is_one()` (`crates/scx-step/src/pmi/symbol.rs:171`). If the text is not a symbol, the early return never charges its bytes.
The representation cache stores string references, not classification results. Thus, classification work grows with properties × text length despite the byte budget. Charge the scanned bytes before classification, or cache the classification with each shared text.
##### 455 5055964834 coderabb crates/scx-step/src/pmi/symbols.rs:162 71502d7 alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Reject a missing drawing even when an association exists.**
If a validation property references an absent drawing, an association can still set `linked` to `true`. With equivalent text `"SRF"`, this guard then permits `features()` to resolve the association and emit a symbol without `Skip::Broken`.
The association establishes a target, but it does not establish that the referenced drawing exists. Check `drawing.is_none()` independently of `linked`. This preserves valid linked drawings and reports missing referenced drawings as required.
##### 455 5055964836 coderabb crates/scx-step/src/pmi/symbols.rs:183 71502d7 alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Report missing text for keyword-recognized symbols too.**
Consider an empty `DRAUGHTING_CALLOUT` whose validation representation contains a valid `"SRF"` item followed by a missing item reference. `texts()` sets `missing = true`, and the keyword identifies the first text as a surface symbol. However, `drawn_as` is `None`, so this condition suppresses `Skip::Broken`.
Once a text identifies the property as a symbol, propagate its missing-text status regardless of whether the geometry also supplies a kind. The current result hides the incomplete representation from `Drawings::skipped`.
##### 455 5055964840 coderabb crates/scx-step/src/pmi/symbols.rs:345 71502d7 alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Identify shape aspects independently of their `of_shape` reference.**
For `SHAPE_ASPECT('',$,$,.T.)`, `note_on()` returns `Skip::NotePlace` because `of_shape` is absent (`crates/scx-step/src/pmi/notes.rs:267-270`). This predicate then returns `false`, so Line 328 discards the error.
If another linked feature is valid, the symbol is emitted on that feature alone. If no other feature is valid, it is emitted as `NoteOn::Part`. Both results violate the incomplete-feature policy.
Recognize an existing shape-aspect entity before validating its shape reference. Propagate its placement error, while continuing to ignore genuinely absent association targets.
##### 456 5055960887 coderabb crates/scx-step/src/pmi/generals.rs:333 98addad alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Reject unordered general-tolerance cells during the read.**
A cell with two decimal places, a lower deviation of `0.2 mm`, and an upper deviation of `0.1 mm` returns an `Allowed::Length` with reversed limits. The reader then accepts the general tolerance without a skip. This violates the ordering contract in `crates/scx-step/src/pmi/general.rs:49`. The writer rejects the same cell in `crates/scx-step/src/write/pmi/check.rs:361-371`.
Validate `lower &lt; upper` for both deviation kinds and `0 &lt;= from &lt; to` for size ranges before accepting the cell. If validation fails, skip the whole general tolerance with its cause. Preserve the permitted decimal-place cell without deviations.
Also applies to: 341-341, 344-344
##### 456 5055960889 coderabb crates/scx-step/src/pmi/notes.rs:269 98addad alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Apply the part-shape check to shape aspects too.**
If an empty `SHAPE_ASPECT` names an occurrence's `PRODUCT_DEFINITION_SHAPE`, this filter accepts it. `note_on` then returns `NoteOn::Part` under the occurrence's ID, and `read` creates a `PartPmi` for that occurrence.
The direct shape path rejects the same occurrence at `crates/scx-step/src/pmi/notes.rs:249-252`. Use `self.is_part_shape(s)` here too. This preserves notes on actual part features and prevents the indirect path from bypassing that check.
##### 456 5055960893 coderabb crates/scx-step/src/pmi/notes.rs:347 98addad alt=False antworten=0
** Major** · **Performance & Scalability** · **Quick win**
**Avoid quadratic deduplication after the budget check.**
A usage containing 16,000 distinct items passes the entry budget. This call then reaches `push_new`, which runs `Vec::contains` for every item (`crates/scx-step/src/pmi.rs:644-647`). Collection requires 127,992,000 equality checks.
The repeated-single-face tests do not exercise this case. An isolated standard-library probe on Rust 1.100.0 confirmed fourfold comparison growth when increasing distinct items from 8,000 to 16,000; it did not execute the reader.
Use a membership set while retaining the output vector's order. This also fixes the newly exposed drawn-symbol path through `features` → `note_on`.
##### 456 5055960899 coderabb crates/scx-step/src/pmi/part.rs:258 98addad alt=False antworten=0
** Minor** · **Functional Correctness** · **Quick win**
**Check conflicting faces in lower unspecified frames.**
With an ordinary tolerance on face 1, an unspecified root on faces `[2, 3]`, and a lower frame on `[1, 2, 3]`, this check returns `is_right() == true`. It never examines the lower frame's items.
The writer preserves explicit lower items and writes each lower frame as its own named unspecified group (`crates/scx-step/src/write/pmi.rs:274-279`, `crates/scx-step/src/write/pmi.rs:830-854`). That group therefore includes face 1 despite its explicit tolerance.
Check lower frames for repeated or already-named faces too. Keep the result associated with the owning unspecified record.
##### 456 5055960903 coderabb crates/scx-step/src/pmi/part.rs:273 98addad alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Quick win**
**Exclude face-specific overall refinements from unspecified groups.**
The reader and writer permit an itemless whole-part upper frame with a lower frame naming face F. However, `toleranced()` collects items only from `self.tolerances`, so `untoleranced()` still returns F.
The writer uses that result for `records.rest` and fills an empty unspecified group with it. F therefore receives an unspecified tolerance despite already having an explicit tolerance. The same omission affects `check_unspecified`.
Include item-bearing frames under `self.overall` in the named-face set. Empty whole-part frames should contribute no faces, and explicitly named faces must remain excluded even if their refinement is later omitted.
##### 456 5055960907 coderabb crates/scx-step/src/pmi/symbols.rs:158 98addad alt=False antworten=0
** Major** · **Performance & Scalability** · **Quick win**
**Bound classification scans without charging ordinary texts against the byte budget.**
A rejected text returns at line 158 before its bytes are charged at line 160. The entry charge at line 156 still applies, so a file can make up to the entry budget of `Kind::of_text` calls on the same long text. Each call scans the text in `Symbol::is_one`. The budget allows about 65,536 entries for a small file (`max(4 * len, 65536)`), so a crafted file of about 100 KB can cost roughly 6.5 billion character checks.
Charging `text.len()` before classification bounds these scans. The same charge also applies to ordinary `equivalent unicode string` texts, which this reader never classifies as symbols. A valid file that shares such a text across several properties can then exhaust the byte budget and lose its symbols to `Skip::TooManyNotes`.
Classify each distinct text once. Memoize `Kind::of_text` by the text's slice (pointer and length) inside `drawn`, and keep the byte charge for accepted symbols unchanged. Repeated references to one text then cost one scan.
##### 456 5055960912 coderabb crates/scx-step/src/write/pmi/check.rs:305 98addad alt=False antworten=0
** Minor** · **Data Integrity & Integration** · **Heavy lift**
**Support notes on existing general-tolerance records throughout the round trip.**
`NoteOn::Record` permits another record of the part, excluding notes, and `Record::General` is a record variant. Nevertheless, this match rejects a note targeting an existing general tolerance. Default writing omits the note as `NoteRecord`; `refusing_unwritable()` refuses the export.
Fixing validation alone is insufficient:
- Validate the general-record index here.
- Register the general's `property` entity under `Record::General(k)` in `Out::general`, so the note writer can resolve its target.
- Include general definition entities in the reader's `records()` lookup; otherwise `note_on` rejects the exported attachment with `NotePlace`. Keep the general-record index remapping consistent.
These changes preserve the attachment promised by the public target contract on both write and read.
