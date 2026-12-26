scx-step: save the unused records of a file and write them back with its parts (#561, step 3)

Part of #561, step 3, and of #436. Builds on #585.

## Problem

`nets::read` (#585) gives the caller the records that the import does not use, as nets that end at anchors. The caller could look at them, but had no way to save them with its design or to put them into the file it writes. The requirements, approvals and drawings of a file were still lost when one part of it was changed.

## Change

### Saving

`Nets::to_text` gives all that a `Nets` has as one text, and `Nets::from_text` gives the same `Nets` again: the records, the anchors, the nets, what names a record from outside, the lists and the header of the file.

- **Which file.** The anchors are entity ids, so they mean something only beside the file they are from. `Nets::file` says which it was: a `FileId` with the number of its entities and a digest of its header and records. `FileId::of(&exchange)` gives the same for that file again. It tells files apart and proves nothing. It is no check value and no signature.
- **No STEP file.** A net ends at its anchors, and these are not in the text, so it is no model. It begins with the line `SCX-STEP-NETS 1`, which no STEP reader takes. What follows is in the syntax of Part 21, so `scx-p21` writes and reads it and there is no new dependency.
- **Lossless.** Infinite values, which Part 21 has no form for, are kept too.
- **Damaged texts.** `LoadError` says why a text is refused: not one of these, a later version, a syntax error, an entry that is not as it was written, a record or an anchor that is missing, an id that is both.

```
SCX-STEP-NETS 1
ISO-10303-21;
HEADER;
FILE(164,"0EC449C80222BBF18");
NET(#900011,('requirements and evidence'),(#900010,#900011,#900012,#900013),(#17,#51,#126),());
ANCHOR(#17,.PART.,#16,.SHAPE.);
ANCHOR(#51,.FACE.,#51);
ANCHOR(#126,.PART.,#16,.REPRESENTATION.);
SOURCE();
FILE_DESCRIPTION(...); FILE_NAME(...); FILE_SCHEMA(...);
ENDSEC;
DATA('RECORDS',());
#900010=REQUIREMENT_ASSIGNMENT('R90001','flat within 0.1','','');
...
```

### Writing

`WriteOptions::nets` takes nets together with the new item for each anchor.

```rust
let nets = nets::read(&exchange, &ReadOptions::default(), &Limits::default())?;
let saved = nets.to_text()?; // with the design
let kept = KeptNets::new(Nets::from_text(&saved)?, |anchor| match anchor {
    Anchor::Part { .. } => Some(NewItem::Part(0)),
    Anchor::Item(FileItem::Face(id)) => face_now(id), // NewItem::Item, or None if it is gone
    _ => None,
});
let written = write(&parts, 0, &WriteOptions::default().keeping(kept), &mut cx)?;
// written.nets: what is in the file. written.omitted: Omitted::Net { at, cause } for the rest.
```

- The records get new entity ids and are otherwise written as they were read. References to an anchor lead to the entity of the same kind that the new item has: a `PRODUCT_DEFINITION_SHAPE` to that of the part, a `DATUM` to that of the datum.
- A record that several nets of one `KeptNets` need is written once.
- `KeptNets::only` leaves out nets that the caller does not want any more, an approval for example. Nothing is said of those.
- `write`, `write_files`, `write_composite` and the `plan` functions all take them. With `write_files` a net goes whole into the file of the part that all its anchors are of, else into the structure file.
- `WrittenNets` counts the nets and records and gives the new entity id of each root. Its `Display` and the module say that nothing was interpreted or checked.

**A net is written whole or not at all.** That is decided before the file is begun. Each net left out is in `Written::omitted` with its cause, or refuses the file with `refusing_unwritable()`.

| `NetCause` | When |
|---|---|
| `NoItem` | the caller has no new item for an anchor |
| `NotWritten` | the new item is not in the file, or its PMI record or mesh was left out itself |
| `OtherKind` | the new item is of another kind, as an edge for a face |
| `List` | the net names a layer or another list that the import reads itself |
| `Missing` | the file it is from did not have a record either |
| `NoForm` | a value has no Part 21 form, as `1.E999`, which is read as infinite |
| `NoEdition` | no edition of AP242 has all its entity types |
| `Edition` | the edition of the file does not have them all |

**The edition.** With none named, the file is in the lowest edition that has the entity types of all nets too, and `Written::needing` says which net asked for it. Where the caller named one, a net that needs another is left out.

**The lists that named a record from outside.** A layer, an `INVISIBILITY`, a list of styled items or a part's representation with free curves is written again with the records that are written and nothing else, beside the file's own. The free curves of a part get a `SHAPE_REPRESENTATION` of their own for each net, related to the part's by a `SHAPE_REPRESENTATION_RELATIONSHIP`, since an `ADVANCED_BREP_SHAPE_REPRESENTATION` may not list them. What else named a record, as a tolerance does with the measure that a net qualifies, has new entities in the file that do not name it. These cases are listed in `WrittenNets::unnamed`.

On the read side this adds `Nets::file`, `Nets::lists`, what a list says beside what is in it, and `Anchor::Pmi` says which entity of a PMI record it is (`PmiEntity`), since a composite tolerance or a datum has several.

## Result

The rows of the table in the issue that are about writing:

| Case | Expected | Measured |
|---|---|---|
| The net written with the same box | read again: the same net, the same face, equal attribute values | the same: 4 records, the same face told by its corners, equal values. All entities of the file without the net are unchanged before them. |
| Two requirements that share a person | two nets, the person is written once | two nets of 14 records together, one `PERSON` |
| The anchor of one net is missing on writing | this net is left out and listed, the other is written | the same, with `NoItem` and the anchor's id. `plan` says the same beforehand. |
| A net of an Edition 4 record, Edition 1 named | left out and listed | the same, with `Edition`. With no edition named the file is in Edition 4 and has the net. |

**Real files.** 32 of the 237 files of #576 have nets. The nets were read, written with the bodies and the PMI that the import gave, read again, and written once more. 2 of the files have only meshes, which this run did not write.

| | |
|---|---|
| Nets in the other 30 files | 3,402 |
| Written | 2,985 |
| Read again from the new files | 2,985 |
| The same net: records, values, anchors, groups | 2,808 |
| All records of the old net in the new one, and more | 176, the free curves with the representation they are in now |
| The same records in one group more | 1, a plane that is counted under "surfaces" too |
| Files in which the second round changed nothing | 30 of 30 |

The 417 others were left out with `NoItem` or `NotWritten`, since the import or the write did not take the face, body or PMI record they are on. 314 of them are in `nist_ctc_04` (AP242 Edition 1), whose two bodies the import does not build. In every file the entities before the nets are those of the file without them, but for the edition's year in `APPLICATION_PROTOCOL_DEFINITION` where a net needs a later one.

**Changed files.** 175,943 changed copies of 66 test files, with requirements, approvals, a drawing and groups added. 76,347 of them were read, had nets, and were written with random new items, some of them wrong or missing, and in random editions. For 19,050 of these the nets themselves were damaged before the write, and 19,158 were also written as several files. No panic and no refused file. Every net was either written or listed, no reference led nowhere, the entities before the nets did not change, and `plan` said the same as `write`. Undamaged nets were saved and read again as they were. Each saved text was also read with random damage: 9,769 could still be read, the others were refused with a cause. The slowest read or write took 15 ms.

This run is not in the repository. Smaller ones are (`random_nets_are_written_whole_or_not_at_all`, `random_damage_is_read_or_refused`). It found three faults that are corrected here and have tests: a net with an infinite value failed the whole write, a long record was gone through once for each of its references, and a damaged text in which one id was a record and an anchor was read and then failed the write.

79 of the copies were read back with another number of nets. These were not looked at one by one. In 8 of 9 such copies from an earlier run it was the representation described under Limits, in one the changed geometry.

### Time

Release build at 29e5904629, 3,000 blocks in one file of 12 MB, best of five:

| Nets | Records in them | `write` | `to_text` | `from_text` | Text |
|---|---|---|---|---|---|
| none | | 293 ms | | | |
| 1,000 | 4,000 | 315 ms | 2 ms | 4 ms | 0.4 MB |
| 10,000 | 40,000 | 388 ms | 22 ms | 45 ms | 3.6 MB |
| 100,000 | 400,000 | 1,191 ms | 238 ms | 421 ms | 33 MB |

A write without nets gives the same file as before. In the 32 real files, `to_text` and `from_text` took at most 82 ms each and the `FileId`, which `nets::read` makes, at most 13 ms.

### Saved and read again

All tests of the writer, the corpus run and the changed files write nets that were saved and read from the text in between. The nets read were equal to those saved in every case. The texts of the 32 real files have 43 MB together, against 54 MB of the files. The largest has 5.7 MB, since the drawings are most of these files. In one file the text is a tenth larger than the file, as several saved views each list the records they share.

## Limits

- Nothing is interpreted or checked. Whether a requirement or an approval still holds for a changed part is for the caller to say.
- Coordinates stay numbers in the units of the old context, which is written with them. A file can therefore have several contexts. Where a record has a length in the units of the part's own representation, that number is not converted. In the 32 files these are only origins at 0 and cameras.
- One new item for each anchor. If a face was split in two, the caller picks one.
- A free curve that is not the root of its net can be read back as one net more, for the representation it is in now. Writing that again adds none.
- A net on the document of an external file, or on a list, is left out.
- An attribute that the caller has from another reader and also in a net can be in the file twice.
- As the issue says: no signatures, no check values, and no merging of two files with nets for the same part.

## Integration status

Built on #585 at 62bd91907e and not merged with main. #585 lands with private fields and methods on `Nets` and `Net`, and the `Exchange` inside only lent. To adapt here:

- **The writer** reads the nets only inside `KeptNets` in `write/nets.rs`: in `new`, `only` and nine private methods of a line or two (`root_of`, `records_of`, `anchors_of`, `record`, `list`, `anchor`, `named`, `named_by`, `to_write`). Their bodies change to calls of the new type. The rest of the write side does not see the fields.
- **The saved form** is `nets/saved.rs`, a child module of `nets`, so it can keep using private fields. What the landing adds to `Nets`, as `source()` and `reported()`, needs an entry in the text. Until this lands, version 1 can still change.
- **New on the read side** are `Nets::file`, `Nets::lists` and `PmiEntity`. They need a place in the new type.
- **An anchor for construction geometry** needs a word in `anchor_params`, whose match is exhaustive and does not compile without it, and in `anchor_of`. The writer leaves such a net out, with `NoItem` or `OtherKind`, until `NewItem` has a kind for it.
- **Meshes.** On main at fc6cac73d0, `write_files` gives each file only its own meshes and numbers them anew. `NewItem::Mesh` is the index among all meshes handed in, so the nets of a file (`Given`) have to translate it, as `Held::mesh` in `write/files.rs` does for the rest. Otherwise a net on a mesh leads to another mesh or is left out when an assembly is written as several files. No test here covers this, since the base does not write the meshes of several parts into several files.
- **Conflicts** with main at fc6cac73d0, beside those of #585 itself: `pmi.rs`, `write.rs` and `write/{error,files,mesh,pmi}.rs`.

## Checks

At 29e5904629:

- `cargo test -p scx-step` with the NIST files in place: 1,776 passed, 0 failed, 8 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- The run over the 32 real files, the changed files and the times above, with programs that are not in the repository.

At the head, 93feee4eb1, which differs from it in one documentation link:

- `cargo xtask lint`: passed.
- The 28 tests of nets, saving and writing them: passed.
- `cargo doc -p scx-step --no-deps`: 18 warnings, all on lines that this change does not touch.

Not run: the tests of the other crates, any other platform, and anything together with main. No other program has read a written file with nets.
