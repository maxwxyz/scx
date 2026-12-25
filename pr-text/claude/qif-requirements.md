scx-qif: write a part's PMI as QIF features, datums and characteristics

Part of #434 (tracker #436). Second of a stack: qif-model, qif-requirements, qif-results, qif-read.

**final: `8f6ab9b3`**, which contains `claude/qif-model` (#462) at 43ddb892 and `main` at 3d2378fa.

**Base:** `claude/qif-model` (#462), which has to land first. The PMI records are `main`'s, from #445.

## What changes and why

`Part::requiring` takes the part's PMI (`scx_step::pmi::Pmi`, so the same records go into a STEP and a QIF file). The writer states it as QIF features, datum definitions, datum reference frames, datum targets and characteristics. Every length of them is in the document's unit, mm or inches (#462).

- Each dimension and geometric tolerance is one characteristic with its definition and nominal, on the features of its faces, edges and vertices. All 15 tolerance kinds have a QIF characteristic.
- `Mark` gives a record its designator and persistent identifier. A characteristic carries both in its `CharacteristicDesignator`; a datum or target carries the identifier as `PersistentId`.
- `Written::requirements` says which number each record has. `Written::omitted` names each record QIF has no element for, and why. An omitted record leaves nothing behind.

## Decisions to review

- **The PMI records stay modules of `scx-step`.** `scx-qif` stands above `scx-step` in `layers.txt` and uses it for the geometry already, so nothing changes in the layers. The placement note in `docs/research/100-step-pmi.md` (D141) puts the move to a crate of their own at the first format other than STEP, which is this one. This PR does not make that move, because `scx-qif` needs `scx-step` either way and a crate would save it nothing. The note is unchanged; if you want the crate now, only the `use` lines here change.
- **A zone whose form is not known** (`Zone::Unknown`) has no element in QIF. Such a tolerance is omitted as `Omission::Zone`.
- **A tolerance of zero** is written, as at a material condition.
- **No tolerance** is written as `NonTolerance` `MEASURED`, because the schema asks for a tolerance or this.
- **Angles** are in radians, the document's unit, so they read back as the same number.
- **A distance** is one-dimensional along the normal of a plane at one end, or square to two parallel axes, and three-dimensional otherwise.
- **Composite tolerances** are composite segments where all frames have one kind and the same items (position and profile up to four frames, symmetry up to three). Others are omitted.
- **Features.** Faces that form one cylinder, cone, sphere or torus are one feature, pieces of one only where together they go all the way round. Pieces of a sphere or torus that a latitude ends stay a group of features. A round face of less than half a turn is the schema's segment type with its sweep. Different items that a size takes together are a `Group`.
- **Datum targets** have a feature zone of their shape, place and size.
- **A standard** is required beside characteristics. Where the part names none, the document says `not stated`.
- **A line profile** needs the normal of its plane. It is written on circles and arcs, which say it, and omitted elsewhere.

Also omitted, by name: the sizes of a torus, distances other than straight ones between centres, a fit on anything but a diameter, material modifiers and zone shapes QIF does not have for a kind, and datums on form tolerances.

## The QIF schemas

As in the first PR: no schema or sample file is included. The schemas used for checking are the DMSC's from `QualityInformationFramework/qif-community` (Boost Software License 1.0).

## Limitations

- Surface texture and notes are not in `scx_step::pmi` and not written.
- `CharacteristicItems`, which an inspection plan makes for the parts it measures, are not written.

## Checks

Run on 8f6ab9b3:

- `cargo test -p scx-qif`: 47 tests passed (12 unit, 35 integration)
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, layers with the list of outside crates, and the other static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 53 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. 28 of them are the same bytes the earlier version with our own XML crate wrote, the others are new. The DMSC's XSLT checks report nothing on format or semantics for all of them.

Not run: `cargo test -p scx-step` (this PR does not change that crate; it ran on #475), the workspace's full test suite and `scx-difftest`.
