# Replies for #457

## 5054122223 (composite/graph.rs)

Fixed in e429122a. `PROPERTY_DEFINITION_REPRESENTATION` may name a `SHAPE_ASPECT` directly: its `definition` is a `represented_definition`, which has `shape_aspect`. `SHAPE_DEFINITION_REPRESENTATION` may not: the edition 4 schema narrows `definition` to `property_definition`. What such a record means is still clear, so both are read as the aspect's shape: it is in `Ply::shapes`, and its body is a layer's and no part's. The import still reports the invalid record as left out. Test, which failed before: `a_representation_given_to_an_aspect_is_its_shape`.

## 5054122226 (composite/shape.rs)

Fixed in e429122a. A related representation that is not in the file, or an entity that is no representation, is listed as `UnreadKind::Malformed`, and the shape's `whole` is false. What the shape has of its own is still read. Test, both cases, which failed before: `a_related_representation_that_is_none_is_said`.
