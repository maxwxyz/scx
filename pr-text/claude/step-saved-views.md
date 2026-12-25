scx-step: read the saved views of a file: cameras, sections and what they show

Part of #426

Base: `claude/step-drawn-pmi` (#468, stacked on it), which needs #487.

## What changes

`scx_step::views::read` gives the saved views of a STEP file on the callouts of the base branch:

- each view with its name, its camera, whether it is the default one, and what its section leaves of the model;
- each draughting model with the callouts and representations it shows and the components it hides or restyles;
- `Views::shown`: the bodies and meshes each model shows, as places in the product tree and among the built bodies, without what the view hides on its way through an assembly;
- `Views::unshown`: the callouts no view has.

`scx_step::views::counts` compares what a file states of its views (numbers of views and annotations, scale, camera mapping) with what was read, as `scx_step::pmi::counts` does for the semantic records.

## Decisions

- **Which side of a section stays:** the side the plane's normal points to (recommended practice 4.1, 9.4.3). Unions, intersections and nests of them are kept as the file has them; `View::keeps` answers for a point.
- **Two camera setups.** AP242 files put the eye at the origin of the view reference system and look along +z. The AP203 files give no view plane distance and have z point to the viewer, as ISO 10303-46 has it. `Camera::looks`, `up` and `right` answer for both.
- **Names** are the `MODEL_GEOMETRIC_VIEW`'s, else the camera's. `Views::unique_names` follows the practice's import rule for names that repeat.
- **Camera mapping:** the practice's text maps points into the view reference system; the 33 mappings the NIST files state go out of it. The check accepts both.
- What many models or properties may share (an override's path and styles, a camera's name, a list of figures) is counted against a budget each time.
- **What a view shows:** what the representations it maps list. Where a part's own shape is mapped and lists no body, as in most NIST files, all of the part's; where it is an assembly's, all of its components (9.4.2.3). A model that maps nothing, as the views of the AP203 files, says nothing and is not in the answer.
- The import still reports saved views as `ImportWarning::Unused`, as the tests on `main` expect: it does not take them itself, and a caller who does not ask for them should know. The text of the warning's documentation now names the reader. If you want them out of the report, that is one list in `unused/kinds.rs`.
- A section that does not read leaves the view without one and is listed.

## Limits

- A part used several times is shown in its first use, and alternative shapes only as meshes.
- A camera is not checked against the rule that every plane of a section is perpendicular to another.
- Only `CAMERA_MODEL_D3` and its subtypes are read; others are listed.

## Checks of #426

| Case | Issue | Read | Test |
|---|---|---|---|
| `ctc_01`, `ftc_07`, `ftc_10`, `ftc_08` edition 1, views | 1, 16, 18, 4 | same | `every_nist_view_is_read_with_its_callouts` |
| `ftc_11`, `MBD_B` | parallel, at (132.4766, 3.7756, -5.8157), along -x, 66.0603 x 66.0603 mm, plane x = 0 | same; x > 0 stays | `the_one_section_view_and_the_number_of_views` |
| All 17 files, views | 131 | **132** | same test |
| The 5 AP203 files, views | 8 | 8 | same test |
| Bodies the 140 views show | not given | one body in 103, one mesh in 4 (`ftc_08` edition 1), nothing in 23 (`ftc_09`: they map the shape of an empty product), not said in 10 (AP203 and `ctc_05`) | `the_views_of_the_nist_files_show_one_body` |
| Box from x = -10 to 10, cut at x = 0, normal +x | 50 % of the volume, x > 0 | same, from x = 0 to 10 | `a_box_cut_at_nought_keeps_the_half_with_positive_x` |

**131 or 132 views:** the files have 131 `CAMERA_MODEL_D3`s and one `CAMERA_MODEL_D3_MULTI_CLIPPING`, counted in their text. The one is `MBD_B` of `ftc_11`, the section view the issue checks. So 132 is right, and the issue's sum leaves that view out.

## Checks

final: `6538a6d15d8c49dd9a12cdbe30cd68dc0db816fc`

It contains `main` at `3d2378fa` and #487 at `f543d422`. At that commit:

- `cargo test -p scx-step --no-fail-fast` (the whole crate, with the NIST PMI corpus): 1317 passed, 0 failed, 9 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check` and `cargo xtask lint`: clean at `cb8aa116`; after it only a doc comment and one line in the lock file of `scx-lab`.

The half box: a 10 x 20 x 30 box written by scx, with a section at x = 4, is cut in two; the half the view keeps has volume 3600 with the normal along x, and 2400 with it turned round.

The corpus test reads the views of all 22 NIST files with PMI and the callouts of each. 141 stated counts, 39 scales and 33 camera mappings are what is read, except where the file is off: `ctc_05` states 10 views and has 2, `stc_09` 13 and has 5; `ftc_07` and `stc_06` state twice the scale the practice defines. Without `SCX_CORPUS_CACHE` these tests say so and pass.

## Review

- 5051727905: fixed. Callouts without a name count each. Test `callouts_without_a_name_are_counted_each`.
- 5051727908: fixed. The camera's name is borrowed until it is paid for. `what_many_models_share_stops_at_the_budget` counts the names given; that nothing is copied before is in the types, not tested.
- 5051727910: fixed. Test `models_of_several_data_sections_are_found`.
- 5051727915: fixed. The test passes over a missing corpus only; #468's file list fails on part of one.
- 5051727860, 5051727864, 5051727868, 5051727875, 5051727880, 5051727887, 5051727899: fixed in #468 and merged here; see its text.
- 5051727891, 5051727894: in #466 and #487; merged with their final heads.
- 5051844689 (on #468): fixed there and merged here. Cameras and the stated camera points had the same fault and need no angle unit now either. Test `a_view_needs_no_angle_unit`.
