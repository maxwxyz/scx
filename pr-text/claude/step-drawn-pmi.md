scx-step: read the PMI a file draws: callouts, planes, links and placeholders

Part of #426

Base: `main`. The branch contains `claude/pmi-model-crate` (#445) and `claude/step-tessellated-solids` (#419), which land first.

## What changes

`scx_step::callouts::read` gives the graphic presentation of AP203, AP214 and AP242 files, beside the semantic records of `scx_step::pmi`:

- each callout with what it is drawn with: polylines, circles, arcs, composite curves, filled areas, and tessellated line strips and triangles where their placement puts them;
- the annotation planes, and the callouts on each;
- the links to PMI records, shape aspects, properties and whole parts, by the file's entity ids, with the faces, edges and vertices of each linked aspect;
- the presentation placeholders, with the leader lines of AP242 edition 3.

It is not on the import's path; a caller asks for it. What is not read is listed with a typed cause.

Three changes outside the new module:

- The walk from a shape aspect to its items is a loop. It was recursive, so a file with a chain of 200,000 composite aspects overflowed the stack of `pmi::read` on `main`.
- `COMPLEX_TRIANGULATED_SURFACE_SET` is read as triangles.
- The search of a style list for a colour looks at 4,096 parameters at most, so a long shared style is not walked to its end for each item.

## Decisions

- Arcs stay arcs; nothing is approximated.
- In files with no `DRAUGHTING_CALLOUT` (AP203, AP214) an annotation occurrence that a draughting model or annotation plane shows stands for one; related occurrences of one name are one callout.
- A representation with no units draws nothing unless the caller assumes them.
- A line spacing that is not positive reads as none, and a leader line of one point is kept, because NIST files have both.
- The coordinates of a tessellated drawing are in the unit of the `TESSELLATED_SHAPE_REPRESENTATION` that lists it (recommended practice 4.1, 8.2), else the model's.
- Links and placeholders written as complex instances read as simple ones do.
- Points, triangles and linked items each have a budget for the whole read, and so have the entries of every list on the way (4,000,000), because many callouts may name one list. Each is asked before the list is walked.

## Limits

- Text given as characters, symbols and pictures is listed, not read.
- A link gives the record's entity id. `pmi::read` does not give ids with its records yet, so a caller cannot go from a link to a `Record` index.
- An aspect on a tessellated face is listed as `NotAnItem`.

## Checks of #426

| Case | Issue | Read | Test |
|---|---|---|---|
| `ctc_01`, `ftc_07`, `ftc_10` callouts | 23, 53, 91 | same | `every_nist_callout_plane_placeholder_and_link_is_read` |
| All 17 files, callouts | 840 | 840 | `the_ap242_files_add_up` |
| All 17 files, placeholders | 355, 116 with leader lines | same | same test |
| Planes; links without a placeholder | 693; 1,802 | same | same test |
| `ftc_08`, edition 1 | 0 callouts, no error | 0 `DRAUGHTING_CALLOUT`s; its 60 drawn annotations are read as callouts | same test |
| The 5 AP203 files | 21, 46, 29, 23, 22 | same | `every_nist_callout_...` |
| A callout naming a point outside the list | one entry, the others read | same | `a_callout_naming_a_point_outside_the_list_leaves_the_others` |

**`ftc_08`, edition 1:** the file has no `DRAUGHTING_CALLOUT`, which is the issue's 0. It has 60 `TESSELLATED_ANNOTATION_OCCURRENCE`s and states 60 annotations itself. The practice (8.1.1) lets the occurrence stand for the callout, and the AP203 files are counted that way too, so they are read. With them the sum is 900, SolidCraft's figure in the issue. If 0 is wanted here, this has to change.

The limits are the issue's: 1,000,000 points, 2,000,000 triangles, 10,000 callouts, nesting of 32.

## Checks

final: `3797f31b54371e11ce536686f5a3d0946a6cbd59`

At that commit:

- `cargo test -p scx-step --test callouts` with the NIST PMI corpus: pass.
- `cargo clippy -p scx-step --all-targets -- -D warnings`: clean.
- `cargo test -p scx-step --no-fail-fast` (whole crate, with the corpus): 884 passed, 0 failed, 11 ignored.

The corpus test reads all 22 NIST files with PMI: every callout, plane, placeholder, leader line and link, against the files' entity counts. The drawings match 223 stated segment counts, 290 stated lengths and 41 stated areas (within 2e-5), and 20 stated polyline lengths of `ctc_05`, ten of them less the filling of leader ends that its writer leaves out. Without `SCX_CORPUS_CACHE` these tests say so and pass.
