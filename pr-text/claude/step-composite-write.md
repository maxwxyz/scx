scx-step: write composite parts in AP242 edition 4 and check their stated counts

Closes #435 together with #457. **Stacked: #457 (`claude/step-composite-plies`, 0fde76ae), #439 (`claude/step-export-edition`) and #446 (`claude/step-export-omitted`, a20d18af) have to land first.** All three are merged in; this PR's own change is the difference to them.

## What changes

- **`write::write_composite`** writes the layers of parts beside the parts: laminate tables, sequences, plies, cores, nested laminates, ply pieces, stock materials, the four basis directions, ply shapes and the base surface, as the CAx-IF recommended practice "Composite Materials" 4.4 has them. `write` keeps its signature, and with no layers the file is the same text.
- **The edition (decision 3).** Layers need edition 4. With no edition named the file is in that one; `Written::needing` names the tables. An earlier edition asked for by name is taken as it is: the file is byte for byte the one of the parts alone, and each table is listed.
- **What does not write (decision 4).** A table that would not read back as it was given is left out whole and listed as `Omitted::Composite { record, cause }`. `refusing_unwritable()` refuses the file with that cause instead. `plan_composite` gives the list and the edition before anything is written.
- **`composite::validation::compare`** answers every value a file states under "Validation Properties for Composites" 1.0: it matches, it `Differs` (stated and found), or it was not checked and why. Compared are the tables, sequences, plies, cores, materials, orientations, rosettes, ply pieces and the area of all plies. The writer states those of the part, each table and each sequence, of what is in the file.

## Decisions

- The kernel side stands on its own. Whether and how SolidCraft shows the data is decided later (tangency-labs/solidcraft#36640).
- **A table goes whole.** With one ply less it would be another laminate. With it go the tables its part is a layer of (`LaminateLeftOut`), and the plies, materials and rosettes only it has. A ply, material or rosette no table has is listed as `Unused`.
- **A ply's body that does not write refuses the file with either setting**, as a part's body does (the shape is never left out). So does a part that is a layer of itself.
- Not read back as given, and so left out: two zones of one description, a blank one beside others or over a ply of pieces, a ply twice in one chain, a piece in two plies, a percentage ply of two parts or as a piece, a laminate whose part has no table or several, two layers of one part at different angles, a share of a ply that is no percentage ply, a laminate given with a material, shape, piece or a thickness other than its layers' sum, and geometry that the geometry writer refuses or the reader would not take back.
- Most of these entities are in edition 3's schema too. The practice is written for edition 4, and #435 asks for it.
- The practice leaves open how a shared ply counts. Here each ply, core and material counts once however many tables use it, a core is not a ply, and a nested laminate's plies count for its own part.
- The practice's text still prints the identification string of version 4.3. The file states 4.4 with that version's date, 2025-12-03.
- The outcomes carry the names #428 uses, in a type of their own, so this does not depend on that branch.

## Limits

- Reader and writer are checked against each other, against the practice's text and against the edition 4 schema. No other program has read these files, and none of another program was at hand.
- Volumes, centres, curve lengths and ordered lists of the validation practice are answered as not checked, and are not written.
- The total ply area is stated only where every ply has a laid or projected sheet that measures within the accuracy asked.
- A read `Composites` is not converted to the writer's input; the caller builds the sheets and names them. The round-trip test shows how.
- Layers that are one part are held to one angle over all tables that write by themselves, one among them that is left out later (its part is in no place, or a laminate in it goes). Such a table can take one along that would write. It is listed with `CompositeCause::Angles`, or refused; nothing goes unsaid.
- The written records were compared with the edition 4 schema at f1c0f1c3, not again since.
- The file is always in millimetres and radians, whatever the layers were read in.

## Tests

In `crates/scx-step/tests/composite/`:

- `a_nested_laminate_comes_back_from_inches_and_millimetres`: plies, a core and a laminate with a table of its own, with angles, turned bases and thicknesses. The same panel as a file in millimetres and one in inches (whose factor is a complex instance) reads alike, and reads alike again once written and read back. Thicknesses, angles, areas and fibre directions are compared to a millionth, and some with values worked out by hand.
- `an_earlier_edition_has_no_layers`, `layers_take_the_file_to_edition_4`, `a_table_left_out_takes_only_what_rests_on_it`, `a_zone_needs_a_description_of_its_own`.
- `every_ply_in_every_table_comes_back_or_is_left_out`: every kind of ply in every kind of table, alone and with a piece of every kind, plain and with each of a material, thickness, share and angle (600 files). The write never fails, no record names one that is not there, and what is read is what was given, or the table is listed with its cause.
- The four-ply plate, an assembly with zones that share plies and all four bases, a percentage table, an assembly's parts, and each cause of a table that does not write.
- 5 plies stated and 4 found is `Differs`.

One existing test helper in `src/write/edition/tests.rs` (#439) took the only kind of `Element` for granted; it now names it. Its expected values are unchanged.

## Review findings

All seven that concern this PR are right and fixed, each with a test that failed before. The other three of the ten are in the reader and answered in #457.

- **5051817353** (a percentage ply as a piece, reference to `#0`): fixed. It is no piece: `BadReference`. `a_percentage_ply_is_no_piece`
- **5051817331** (area of a shape partly read): fixed. A shape that is not whole has no area. `a_part_of_a_shape_has_no_area`
- **5051817335** (area of a sheet with a face left out): fixed. `a_part_of_a_shape_has_no_area`
- **5051817339** (a nested laminate with several tables): fixed. The table it is a layer of is left out with `CompositeCause::Tables`; a part that is no layer may have several. `a_laminate_of_two_tables_is_no_layer`
- **5051817346** (solids beside sheets): fixed. Told by the same rule the topology writer has, before the first record. `solids_beside_sheets_leave_the_table_out`
- **5051817358** (a vector in mixed units): fixed for all geometry: bases, base surfaces and ply curves are written and read once for themselves before a table is kept. `geometry_with_no_form_leaves_the_table_out`
- **5051817364** (two layers that are one part): fixed. One angle for both is written once; different ones leave the later table out with `CompositeCause::Angles`. `layers_of_one_part_need_one_angle`

The grid over all kinds covers three more: a share given for a ply that is no percentage ply was written and never read, and a laminate given with pieces did not come back with the count stated for them. Both are `CompositeCause::Misplaced` now. The material given for a laminate, which is not written, was counted; such a laminate is `Misplaced` too since bed9ac99.

On a3c33add:

- **5052233700** (a ply's body that does not write): fixed. A body of neither a solid nor a sheet refuses the file with either setting again. Solids beside sheets still leave the table out. `a_body_of_a_ply_that_does_not_write_refuses_the_file`, which failed before
- **5052233692** (a part that is its own layer, with several tables): fixed. The loop is told first, also through another part. `a_part_in_itself_is_told_before_its_tables`, which failed before
- **5052233708** (angles of tables that are left out later): right, and kept as a limit, see above. Which tables write depends on the angles and the other way round, so it needs a decision over all of them together.
- **5052233687** (a bevelled height below 0): in the reader, fixed in #457.

On 211f4e68 (each test failed before its fix):

- **5052376625** (a laminate's own thickness): fixed. One that is not its table's is `Misplaced`; the same one may stay. A material, share or shape given for a laminate was lost the same way and is `Misplaced` too. `a_laminate_loses_nothing_it_is_given`
- **5052376619** (a bad part number in a table left out): fixed. It refuses nothing with `LeaveOut`; a part in itself still does. `a_bad_part_in_a_table_left_out_refuses_nothing`
- **5052376614** (a thickness tolerance): in the reader, fixed in #457.

On 6592f458:

- **5052712270** (layers whose thicknesses add up to no finite number): fixed. No thickness given for the laminate is taken for that sum; its table is left out as `Misplaced`. `a_laminate_loses_nothing_it_is_given`, extended by this case, which failed before
- **5052712285** (the strict refusal in that test): fixed. It gives both parts and asks for the cause, `Misplaced { ply: 0 }`.

On 9dfe45b7: **5052974972** and **5052974978** are in the reader and its tests, fixed in #457. **5052974968** (memory for long material names) is left as it is; #474 names the limit.

## Checks

Run at ff1132d4347f6af721d17887509d775eb1966e18, which has #457 at 0fde76ae and with it `main` at f61b022f merged in:

- `cargo test -p scx-step --test composite`: 123 passed, 0 failed. `--test write`: 80 passed, 0 failed. `--lib`: 181 passed, 0 failed.
- `cargo xtask lint`, Clippy for the workspace with it: passed.

At 065887e1, before `main` was merged: all 43 test programs of `scx-step`, the two `coil_groove` ones included: 991 passed, 0 failed, 11 ignored; `cargo test -p scx-p21` 120 passed; `cargo xtask lint` passed. The rest is for the CI.

- By hand, outside the tests, at f1c0f1c3 (since then the writer leaves more out and writes an angle two layers share once; it has no new kind of record): every record of six written files against the edition 4 long form. All 82 kinds of entity exist there, with the right number of attributes and all supertypes. The schema's `WHERE` rules were not evaluated.

final: ff1132d4347f6af721d17887509d775eb1966e18
