scx-qif: write a part's model as QIF 3.0 with persistent identifiers

Part of #434 (tracker #436). First of a stack: qif-model, qif-requirements, qif-results, qif-read.

**Base:** `claude/xml-crate` (#431) at c0cd0ee2. That PR has to land first.

## What changes and why

QIF 3.0 (ISO 23952) is the XML format that joins a part's model, its requirements and its measurements. This adds the crate `scx-qif`, which writes the first piece: a header, the units (mm and radians) and one part with its points, curves, surfaces, vertices, edges, loops, faces, shells and bodies.

- `write(document, header, part, cx)` gives the text, the document number of every entity written, and what in it is not certified.
- The kernel makes no identifiers. The caller hands in the document's `QPId`, the part's `UUID` and, per body, one for any face, edge, vertex, shell or solid region.
- The geometry and the division into solids and sheets are `scx-step`'s, as for `scx-iges`, so the three formats share one mapping.

## Decisions to review

- **Identifiers on topology** are an `AttributeQPId` named `PersistentId`: the schema's topology types have no element for one. An identifier whose entity QIF has no element for (a collapsed pole edge) is listed in `Written::unwritten`.
- **Conventions the schema text leaves open** were read off the DMSC's published NIST sample models: `AxisPoint` is where a cylinder's or cone's height is 0, arc domains are radians from `DirBeg`, nets run along u fastest, and loops run counter-clockwise about the surface's own normal even on `turned` faces.
- **`hasOuter="false"`** is written where no loop bounds a face from outside.
- **Planes, cylinders and cones** are bounded in QIF, so each is written as far as its face's boundary reaches.
- **Lines** run from vertex to vertex, as in the IGES writer.
- **Not certified** bodies are written, and the header's `Description` says so in the lines `Provenance::read` reads.
- `scx-qif` is listed among the kernel crates of `scx-epoch`, as `scx-iges` is.

## The QIF schemas

No schema or sample file is in this PR, and no text of one is copied. The tests write their documents from bodies they build. The schemas used for checking are the DMSC's, from `QualityInformationFramework/qif-community` (`bindings/CPP-Kramer/schema/*.xsdOrig`), a repository under the Boost Software License 1.0. Each schema file says it is part of an open standard and shall not be used to claim proprietary rights. The crate's documentation says how to repeat the check.

## Limitations

- Refused by name: parabolas and hyperbolas (the schema does not define their `A` and `B`), procedural surfaces, and tori that meet themselves.
- Not written: curves in surface parameters (`Curve12`, optional), colours, assemblies.
- The document is built in memory.

## Checks

All runs are finished. Run on bef7e1f9:

- `cargo test -p scx-qif`: 19 tests passed
- `cargo test -p scx-xml -p scx-epoch`: 46 tests and 2 doctests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, and the static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown`: passed
- By hand: the 15 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. The same setup accepts the DMSC's own 58 sample files and rejects three documents broken on purpose.
- By hand: the DMSC's XSLT checks (`qif-validation-tools`, run through libxslt) report nothing on format or semantics. Their proposed quality hints name what the bodies have: turned faces, a cavity, a sheet's free edges, two bodies in one part.

The tests evaluate the written curves and surfaces themselves: edges end at their vertices, loops close and lie on their surfaces, normals point out of the material. Swapping `turned`, the loop direction, the base of a cylinder or an ellipse's quarter turn makes them fail.

- The whole stack (`claude/qif-read` at 456be180) merges without conflict with `claude/xml-crate` at 0e9b8dd1 and `main` at b5333a66. In that merge the tests of `scx-qif` and `scx-xml` and their Clippy pass, and the documents written are the same bytes.

Not run: the workspace's full test suite and `scx-difftest`. No existing crate's code changes, apart from the crate list in `scx-epoch`.
