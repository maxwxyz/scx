scx-qif: read measured results with the requirement each answers

Part of #434 (tracker #436). Third of a stack: qif-model, qif-requirements, qif-results, qif-read.

**Base:** `claude/qif-requirements`, and with it `claude/qif-model`, `claude/xml-crate` (#431) and `claude/pmi-model-crate` (PR #445). They have to land first.

## What changes and why

`read::results` reads the measured characteristics of a QIF 3 document. Each comes with its value, its extremes and uncertainty in mm or radians, its verdict, and the requirement it answers.

- A measurement names a characteristic item, the item its nominal. The reader follows both and gives the requirement's designator and persistent identifier.
- Item or nominal may be in another document. The reference then has that document's `QPId` and the number there, which is what `Written::requirements` gives for a document this crate wrote. A test goes that whole way.
- What is not read is named: measured features, measured point sets (their numbers may be binary), characteristics that are no length or angle, and each measurement with a fault. The rest is read.

## Decisions to review

- **Units.** A unit the value names goes before the primary PMI unit, and that before the primary unit, as the schema says. A factor within 1e-9 of a degree's is taken as exactly a degree.
- **No unit stated.** The schemas allow it and define no default, and five of the DMSC's samples do it. Such a value is not guessed: it is `Unreadable::Unit`, unless the caller gives `assume_units`, as in `scx-step`.
- **Which identifier.** The identifier is the nominal's, or else the item's. The designator is the item's, or else the nominal's.
- **A fault in one measurement** leaves out that measurement. A repeated or impossible `id`, a wrong `QPId` or a wrong unit refuses the document, because no reference in it could be trusted.
- **Tapers** are not read: the schema types them as lengths, but a taper is a ratio.

## Hostile input

The text goes through `scx-xml` with its limits. The reader keeps only the parts it needs, at most 2^22 elements, and takes at most 2^26 steps to follow references, so many references to one large element cannot make its work grow with the square of the size. No count in a file is believed, and nothing recurses. Tests cut a document at every byte, damage it 4000 times, and point 10,000 measurements at one large item.

## The QIF schemas

As in the first PR: no schema or sample file is included. The schemas and samples used for checking are the DMSC's from `QualityInformationFramework/qif-community` (Boost Software License 1.0).

## Limitations

Only lengths and angles. Statistics, measured features and point clouds are not read. Composite segments of a measured position are passed over.

## Checks

All runs are finished. Run on 8b9b89dd:

- `cargo test -p scx-qif`: 48 tests passed
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, and the static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 34 documents the tests leave validate with `xmllint` against the published QIF 3.0.0 schemas.
- By hand: the reader takes all 58 of the DMSC's samples without an error. It reads every measured characteristic in them, except those in the five files that state no unit.

- The whole stack (`claude/qif-read` at 456be180) merges without conflict with `claude/xml-crate` at 0e9b8dd1 and `main` at b5333a66. In that merge the tests of `scx-qif` and `scx-xml` and their Clippy pass, and the documents written are the same bytes.

Not run: the workspace's full test suite and `scx-difftest`.
