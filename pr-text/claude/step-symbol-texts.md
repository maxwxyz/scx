scx-step: surface texture and weld symbols as text, read into their zones

Part of #425 (its second pull request). Stacked on `claude/step-pmi-notes`, on `main` at 3d2378facc.

The recommended practices have no entity for a surface texture or a weld symbol, but the CAx-IF PMI Unicode String Specification 1.0 defines its text, such as `SRFMRR\w\w\wTURN\w0.8 / Ra 3.2`.

- `Symbol::parse` reads such a text into its keyword and zones, and `Symbol::text` writes the same text again.
- `SurfaceTexture::values` gives cut-off, name, value and number of sampling lengths of each line. `lay` gives the lay symbol.
- `Weld` gives the flag, all around, the two sides and the tail. `Zone::welds` names the weld signs. All of it is in `scx_step::pmi::symbol`.
- In a STEP file a symbol travels as a note. `pmi::symbols::drawn` also reads the texts that only a drawn annotation states, with their kind from Table 18 of the PMI practice.

**Decisions**
- Nothing is guessed. A text that breaks the form stays a note, and `Note::symbol` gives the cause. A parameter line of another form is `None` and stays in its zone.
- The specification's layout has the parameters in zone 4, but its examples of section 7.4 have them last of three zones. Zone 3 of three is taken for them only if it has a value that reads.
- The issue's `SymbolText { kind, text, items }` is `Drawn` for a drawn symbol and `Note` for a written one, so that a symbol is not in two lists.

**Checks of the issue**

| Case | Result |
|---|---|
| `SRFMRR\w\w\w\0.8 / Ra 1.6 / n=3`: removal required, 0.8, Ra 1.6, n 3, and the same text again | met |
| `SRFAPA`: any process, no values | met |
| `WLDFNN\w\w\w⩗`: flag, not all around, not reversed, on the arrow side | met, but it reads as a **bevel butt weld, not a V weld** |
| A text that breaks the form is kept and marked | met |

On the third row: section 8.8 of the specification gives `⩗` (U+2A57) as Bevel Butt and `⌄` (U+2304) as V-Butt. This change follows that table, not the issue's wording.

**Limits**
- A line break in a text is written as `\n`. `SRFMMR`, which the specification's keyword table has for `SRFMRR`, is written `SRFMRR`.
- The specification gives no units for the values, so none are claimed.
- Edge conditions after ISO 13715 have no text form and stay notes, as the issue says.
- No NIST file has a surface texture or a weld. The specification's examples and files made in the tests check this change; no file from a CAD system does.

**Checks that ran**
- Whole tests of `scx-step` on this branch alone (a1b4a637), with the NIST corpus: 1191 passed, none failed, 9 ignored (none of them new).
- `cargo clippy -p scx-step --all-targets -- -D warnings` and `cargo fmt --check` (a1b4a637): clean.
- The top of the stack (10a6f4df), which contains this branch: 1391 passed over `scx-step`, `scx-iges`, `scx-cadir` and `scx-rig`, none failed; `cargo xtask lint` passed; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- The round trip over an assembly that the maintainers asked for is on the top of the stack: `each_part_of_an_assembly_gets_its_own_notes_symbols_and_general_tolerances_back`, passed.
