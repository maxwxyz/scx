scx-step: surface texture and weld symbols as text, read into their zones

Part of #425. Stacked on `claude/step-pmi-notes`.

The recommended practices have no entity for a surface texture or a weld symbol, but the CAx-IF PMI Unicode String Specification 1.0 defines its text, such as `SRFMRR\w\w\wTURN\w0.8 / Ra 3.2`. `Symbol::parse` reads such a text into its keyword and four zones, and `Symbol::text` writes it. In a STEP file it travels as a note.

`pmi::symbols::drawn` also reads the symbols that a file states only as the `equivalent unicode string` of a drawn annotation, on the features the annotation is linked to.

**Decisions**
- What a zone says stays text. The specification's own examples write one roughness in several ways, so numbers are not taken apart.
- A text that starts as a symbol but breaks the rules stays a note, with the cause.
- `Symbol::text` refuses a piece that would not read back as it is.
- `SRFMMR`, which the specification's keyword table has for `SRFMRR`, is read and written as `SRFMRR`.
- Drawn symbols are kept apart from the notes, because the file's note counts leave them out.

**Limits**
- No NIST file has a surface texture or a weld. The specification's examples and files made in the tests check this change; no file from a CAD system does.
- The issue's own list of checks could not be opened and has not been compared.

**Checks**
- `cargo test -p scx-step --test write` with the NIST corpus: 71 passed (b947a4c2).
- `cargo clippy -p scx-step -p scx-pmi-model --all-targets -- -D warnings`: clean (b947a4c2).
- After that commit only documentation and comments changed (head e52a20ff).
- The whole tests of `scx-step` and `scx-pmi-model` ran on the top of the stack (e51025ac), which contains this branch, not on this branch alone: 865 passed, none failed, 11 ignored.
