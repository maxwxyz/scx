scx-qif: write a part's model as QIF 3.0 with persistent identifiers

Part of #434 (tracker #436). First of a stack: qif-model, qif-requirements, qif-results, qif-read.

**final: `43ddb892`**, which contains `main` at f61b022f.

**Base:** `main`. Nothing else has to land first. The own XML crate (#449) this branch used before is gone from it.

## What changes and why

QIF 3.0 (ISO 23952) is the XML format that joins a part's model, its requirements and its measurements. This adds the crate `scx-qif`, which writes the first piece: a header, the units (mm or inches, and radians) and one part with its points, curves, surfaces, vertices, edges, loops, faces, shells and bodies.

- `write(document, header, part, cx)` gives the text, the document number of every entity written, and what in it is not certified.
- The kernel makes no identifiers. The caller hands in the document's `QPId`, the part's `UUID` and, per body, one for any face, edge, vertex, shell or solid region.
- `Header::in_unit` chooses mm or inches for every length of the document. The default is mm, and a document in mm is the same bytes as before that choice came in.
- XML is written with `quick-xml`, the first use of an outside crate under §1.6 (D140). The answers §1.6 asks for are below.
- The geometry and the division into solids and sheets are `scx-step`'s, as for `scx-iges`, so the three formats share one mapping.

## Decisions to review

- **Inches** are written as the length over 25.4 with the factor 0.0254, the way the DMSC's samples in inches state it. Read back, a length is the same but for the rounding of its last digits.
- **Identifiers on topology** are an `AttributeQPId` named `PersistentId`: the schema's topology types have no element for one. An identifier whose entity QIF has no element for (a collapsed pole edge) is listed in `Written::unwritten`. A closed surface without material is one shell in QIF and two in the kernel: the one lining the space it encloses is written, the other listed.
- **Conventions the schema text leaves open** were read off the DMSC's published NIST sample models: `AxisPoint` is where a cylinder's or cone's height is 0, arc domains are radians from `DirBeg`, nets run along u fastest, and loops run counter-clockwise about the surface's own normal even on `turned` faces.
- **`hasOuter="false"`** is written where no loop bounds a face from outside, as on a torus with a hole in it.
- **Planes, cylinders and cones** are bounded in QIF, so each is written as far as its face's boundary reaches.
- **Lines** run from vertex to vertex, as in the IGES writer.
- **Not certified** bodies are written, and the header's `Description` says so in the lines `Provenance::read` reads.
- `scx-qif` is listed among the kernel crates of `scx-epoch`, as `scx-iges` is.
- **The writer around `quick-xml`** (`write/xml.rs`) refuses characters XML cannot hold and a document left open. `quick-xml` does neither. Its types stay out of `scx-qif`'s interface.

## Outside crates: `quick-xml` 0.43.0 and `memchr` 2.8.3

`layers.txt` allows `quick-xml` 0.43 as a normal dependency of `scx-qif` alone, without default features and without any feature. That pulls in `memchr` and nothing else.

1. **Need.** QIF is XML. `scx-qif` writes it here and reads it from #472 on. Our own reader and writer was a crate of its own (#449).
2. **Licence.** `quick-xml` is MIT. `memchr` is Unlicense or MIT. A product that ships them owes the MIT notices.
3. **Unsafe code.** `quick-xml` forbids it. `memchr` has it for its vector search, on 340 lines that name `unsafe`. We have not reviewed or tested that code ourselves and rely on its wide use.
4. **Build script and macros.** Neither has a build script or needs a macro crate with these features.
5. **Network and files.** No network and no environment variables. `quick-xml` can open a file by path (`from_file`), which we never call.
6. **wasm.** `scx-qif` builds for wasm32 with both. Its tests were not run there.
7. **Indirect crates.** `memchr` only. There is no smaller choice of features.
8. **Advisories.** RustSec has two for `quick-xml`, RUSTSEC-2026-0194 and RUSTSEC-2026-0195, both fixed in 0.41.0. It has none for `memchr` (database at bc59f0e of 23 December).
9. **Maintenance.** Both are active: 0.43.0 is of 20 December, and `memchr` 2.8.4 of 6 December. If `quick-xml` stops, two files in `scx-qif` have to change, the writer here and the reader in #472. #449 would be the replacement.
10. **Hostile input.** This PR reads nothing. `quick-xml` has almost no limits of its own, so #472 sets them: bytes, depth, attributes, names and nodes, and no document types.

## The QIF schemas

No schema or sample file is in this PR, and no text of one is copied. The tests write their documents from bodies they build. The schemas used for checking are the DMSC's, from `QualityInformationFramework/qif-community` (`bindings/CPP-Kramer/schema/*.xsdOrig`), a repository under the Boost Software License 1.0. Each schema file says it is part of an open standard and shall not be used to claim proprietary rights. The crate's documentation says how to repeat the check.

## Limitations

- Refused by name: parabolas and hyperbolas (the schema does not define their `A` and `B`), procedural surfaces, tori that meet themselves, and faces of a plane, cylinder or cone that no loop bounds from outside: QIF has only bounded ones.
- Not written: curves in surface parameters (`Curve12`, optional), colours, assemblies.
- The document is built in memory.

## Checks

Run on 43ddb892:

- `cargo test -p scx-qif`: 29 tests passed (8 unit, 21 integration)
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, layers with the list of outside crates, and the other static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 30 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. 15 of them are the same bytes the earlier version with our own XML crate wrote, the others are new. The DMSC's XSLT checks report nothing on format or semantics for all of them.

The tests evaluate the written curves and surfaces themselves: edges end at their vertices, loops close and lie on their surfaces, normals point out of the material.

Not run: the workspace's full test suite and `scx-difftest`. No existing crate's code changes, apart from the crate list in `scx-epoch`.
