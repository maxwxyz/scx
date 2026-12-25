scx-step: the number of triangles, area, centre and box of a part's meshes are compared and written as validation properties

Part of #428 (point 6).

Base: `claude/step-validation-items` (`7e16c175`, merged in), the third of the stack. It also needs the meshes of #419: `claude/step-tessellated-write` (`fccb36af`, merged in; it has #422's `claude/step-export-omitted` in it). Head: `claude/step-validation-meshes`.

final: `1574b890b8c57296441cfe04f4cf6bfc9e238a2f`

## What changes and why

scx reads and writes tessellated shapes since #419. A file can state how many triangles they have, their area, its centre and their box, so that a reader sees a triangle that got lost or a mesh in the wrong place. The CAx-IF practice for 3D tessellated geometry 1.1 (section 8) has a `tessellated validation property` for that. It is now read, compared and written.

**Reading.** `compare` answers for these values when the caller gives the meshes (`Found::meshes`): number of facets, area and centre; number of segments, length and centre of tessellated curves; centre of point sets; box. They are values of a part (`On::Part`) or of single items that a `SHAPE_ASPECT` names (`On::Aspect`). A part with triangles for which the file does not state number, area and centre gets `NotStated` for each: section 8.4 asks every file for them.

**Writing.** With `WriteOptions::validation` set (the default), the file states number, area, centre and box for each part that has meshes, and `Written::mesh_validation` gives them. `ItemValidation::meshes` asks for the values of each single mesh too. It is off by default.

The new code is in two modules of its own, `src/validation/meshes.rs` and `src/write/validation/meshes.rs`. `write.rs` calls the second in one place.

## Decisions

- Limits: 0.1 % for area and length and, of the size, for a centre and a box corner. That is the practice's outer bound (section 8.6). A point may be 0.0001 mm off besides, for the digits a file writes. Numbers must be the same. The caller can set tighter ones (`Limits::mesh`, `Limits::mesh_point`), 0.01 % for example.
- A triangle without area and a segment without length count. They are in the file, so a reader that drops them has lost something.
- A part's values are taken from its main shape. If only one alternative shape has meshes, from that. If several have some and the main shape none, the values are `NotChecked` (`Why::Alternatives`), since the file does not say which it means.
- A mesh used by a mapped item is measured where the part has it.
- Values of meshes on an occurrence are `NotChecked`: the practice has them for parts and items.
- These values ask for no edition of their own. Every entity and type the writer of this stack uses for validation properties is in the long forms of all four editions of AP242 with the same attributes, and so are the selects that let them stand where they do. The schemas' rules were not evaluated.
- `plan` lists the values that cannot be measured as the write does, since both go through the same code.

- The review findings on the first pull requests of the stack are fixed there and merged in. For the values here that means: a count in a complex instance is read, a limit below 0 matches nothing, and a mesh that did not come in keeps the total of an aspect or a part from being checked.

## Limits

- Whether the meshes agree with the exact bodies beside them is not checked, only whether they agree with the numbers.
- One of the NIST files has such values (FTC 08 in its tessellated edition). All others are files the tests write.

## Checks

On `1574b890`:

- `cargo xtask lint` and `cargo metadata --locked`: passed.
- Whole tests of `scx-step` with the 33 NIST PMI files: 1029 passed, 0 failed, 11 ignored (those the crate marks so), in 47 test programs. The crate has no doc tests.
- Whole tests of `scx-p21`: 121 passed, 0 failed. `scx-mass` is the same as on `cbf086bc`, where its whole tests passed (214).
- The ten values the NIST file FTC 08 states of its meshes match: 3388 facets and 191437.91216 mm² of the solid, 2 facets and 3406.445 mm² of the shell, the centres, and the part's box.

A newer head of #419, `claude/step-tessellated-write` at `be329e81`, merges without a conflict. In a trial merge that was not pushed (`e851a9a7` of the next pull request with it and `5b6ab1c2` of #420), `validation_meshes`, `tessellated`, `write` and the other validation tests passed. It is not taken over here because two of its own test files fail Clippy at that head (`tests/tessellated/solids.rs:447`, `tests/tessellated/units.rs:232`).
