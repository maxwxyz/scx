scx-qif: read measured results with the requirement each answers

Part of #434 (tracker #436). Third of a stack: qif-model, qif-requirements, qif-results, qif-read.

**final: `40298555`**, which contains `claude/qif-requirements` (#471) at 8f6ab9b3 and `main` at 3d2378fa.

**Base:** `claude/qif-requirements` (#471), and with it #462. They have to land first.

## What changes and why

`read::results` reads the measured characteristics of a QIF 3 document. Each comes with its value, its extremes and uncertainty in mm or radians, its verdict, and the requirement it answers.

- A measurement names a characteristic item, the item its nominal. The reader follows both and gives the requirement's designator and persistent identifier.
- Item or nominal may be in another document. The reference then has that document's `QPId` and the number there, which is what `Written::requirements` gives for a document this crate wrote. A test goes that whole way.
- A measurement has the part it was taken on (`ActualComponentId`) and its time, a result set its parts and the start of its inspection, and `Results::components` the serial number and the place in the assembly of each part. All are empty where the document says nothing. A set that names one part does not give it to its measurements: the caller sees both.
- What is not read is named: measured features, measured point sets (their numbers may be binary), characteristics that are no length or angle, and each measurement with a fault. The rest is read.

## Decisions to review

- **Units.** A unit the value names goes before the primary PMI unit, and that before the primary unit, as the schema says. A factor within 1e-9 of a degree's is taken as exactly a degree.
- **No unit stated.** The schemas allow it and define no default, and five of the DMSC's samples do it. Such a value is not guessed: it is `Unreadable::Unit`, unless the caller gives `assume_units`, as in `scx-step`.
- **Which identifier.** The identifier is the nominal's, or else the item's. The designator is the item's, or else the nominal's.
- **A fault in one measurement** leaves out that measurement. A repeated or impossible `id`, a wrong `QPId` or a wrong unit refuses the document, because no reference in it could be trusted.
- **Times** are the document's own `xs:dateTime` text, so one with a zone and one without stay apart. A text that is none is named and left out.
- **A reference to a part that is not there** is named in `skipped`. The measurement stays, without a part.
- **Tapers** are not read: the schema types them as lengths, but a taper is a ratio.

## Hostile input

`quick-xml` finds the tags, pairs them up, resolves namespaces and replaces the five predefined entities. It has almost no limits and lets some malformed documents through, so `read/xml.rs` adds:

| Limit | Value |
|---|---|
| Size of the document | 1 GiB (new; the caller's bytes were not bounded before) |
| Depth | 256 |
| Attributes of an element, namespace declarations included | 256, of which 128 declarations in scope (`quick-xml`'s own) |
| Length of a name or namespace | 1024 bytes |
| Nodes, those passed over included | 2^24 |

- A document type is refused, so there are no entities but the five and character references.
- A document cut off anywhere is refused. So are a second root, text outside the root, forbidden characters, wrong names, undeclared prefixes and repeated attributes.
- UTF-8 and UTF-16 are read, other encodings are refused.
- An error names the line and column where the piece of markup starts.
- Text of the document in an error is escaped when printed, so it stays on one line.
- `ReadError` has its own `XmlFault` and `XmlLimit`, so `quick-xml`'s types stay out of the interface.

Less strict than #449 was: an encoding declaration that contradicts the bytes, such as UTF-16 in a UTF-8 file, is read by the bytes. The value of `standalone` and the order inside the XML declaration are not checked.

The reader keeps only the parts it needs, at most 2^22 elements, and takes at most 2^26 steps to follow references and copy what they lead to, so many references to one large element cannot make its work grow with the square of the size. Each further look at an element costs its elements and the bytes of its long texts. No count in a file is believed, and nothing recurses. Tests hold each limit at its value and one beyond it, except the size and the nodes, which they check with a smaller bound. They refuse 61 malformed documents at their place, flip every bit of a sample, read 50,000 random strings of markup, cut a document at every byte, damage it 4000 times, and point 100,000 measurements at one large item, 2,000 at a designator of 1 MiB and 5,000 at an element with 1 MiB of text, and read 20,000 measurements without a number.

## The QIF schemas

As in the first PR: no schema or sample file is included. The schemas and samples used for checking are the DMSC's from `QualityInformationFramework/qif-community` (Boost Software License 1.0).

## Limitations

Only lengths and angles. Statistics, measured features and point clouds are not read. Composite segments of a measured position are passed over.

## Checks

Run on 40298555:

- `cargo test -p scx-qif`: 84 tests passed (29 unit, 55 integration)
- `cargo test -p scx-epoch`: 8 tests passed
- `cargo xtask lint` (format, Clippy over all targets with `-D warnings`, `scx-difftest` included, layers with the list of outside crates, and the other static checks): passed. There is no pin checkout here, so derivation records were not compared.
- `cargo check -p scx-qif --target wasm32-unknown-unknown` and `cargo metadata --locked`: passed
- By hand: the 62 documents the tests write validate with `xmllint` against the published QIF 3.0.0 schemas, keys and references included. 34 of them are the same bytes the earlier version with our own XML crate wrote, the others are new.
- By hand: the reader takes all 58 of the DMSC's samples without an error and gives 1043 measurements. 12 more state no unit and are named as not read. This ran on `claude/qif-read` at 5cbe1ac1, which contains this branch.

Not run: the workspace's full test suite and `scx-difftest`.
