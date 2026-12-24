scx-step: write composite parts in AP242 edition 4 and check their stated counts

Part of #435 (second of two). Base: `claude/step-composite-plies`, which has to land first. It also contains `claude/step-export-edition` (#422), merged in for `WriteOptions::edition`; that has to land first too.

## What changes

- **`write::write_composite`** writes the layers of parts beside the parts: laminate tables, sequences, plies, cores, nested laminates, ply pieces, stock materials, the four basis directions, ply shapes and the base surface, as the CAx-IF recommended practice "Composite Materials" 4.4 has them. `write` keeps its signature, and with no layers the file is the same text.
- **Edition 4 only.** Any other edition is refused with `CompositeCause::Edition`, before anything is written. Edition 1 stays the default for files without layers.
- **`composite::validation::compare`** answers every value a file states under "Validation Properties for Composites" 1.0: it matches, it `Differs` (stated and found), or it was not checked and why. Compared are the tables, sequences, plies, cores, materials, orientations, rosettes, ply pieces and the area of all plies.
- **The writer states those values** for the part, each table and each sequence, when `WriteOptions::validation` is on.

## Decisions

- The kernel side stands on its own. Whether and how SolidCraft shows the data is decided later (tangency-labs/solidcraft#36640).
- Most of these entities are in edition 3's schema as well. Edition 3 is refused all the same, because the practice is written for edition 4 and #435 asks for it.
- A layered part that would not read back as given is refused with a typed cause: two zones of one name, a ply twice in one chain, a piece in two plies, a ply in no table.
- The practice leaves open how a shared ply counts. Here each ply, core and material counts once however many tables use it, a core is not a ply, and a nested laminate's plies count for its own part.
- The practice's text still prints the identification string of version 4.3. The file states 4.4 with that version's date, 2025-12-03.
- The outcomes carry the names #428 uses, in a type of their own, so this does not depend on that branch.

## Limits

- Reader and writer are checked against each other, against the practice's text and against the edition 4 schema. No other program has read these files, and none of another program was at hand.
- Volumes, centres, curve lengths and ordered lists of the validation practice are answered as not checked, and are not written.
- The total ply area is stated only where every ply has a laid or projected sheet that measures within the accuracy asked.
- A read `Composites` is not converted to the writer's input; the caller builds the sheets and names them.

## Checks

NOT READY: this branch does not have the review fixes of `claude/step-composite-plies` (e55f7624) yet. It follows after that PR and #439.

Run at 8e38dc9f:

- `cargo test -p scx-step`, all 43 test programs, the two `coil_groove` ones included: 873 tests passed, 0 failed, 11 ignored. The crate has no doctests.
- `cargo clippy --workspace --all-targets -- -D warnings`, as CI runs it: clean.
- `cargo xtask lint-static` (format, layers, headers and the source lints): passed.
- By hand, outside the tests: every record of four written files against the edition 4 long form. All 82 kinds of entity exist there, with the right number of attributes and all supertypes. The schema's `WHERE` rules were not evaluated.

The issue's remaining checks are tests in `crates/scx-step/tests/composite/`: 5 plies stated and 4 found is `Differs`, and editions 1, 2 and 3 are refused. The four-ply plate, and an assembly with a core, a nested laminate, zones that share plies and all four basis directions, are written and read back.
