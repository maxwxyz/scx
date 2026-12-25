scx-step: read the PMI a file draws: callouts, planes, links and placeholders

Part of #426

Base: `main` at `3d2378fa`, with the PMI records as modules of `scx-step` (#445). **Needs #487** (`claude/step-tessellated-items`, still open): the branch contains it at `f543d422`, and with it #466 at `302c6d49`. Once #487 is on `main`, only this PR's own changes are left in the diff.

## What changes

`scx_step::callouts::read` gives the graphic presentation of AP203, AP214 and AP242 files, beside the semantic records of `scx_step::pmi`:

- each callout with what it is drawn with: polylines, circles, arcs, composite curves, filled areas, and tessellated line strips and triangles where their placement puts them;
- the annotation planes, and the callouts on each;
- the links to PMI records, shape aspects, properties and whole parts, by the file's entity ids, with the faces, edges and vertices of each linked aspect;
- the presentation placeholders, with the leader lines of AP242 edition 3.

And for whoever shows them:

- `Drawing::polylines` and `Drawing::areas`: every line, arcs too, as points, and every filled area as triangles, within a distance the caller chooses;
- `pmi::Read::records`: the part and the record that each entity a link can name was read as, from the ids `main` keeps (`PartPmi::ids`); once `on_bodies` has left some out, `PartOnBodies::ids` gives the places;
- `Read::paths` and `Read::components`: the way to a component of an assembly that a callout is about, and its instances in the product tree; `instances_of` for the uses of a callout's own part;
- `callouts::figures`: the lengths, areas, counts and centres a file states of each annotation, compared with what was read.

It is not on the import's path; a caller asks for it. What is not read is listed with a typed cause.

Changes outside the new module:

- The walk from a shape aspect to its items is a loop. It was recursive, so a file with a chain of 200,000 composite aspects overflowed the stack of `pmi::read` on `main`.
- The set a callout is drawn with is not listed as a mesh of the part.
- Tessellated items that are read as meshes, and what they hold, are not reported as unused content.
- An `INVISIBILITY` of a representation hides its items also where the representation is a complex instance or one with accuracy parameters. That of a draughting model does not: it is a view, and what it shows may be shown elsewhere.
- The search of a style list for a colour looks at 4,096 parameters at most, so a long shared style is not walked to its end for each item.

## Decisions

- Arcs stay arcs in what is read; `polylines` and `areas` divide them when asked. No point is added to an area's boundaries, so boundaries that cross are refused (`NotFlat::Crossing`) and not guessed.
- In files with no `DRAUGHTING_CALLOUT` (AP203, AP214) an annotation occurrence that a draughting model or annotation plane shows stands for one; related occurrences of one name are one callout.
- A representation with no units draws nothing unless the caller assumes them.
- A line spacing that is not positive reads as none, and a leader line of one point is kept, because NIST files have both.
- The coordinates of a tessellated drawing are in the unit of the `TESSELLATED_SHAPE_REPRESENTATION` that lists it (recommended practice 4.1, 8.2), else the model's.
- A callout belongs to the part its links lead to, else the one whose shape its models map, else the only part of its context.
- The import still reports drawn annotations as `ImportWarning::Unused`, as the tests on `main` expect: it does not take them itself, and a caller who does not ask for them should know. The text of the warning's documentation now names the reader. If you want them out of the report, that is one list in `unused/kinds.rs`.
- Links and placeholders written as complex instances read as simple ones do.
- Points, triangles and linked items each have a budget for the whole read, and so have the entries of every list on the way (4,000,000), because many callouts may name one list. Each is asked before the list is walked.

## Limits

- Text given as characters, symbols and pictures is listed, not read.
- A link to a record that `pmi::read` does not read finds none: 19 of the NIST files' 999 links to dimensions, tolerances, datums and targets.
- A file may state the area of the faces an annotation is about (`affected area`); that is not compared.
- An aspect on a tessellated face is listed as `NotAnItem`.
- `external::join` joins the bodies of external files, not their meshes (#487 beside #464); not changed here.
- No NIST file has a callout on a component; that test is an assembly written by this crate.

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

Of the 1,026 lengths, areas, counts and centres the NIST files state of their annotations all are what is read, but 20: the length and centre of ten callouts of `ctc_05`, whose writer leaves out the filling of leader ends. Test `the_figures_the_nist_files_state_of_their_callouts_are_what_is_read`.

**`ftc_08`, edition 1:** the file has no `DRAUGHTING_CALLOUT`, which is the issue's 0. It has 60 `TESSELLATED_ANNOTATION_OCCURRENCE`s and states 60 annotations itself. The practice (8.1.1) lets the occurrence stand for the callout, and the AP203 files are counted that way too, so they are read. With them the sum is 900, SolidCraft's figure in the issue. If 0 is wanted here, this has to change.

The limits are the issue's: 1,000,000 points, 2,000,000 triangles, 10,000 callouts, nesting of 32.

## Checks

final: `9b4002b0b22556ba92a54eebc9e67c04e430bdc0`

It contains `main` at `3d2378fa` and #487 at `f543d422`. At that commit:

- `cargo test -p scx-step --no-fail-fast` (the whole crate, with the NIST PMI corpus): 1298 passed, 0 failed, 9 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check` and `cargo xtask lint`: clean at `1f76c1f8`; after it only one line in the lock file of `scx-lab`.

The corpus test reads all 22 NIST files with PMI: every callout, plane, placeholder, leader line and link, against the files' entity counts. The drawings match 223 stated segment counts, 290 stated lengths and 41 stated areas (within 2e-5), and 20 stated polyline lengths of `ctc_05`, ten of them less the filling of leader ends that its writer leaves out. Without `SCX_CORPUS_CACHE` these tests say so and pass.

## Review

Numbers of the findings on #468, with those on #477 for the same point. Work is counted by what is taken from the budgets, not timed.

- 5051729717, 5051727860: fixed. Each occurrence's name is numbered once; relationships compare the numbers. Test `shared_text_is_not_copied_before_it_is_paid_for`.
- 5051727864: fixed. A part of a line takes two points. Test `a_part_of_a_line_takes_two_points`.
- 5051729724, 5051727868: fixed, with the reading of complex surface sets that #487 brings. Test `a_repositioned_surface_set_is_read_where_it_is_put`.
- 5051729729, 5051727875 and 5051729736, 5051727880: fixed. Usages and relationships, those of the datum too, are taken from the budget before they are walked. Test `an_aspect_pays_for_its_lists_before_they_are_walked`.
- 5051729739, 5051727887: fixed. The font is borrowed until it is paid for, and the colour's name is not looked at. Same test as the first.
- 5051729709, 5051727899: fixed. Test `an_invisible_representation_of_any_kind_hides_its_items`.
- 5051729713: fixed. Test `a_group_is_hidden_when_all_of_it_is`, with each of the two occurrences hidden alone.
- 5051729763: fixed. Test `what_a_callout_is_drawn_with_is_no_mesh`.
- 5051729767, 5051729771: fixed. Only a missing directory is no corpus, and the files are all 22 by name or none. Test `a_corpus_is_there_whole_or_not_at_all`.
- 5051729744, 5051729747, 5051729751, 5051729757, 5051729775: in #466; merged with its final head.
- Found beside them: annotation planes of a file with several data sections were not in id order. Test `planes_of_several_data_sections_are_in_id_order`.
- 5051810484 (on #478): fixed. A callout with no link is the part's whose shape its model maps; the view reader uses the same code. Tests `an_unlinked_callout_is_the_part_s_its_model_shows` and, in #478, `callouts_about_nothing_are_their_part_s`.
- 5052122281 (on #487), the same here: fixed. The set a callout is drawn with took the place of the items listed beside it and was then left out itself. Test `a_set_in_what_a_callout_is_drawn_with_is_a_mesh_where_it_is_listed`.
- 5051844689: fixed. Tessellated coordinates and their placements now ask a context for its length unit alone, as the meshes of a part do; curves still need the angle unit too. Test `a_tessellated_drawing_needs_no_angle_unit`.
