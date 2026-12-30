# Plan: construction geometry and free curves as what PMI is on (#933)

Base: main 54e2907924. Independent of the work on #705.

## What is there

- `Part::construction` writes named planes, axes and points in one `CONSTRUCTIVE_GEOMETRY_REPRESENTATION`,
  `Part::curves` named sets of curves in the part's wireframe representation.
- The PMI reader gives such an item as `FileItem::Geometry(entity)`. `on_bodies` has nothing for it and leaves the
  record out, so a datum on a construction plane is lost with every tolerance that names it.
- `pmi::Item` has faces, edges, vertices and centres of a body only. The checks before the first record is written
  name what does not write, and what goes with it.

## What is added

- `pmi::Item::Construction(k)` and `pmi::Item::Curves(k)`: the k-th entry of `Part::construction` and of `Part::curves`.
- `On::of_part(item)`: an `On` that is on no body. Its `body` is `On::NO_BODY`, which is no index of any list, so
  nothing takes it for body 0.
- The writer keeps the entity of each construction item and curve set with its representation. A usage of a feature names
  it there, as RP 4.1 6.8 has it. No second record of the plane is written.
- `pmi::on_import(read, import)` gives `FileItem::Geometry` its places in the lists of the import, for the part the PMI
  is of. `on_bodies` stays as it is for callers with bodies alone.
- An index past the list is `PmiCause::NotWritten` with the item. The datum goes, and each tolerance that names it with
  its own cause, in `plan` and in `write`. With `OnUnwritable::Refuse` nothing is written.

## What is not

- One curve of a set as an item: the set is the least that is named.
- Annotations drawn on construction geometry, and figures (area, length) of it in the validation properties.
- Items whose place in the part is not the identity: the lists of the import say where they are, and it is for the
  caller to move them.

## Tests

- Block 10 x 8 x 3, plane z = 2 as datum A, parallelism of the top to A, editions 1 to 4, two occurrences: one plane in the
  file, the datum and the tolerance back on the same items.
- An axis, a point and a set of curves as the feature of a record; a feature of a face and a plane together.
- The plane taken out: `plan` and `write` name the datum and the tolerance, the strict mode refuses.
- The files ctc_02 and stc_09 there and back where the corpus is present, and a small file that has what they have.
