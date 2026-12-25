# Replies to the review of #462

## 5054114612 (`crates/scx-qif/src/write/geometry.rs`, endless face)

Confirmed and fixed in c3b25035. A face whose loops are holes alone is now refused with `Unwritable::Surface` on a plane, a cylinder or a cone, before any bounds are taken. The same happened on all three. Other surfaces that can be written have bounds of their own, so a torus with a hole in it is still written with `hasOuter="false"`.

`a_face_with_no_outer_bound_on_an_endless_surface_is_refused` tests each of the three, and that the same boundary run the other way is still written. It failed before the fix.

## 5054114619 (`crates/scx-qif/src/write/model.rs`, shell identifier)

Confirmed and fixed in c3b25035. Where the faces of a closed surface, each with its side, are all of one shell, that shell's number and identifier are now written. The document has one shell for such a surface and the kernel has two, one on each side. The one written is the lining of the space it encloses. An identifier on the outer side's shell, or on a shell the faces are only part of, stays in `unwritten` as before.

`a_closed_surface_has_its_shells_identifier` covers both sides. It failed before the fix.

## 5054364027 and 5054390221 (`crates/scx-qif/src/write.rs`, quadratic check)

Confirmed and fixed in 5ab6c562. After each body, only the numbers that body brought are checked, so every number is looked at once. `QifError::Body` still names the body's index.

`only_the_numbers_a_body_brought_are_looked_at` gives a model a bad number, then a good body, for each kind of element. It fails when the check starts at the beginning again.

## 5054390213 (`crates/scx-qif/src/error.rs`, line breaks in refused text)

Confirmed and fixed in 5ab6c562. `Uuid` and `Time` escape the text when they print it, and still hold it as it was given.

`an_error_prints_a_refused_text_on_one_line` uses line breaks, a control character and U+2028. It failed before the fix. Three errors of the reader in #472 had the same fault and are fixed there.

## 5054390218 (`crates/scx-qif/src/error.rs`, places of two errors)

Confirmed and fixed in 5ab6c562. `NoSuchEntity` and `TwoIdentifiers` now return the place in `at`.

`an_error_about_an_entity_has_its_place` covers both. It failed before the fix.
