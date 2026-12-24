scx-qif: write a part's PMI as QIF features, datums and characteristics

Part of #434 (tracker #436). Second of a stack: qif-model, qif-requirements, qif-results, qif-read.

**Base:** `claude/qif-model`, which stands on `claude/xml-crate` (#431). It also contains `claude/pmi-model-crate` (PR #445, #423) at bcd7d80f. Both have to land first.

## What changes and why

`Part::requiring` takes the part's PMI (`scx-pmi-model`, on `scx-step`'s items, so the same records go into a STEP and a QIF file). The writer states it as QIF features, datum definitions, datum reference frames, datum targets and characteristics.

- Each dimension and geometric tolerance is one characteristic with its definition and nominal, on the features of its faces, edges and vertices. All 15 tolerance kinds have a QIF characteristic.
- `Mark` gives a record its designator and persistent identifier. A characteristic carries both in its `CharacteristicDesignator`; a datum or target carries the identifier as `PersistentId`.
- `Written::requirements` says which number each record has. `Written::omitted` names each record QIF has no element for, and why. An omitted record leaves nothing behind.

## Decisions to review

- **No tolerance** is written as `NonTolerance` `MEASURED`, because the schema asks for a tolerance or this.
- **Angles** are in radians, the document's unit, so they read back as the same number.
- **A distance** is one-dimensional along the normal of a plane at one end, or square to two parallel axes, and three-dimensional otherwise.
- **Composite tolerances** are composite segments where all frames have one kind and the same items (position and profile up to four frames, symmetry up to three). Others are omitted.
- **Features.** Faces that form one cylinder, cone, sphere or torus are one feature. A round face of less than half a turn is the schema's segment type with its sweep. Different items that a size takes together are a `Group`.
- **Datum targets** have a feature zone of their shape, place and size.
- **A standard** is required beside characteristics. Where the part names none, the document says `not stated`.
- **A line profile** needs the normal of its plane. It is written on circles and arcs, which say it, and omitted elsewhere.

Also omitted, by name: the sizes of a torus, distances other than straight ones between centres, a fit on anything but a diameter, material modifiers and zone shapes QIF does not have for a kind, and datums on form tolerances.

## The QIF schemas

As in the first PR: no schema or sample file is included. The schemas used for checking are the DMSC's from `QualityInformationFramework/qif-community` (Boost Software License 1.0).

## Limitations

- Surface texture and notes are not in `scx-pmi-model` and not written.
- `CharacteristicItems`, which an inspection plan makes for the parts it measures, are not written.

## Checks

All runs are finished. Run on 5f07f828:

- `cargo test -p scx-qif`: 33 tests passed
- `cargo test -p scx-pmi-model -p scx-epoch`: 8 tests passed (`scx-pmi-model` has none of its own)
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, and the static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 28 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. This found one fault the tests had not: a line profile without its required vector.
- By hand: the DMSC's XSLT checks report nothing on format or semantics. Their proposed hints name turned faces, a cavity, a sheet's free edges, two bodies in one part, and that the requirements have no drawn annotation.

- The whole stack (`claude/qif-read` at 456be180) merges without conflict with `claude/xml-crate` at 0e9b8dd1 and `main` at b5333a66. In that merge the tests of `scx-qif` and `scx-xml` and their Clippy pass, and the documents written are the same bytes.

Not run: `cargo test -p scx-step` (this PR does not change it; #445 does), the workspace's full test suite and `scx-difftest`.
