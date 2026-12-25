# Replies for #457

## 5054122223 (composite/graph.rs)

Fixed in e429122a. `PROPERTY_DEFINITION_REPRESENTATION` may name a `SHAPE_ASPECT` directly: its `definition` is a `represented_definition`, which has `shape_aspect`. `SHAPE_DEFINITION_REPRESENTATION` may not: the edition 4 schema narrows `definition` to `property_definition`. What such a record means is still clear, so both are read as the aspect's shape: it is in `Ply::shapes`, and its body is a layer's and no part's. The import still reports the invalid record as left out. Test, which failed before: `a_representation_given_to_an_aspect_is_its_shape`.

## 5054122226 (composite/shape.rs)

Fixed in e429122a. A related representation that is not in the file, or an entity that is no representation, is listed as `UnreadKind::Malformed`, and the shape's `whole` is false. What the shape has of its own is still read. Test, both cases, which failed before: `a_related_representation_that_is_none_is_said`.

## 5054305670 (composite/graph.rs)

Fixed in 6a08f8b6. An occurrence that names its parent and no child is kept, so the table it is in is `Fault::Missing` with that occurrence, in all kinds of table, and gives no thickness. One below a ply is a piece that is not said, listed as `UnreadKind::Malformed`. Test, which failed before: `an_occurrence_with_no_child_is_a_fault_of_its_table`.

## 5054305667 (composite/shape.rs)

Fixed in 6a08f8b6. Before a body's plan is made, each shell it lists that a plan has already is charged with all its faces, against the budget there is; past it the body is `UnreadKind::TooMany` and the shape not `whole`. The same holds for one body that lists one shell many times. The first plan of a shell is free, as the file has it. None of the 127 STEP files in the repository uses a shell twice, so none of them is charged for this. Test, both cases, which failed before: `the_faces_of_a_shared_shell_are_counted`. The import's own plan of a body, which is on `main` already, has no such limit and is not changed here.
