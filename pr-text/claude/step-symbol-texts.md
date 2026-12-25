scx-step: surface texture and weld symbols as text, read into their zones

Part of #425 (its second pull request). Stacked on #454, on `main` at 3d2378facc.

The recommended practices have no entity for a surface texture or a weld symbol, but the CAx-IF PMI Unicode String Specification 1.0 defines its text, such as `SRFMRR\w\w\wTURN\w0.8 / Ra 3.2`.

- `Symbol::parse` reads such a text into its keyword and zones, and `Symbol::text` writes the same text again.
- `SurfaceTexture::values` gives cut-off, name, value and number of sampling lengths of each line. `lay` gives the lay symbol.
- `Weld` gives the flag, all around, the two sides and the tail. `Zone::welds` names the weld signs. All of it is in `scx_step::pmi::symbol`.
- In a STEP file a symbol travels as a note. `pmi::symbols::drawn` also reads the texts that only a drawn annotation states, with their kind from Table 18 of the PMI practice.

**Decisions**
- A drawn symbol whose feature cannot be read whole is left out and listed (`Drawings::skipped`). On the whole part it would say something else. So is one whose drawing or text the file does not have. A drawing link whose target is missing is passed over.
- Only the `pmi validation property` of a drawn element gives a drawn symbol, so a note is not read twice.
- Nothing is guessed. A text that breaks the form stays a note, and `Note::symbol` gives the cause. A parameter line of another form is `None` and stays in its zone.
- The specification's layout has the parameters in zone 4, but its examples of section 7.4 have them last of three zones. Zone 3 of three is taken for them only if it has a value that reads.
- The issue's `SymbolText { kind, text, items }` is `Drawn` for a drawn symbol and `Note` for a written one, so that a symbol is not in two lists.

**Changes to what `main` has**
- `Skip::Callouts` counts every subtype of `DRAUGHTING_CALLOUT`, also those whose name does not end in `_CALLOUT`, such as `LEADER_DIRECTED_DIMENSION`.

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

**Changed since 71502d7d** (c267fc46, with 215b90c4 of #454 merged in)
- A drawn symbol is in `Drawings::skipped` where its drawing is missing though a link names it, where a text beside the symbol's own is missing, and where it is linked to an aspect without a shape or to an occurrence.
- A text that many properties share is classified once.
- A weld sign of plain letters counts only where it is all of its line.

**Validation**
- Whole tests of `scx-step`, with the NIST files in place: 1216 passed, 0 failed, 9 ignored (c267fc46).
- Clippy for all targets of `scx-step`, warnings as errors: clean (c267fc46).
