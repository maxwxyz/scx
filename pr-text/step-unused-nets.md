scx-step: the unused records of a file as nets with anchors (#561, step 2)

Part of #561, step 2, and of #436. Builds on #576.

## Problem

A caller that changes one part of a file and sends it back wants to keep what it did not touch: the requirements, the ply tables, the approvals. The import report names those kinds with a count and the first entity id. The caller cannot tell from that which records belong together, nor which face or part they are about.

## Change

**`scx_step::nets::read` gives the unused records as nets.** A net is one record, its root, with everything it needs. It ends at the anchors: the records that the import used, each given as the item the caller knows it by.

```rust
let nets = nets::read(&exchange, &ReadOptions::default(), &Limits::default())?;
for net in &nets.nets {
    // net.root, net.what: ["requirements and evidence"]
    // net.records: entity ids in nets.records
    // net.anchors: entity ids in nets.anchors, as Anchor::Item(FileItem::Face(12))
}
```

| Anchor | Known to the caller by |
|---|---|
| `Part` | the part's `definition`, and which of its records |
| `Occurrence` | the usage's `entity`, and which of its records |
| `Body`, `Mesh` | their `entity` |
| `Item` | `FileItem`, a face, an edge or a vertex |
| `Pmi` | the part's shape and the place in its `PartPmi` |
| `File` | the external file's `document` |
| `List` | nothing: a list of styles, a layer or what is hidden, which the caller has on the items |

**What belongs to a net.** All that the root refers to, down to the anchors, and the records that say something about one of these without being named by it: the date of an approval, the usage that names the face, a second name. A table (`ABOUT`) says for each such kind at which attribute it names its subject. A linking record that the report counts itself, as a requirement on a shape aspect does, goes only with a subject that is in a net without it. So two requirements on one aspect are two nets.

**What is a root.** A record that no other holds in this sense. Every record that the report counts is in a net, or its net is in `left_out`. No net is within another. What several nets need is in each of them and once in `Nets::records`.

**What names a net from outside.** A part's representation lists a free curve, and a tolerance has the measure that a net qualifies. The records of the net do not say so. `Nets::named` gives those anchors for each record, which step 3 needs to put a record back into its list.

**The lowest edition** of AP242 that has all entity types of a net is `Net::edition`. This is point 4 of the issue. It stayed small, since the lists of names were there from step 1.

**Nothing is interpreted or checked.** The module says so, and so does the `Display` of the result.

The change adds one public module. `read` and `import` give what they gave before.

### Decision on the open question of the issue

A net carries `Exchange` records with a table of anchors, as recommended there, and no type of its own. The records of all nets are one `Exchange`, under the ids of the file. A net lists the ids that are its own.

### Limits on the output

`Limits` has a number of nets (100,000), of records (1,000,000) and of bytes (64 MiB). A net that does not fit is in `left_out` with its root and the limit it is over, and the next one that fits is given. So the total number is always known. A record that several nets share counts for each of them. How often its values are gone through again is limited too, so a file cannot make the work the product of its nets and a large record.

## Result

The table of the issue, as far as it is about reading:

| Case | Expected | Measured |
|---|---|---|
| A box with one requirement on one face | one net, one anchor of kind face | one net of 4 records. One anchor is a face. The others are two records of the part, its shape and its representation, which the shape aspect and the usage name. |
| Two requirements that share a person | two nets, the person once | the same |
| A record that points to itself, a loop of 1000 | ends, one net | the same |
| 1,000,000 unused records | a limit on records and bytes, and the total number | 100,000 nets given and 900,000 left out at the default. The limits on records and on bytes hold in tests of their own with 10,000. |
| A file that scx wrote | no nets | the same |
| A net of an Edition 4 record | (writing) | `edition` says `Fourth` |

The other rows are about writing, which is step 3.

**Real files.** Run over the 237 STEP files of #576, 231 of which `read` takes and 6 of which it refuses. 32 have nets, 30 of them NIST PMI files: 4,147 nets in all, 613 at most in one file. None is over the default limits. 3,210 of the nets are an `ID_ATTRIBUTE` with what it names.

**Changed files.** 374,083 changed copies of 66 test files, with requirements, approvals, a drawing and groups added, 163,086 of which `read` takes. No panic. Every net was whole and none was within another, the groups were those of the report, and small limits held and gave the same total. This run is not in the repository. A smaller one with references at random is (`nets_of_random_references_are_whole`).

### Time

The normal import does nothing for the nets. Measured in a release build at 5492a5b730 against its base b9afbd07b9, in turns on one machine:

| File | Call | Before | After |
|---|---|---|---|
| 3,000 blocks, 288,053 records, 12 MB | `read` | 77.6 to 84.8 ms | 77.3 to 78.7 ms |
| | `import` | 1,771 to 1,796 ms | 1,756 to 1,774 ms |
| | `nets::read` | | 111 to 125 ms, no nets |
| `nist_ftc_09` (AP242 Edition 1), 11,662 records, 6 MB | `read` | 8.6 ms | 8.6 ms |
| | `import` | 63 to 64 ms | 62 to 65 ms |
| | `nets::read` | | 64 to 72 ms, 225 nets |
| The blocks with 1,000,000 unused records, 67 MB | `read` | 1.31 s | 1.19 s |
| | `nets::read` | | 3.7 s, 100,000 nets |

The ranges are the fastest runs of three rounds, and 8.6 ms is the median over ten rounds of 45. The differences between before and after are within the spread. On the NIST file the nets take as long as the import, since the long point lists of the drawing are gone through several times.

## Limits

- A drawing is one net with all it lists, its views and callouts. In the NIST files that is up to 9,400 records in AP242 and up to 29,900 in AP203. Several saved views of one drawing are several nets, and each has the drawing.
- A net can hold what another reader gives too, as an attribute with a value it reads and another it does not. The caller sees both.
- `edition` goes by entity types. Whether each attribute allows its value in that edition is not looked at.
- A body that the import skipped is in `skipped` with its reason, as before, and in no net.
- A linking kind that is not in the table is the root of a net that holds its subject. Two such links on one record are two nets with the same subject.
- The two halves of a relation such as `REQUIREMENT_ASSIGNED_OBJECT` are joined where they are written as simple records. Written as one record of several types, each is a net of its own.
- Writing the nets back is step 3.

## Checks

- At 5492a5b730, all tests of `scx-step`: 1,752 passed, 0 failed, 8 ignored in the repository. Among them the 21 new ones in `tests/nets.rs` and 4 on the tables. The NIST files were there for the tests that read them.
- At 5492a5b730, `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- At 62bd91907e, which adds two entries to the README of the crate, `cargo xtask lint`: passed.
- Merged with main at c1155d612a and with #573 (ad8f31119c), without a conflict: the library tests and `nets`, `unused` and `usages` of `scx-step`, 299 passed, 0 failed.
- Left to CI: the crates that use `scx-step`, wasm and the other platforms.
