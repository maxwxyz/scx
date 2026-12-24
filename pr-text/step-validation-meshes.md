scx-step: the number of triangles, area, centre and box of a part's meshes are compared and written as validation properties

Part of #428 (point 6).

Base: `claude/step-validation-items` (`1dd76877`, merged in), the third of the stack. It also needs the meshes of #419: `claude/step-tessellated-write` (`f0af4b14`, merged in). Head: `claude/step-validation-meshes`, `02e8a7fd`.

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

## Limits

- Whether the meshes agree with the exact bodies beside them is not checked, only whether they agree with the numbers.
- One of the NIST files has such values (FTC 08 in its tessellated edition). All others are files the tests write.

## Checks

On `02e8a7fd`:

- `cargo xtask lint`, `cargo metadata --locked` and the whole tests of `scx-step` with the NIST files: still to run.

On `1689c4fe`, before the last merge of `claude/step-tessellated-write`:

- `cargo clippy -p scx-step --all-targets -- -D warnings`: passed.
- `validation_meshes` 15, `validation_items` 16, `validation_assembly` 16, `validation_outcomes` 19, `validation` 9 passed, 0 failed (without the NIST files).

On `6c132843`: `validation_meshes` with the NIST files, 15 passed. The ten values FTC 08 states of its meshes match: 3388 facets and 191437.91216 mm² of the solid, 2 facets and 3406.445 mm² of the shell, the centres, and the part's box.
