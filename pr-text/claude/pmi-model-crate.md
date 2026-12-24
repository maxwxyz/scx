scx-pmi-model: the PMI records as a base crate

The types of a part's semantic PMI lived inside `scx-step`, so an application that only wants to hold, build or compare them had to link the STEP reader and writer with all of the topology below it. They are now a base crate of their own, `scx-pmi-model`, on `scx-num` alone. This is the first of two pull requests for the issue and changes no behaviour.

**What moves**
- `Pmi`, `Record`, `Datum`, `Compartment`, `DatumRef`, `Material`, `Tolerance`, `ToleranceKind`, `Zone`, `Dimension` with its parts, `Target` with its parts, `Standard`, and `Count` with `Pmi::counts`.
- One module per group of fields (`datum`, `tolerance`, `dimension`, `target`, `standard`, `part`, `counts`), so the follow-ups for dimensions and notes each have a file of their own.
- `scx_step::pmi` re-exports all of it. Existing paths and callers stay as they are.

**What stays in `scx-step`**
- `On`, `Item` and `FileItem`, which name faces of a body or entities of a file, and everything that reads or writes.

**Decisions to look at**
- `Count` and `Pmi::counts` moved too: an inherent method can only be defined in the type's own crate, and counting needs no file.
- The functions from an AP242 word to a value (`Material::of`, `ToleranceKind::of`, `Size::of`, `Location::of`, `Standard::of`, `Count::of`) and `Material::word` and `Qualifier::word` were private or crate-private and are now public, because the reader and writer call them from another crate.
- `layers.txt` lists the crate after `scx-forms-model` and under `[base]`. It is one of `scx-epoch`'s kernel crates, since `scx-step` is built on it.

Base branch: `main`. `claude/step-pmi-tolerances` is stacked on this one.

**Checks**
- At bcd7d80f: `cargo fmt --all --check` and `cargo xtask headers` pass; `cargo clippy --workspace --all-targets -- -D warnings` passes.
- At 8a653ea7, which differs from bcd7d80f in file header comments and a research note only: `cargo xtask layers` passes; the whole tests, `cargo test -p scx-pmi-model -p scx-step -p scx-epoch -j 4 --no-fail-fast` with the NIST PMI corpus files: 844 passed, 0 failed, 11 ignored (they were ignored before).
- Not run: the tests of the other crates, and the crates that are workspaces of their own (`scx-bench`, `scx-pin-record`, `prototypes/motor-demo`); only their lock files gained the new crate, by hand.

Part of https://github.com/tangency-labs/scx/issues/423
