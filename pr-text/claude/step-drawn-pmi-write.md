scx-step: write drawn PMI: planes, callouts, placeholders and saved views

Closes #426 together with #468 and #477

Base: `claude/step-saved-views` (stacked on it). The branch also contains `claude/step-export-omitted` (#446, with #439), which lands first.

## What changes

`WriteOptions::drawn` takes the drawn PMI of a part (`scx_step::write::drawn::Drawn`):

- annotation planes;
- callouts with polylines, arcs, composite curves, filled areas or triangles, their colour, width and font;
- presentation placeholders with leader lines;
- links from a callout to the part's PMI records, to faces, edges and vertices, or to the whole part;
- saved views with camera and section, and the default view.

It is an option, as the face names are, so `Part` does not change. With none given the file is the same to the byte.

Outside the writer: `Element` has a variant for drawn PMI, and `Pmi::counts` in `scx-pmi-model` shares its sum with the count of the records that are held.

## Decisions

- **Left out and listed, or refused,** as `WriteOptions::unwritable` (#446) says for the records too. Every piece is checked before the first instance. What does not write is in `Written::omitted` with its place and a typed cause; `refusing_unwritable()` refuses the file instead. `plan` gives the same list without a file.
- **What goes with what.** The callouts on a plane left out go with it. A placeholder goes alone where its callout is also drawn, and so does the mark of a default view. A placeholder for a PMI record that is left out goes too. A drawn callout stays when its record is left out; only the link goes, and is listed (`Omitted::DrawnLink`).
- **Editions.** The file takes the lowest edition that holds its pieces: a placeholder asks for edition 3, a default view for edition 2. A lower edition named by the caller leaves them out or refuses. `MODEL_GEOMETRIC_VIEW` alone asks for no edition: in edition 1 a view's name is on its camera.
- **Schema rules go before the practice's examples** where they differ: the style of an annotation plane, no style on the mapped shape, a placeholder for a datum linked to the `DATUM`, and draughting model names unique in the file.
- **Each part has its own global draughting model.**
- **Stated figures:** numbers of annotations and views, those of each view by kind, and the scale. The camera's mapping is not stated, because the practice's text and the NIST files disagree on its direction.

## Limits

- A view with a camera in the older AP203 setup is left out or refused; it has no view distance to write.
- A section nested deeper than 31 is left out with its view, as the reader does not follow it.
- A drawing with triangles cannot have arcs.
- An arc of less than 1e-12 radians is no stroke: the file gives an arc by its ends, which are then one.
- The name of a placeholder's PMI kind is written as given. The schema ties some names to record types; a "linear dimension" for a distance between two features is one it does not list.
- Hidden or restyled components of a view are read, not written.
- The curve lengths and centroids of single callouts are compared when read (#468), and not stated when written.
- A callout is written about items of its own part, not about a component of an assembly.

## Checks of #426

| Case | Issue | Result | Test |
|---|---|---|---|
| One square of 10 mm as a callout, linked to a hole, in two views | written, read back with the same 4 corners, the link and both views | same | `a_square_about_a_hole_in_two_views_reads_back` |

The other rows of the issue's table are in the two PRs below this one. All of them pass, with two notes: the 17 files have 132 views, not 131, and `ftc_08` in edition 1 has no `DRAUGHTING_CALLOUT` but 60 annotations that are read.

## Checks

final: `d72d8604f2027347bc1fdb2a084828f1afb33ab8`

It contains #466 at `302c6d49` and #487 at `f543d422`. At that commit:

- `cargo test -p scx-step -p scx-pmi-model --no-fail-fast` (both crates whole, with the NIST PMI corpus): 1033 passed, 0 failed, 11 ignored.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo xtask lint`: clean.

A plate with every form of drawn PMI reads back as given, and each callout finds the records it was written with, also after being written once more from what was read (`callouts_keep_their_records_from_file_to_file`). A section written on a box keeps the half its normal points to, both ways round. 32 broken inputs each give their cause and place: listed and left out by default, refused when asked. A file in a lower edition is the same to the byte as one written without the pieces that edition does not hold. The drawn PMI of the 22 NIST files is written again and reads back with the same lengths, areas and places.

## Review

- 5051810478: fixed. A whole turn is always written as a circle, its axes turned to where the arc starts. Test `arcs_keep_their_turn_wherever_they_start`: eight starts with six sweeps, alone and between two lines.
- 5051810484: fixed in #468 and merged here. Test `callouts_about_nothing_are_their_part_s`.
- 5051810488: fixed in #468 and merged here (5051727875 there).
- 5051844689 (on #468): fixed in #468 and merged here.
