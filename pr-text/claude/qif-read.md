scx-qif: read a part's model, identifiers and requirements

Closes #434 together with #462, #471 and #472 (tracker #436). Last of a stack: qif-model, qif-requirements, qif-results, qif-read.

**final: `4e2d1faf`**, which contains `claude/qif-results` (#472) at 15e532bd and `main` at f61b022f.

**Base:** `claude/qif-results` (#472), and with it #471, #462 and #445. This PR stays a draft until the PMI records of #445 are in `main`.

## What changes and why

`read::model` reads a QIF 3 document of any system: the part's bodies, the persistent identifiers of their entities, and its requirements as `scx-pmi-model` records on those bodies.

- Each `Body` is restated as a STEP exchange and built by `scx_step::import`, as `scx-iges` does. So QIF bodies get the same build, checks and findings, and each document number leads to its face, edge or vertex.
- Datums, datum reference frames, datum targets, dimensions and tolerances come back as the records that `Part::requiring` writes, with designators and identifiers.
- What is not read is named with its number and the reason, and the rest is read.

## Decisions to review

- **Solid or surface.** Closed shells are a solid unless the body's form is `SHEET`. Open shells, and faces of a body without shells, are sheets.
- **Definitions that say more than a record can**, such as a projected zone or a tangent plane: the record is read, and the element is named as left out. Where the meaning would change, such as a reciprocity modifier, the characteristic is not read.
- **A datum whose feature is not read** is left out, and so is every frame and target that names it. Every letter in the result is a datum's of the same part.
- **A distance end** on a cylinder comes back as the cylinder's axis, which is what QIF measures from.
- **Tolerances** the document states for edges and vertices become the build's accuracy, between 1e-5 and 0.05 mm.
- **One part** is read, the one `RootPart` names. Other parts are named as not read.

## Hostile input

The same limits as for results: those on the XML, at most 2^22 elements and 2^26 steps to follow references. A shell, face or loop belongs to one owner, so no small file can ask for the same faces many times. Tests cut and damage a document, close a circle of feature groups, and put 10,000 requirements on one large definition.

## The QIF schemas

As in the first PR: no schema or sample file is included. The schemas and samples used for checking are the DMSC's from `QualityInformationFramework/qif-community` (Boost Software License 1.0).

## Limitations

- Not read, and named: binary control points, geometry placed by a transformation, `Aggregate13`, `Polyline13`, `Spline13`, parabolas, hyperbolas, extruded, revolved, ruled and offset surfaces, meshes, assemblies.
- Not read, and named: width, length and other characteristics `scx-pmi-model` has no kind for, one-sided tolerances, features that name no entity of a body.

## Checks

Run on 4e2d1faf:

- `cargo test -p scx-qif`: 79 tests passed (23 unit, 56 integration). The solids come back to their closed-form volumes with no finding and nothing healed, and the plate's records and identifiers as they were written.
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, layers with the list of outside crates, and the other static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 35 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. They are the same bytes the earlier version with our own XML crate wrote.
- By hand: the six NIST models among the DMSC's samples are read. Each solid builds with no finding and no face turned. 157 of their 189 characteristics are read, and the others are named. Written again by this crate, all six validate against the published schemas. This ran on 584b840d, before the last commit of #472, which changes only a match arm that is never reached.

Not run: the workspace's full test suite and `scx-difftest`. The volumes of the NIST models have no published value here to compare with.
