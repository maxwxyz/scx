scx-step: write drawn PMI: planes, callouts, placeholders and saved views

Part of #426 (the last of three)

Base: `claude/step-saved-views` (stacked on it). The branch also contains `claude/step-export-edition` (#422), which lands first.

## What changes

`WriteOptions::drawn` takes the drawn PMI of a part (`scx_step::write::drawn::Drawn`):

- annotation planes;
- callouts with polylines, arcs, composite curves, filled areas or triangles, their colour, width and font;
- presentation placeholders with leader lines;
- links from a callout to the part's PMI records, to faces, edges and vertices, or to the whole part;
- saved views with camera and section, and the default view.

It is an option, as the face names are, so `Part` does not change. With none given the file is the same to the byte.

Outside the writer: what a callout is drawn with is no longer listed among the part's meshes on import.

## Decisions

- **Refuse or leave out.** Every plane, callout and view is checked before the first is written. One that does not write refuses the file with its place and a typed cause. With `leaving_out_drawn` it is left out and listed in `Written::omitted`.
- **Editions.** Edition 1 stays the default. A placeholder needs edition 3 and a default view edition 2; in an earlier one they are refused. In edition 1 a view's name is on its camera, without a `MODEL_GEOMETRIC_VIEW`.
- **Schema rules go before the practice's examples** where they differ: the style of an annotation plane, no style on the mapped shape, a placeholder for a datum linked to the `DATUM`, and draughting model names unique in the file.
- **Each part has its own global draughting model.**
- **Stated figures:** numbers of annotations and views, those of each view by kind, and the scale. The camera's mapping is not stated, because the practice's text and the NIST files disagree on its direction.

## Limits

- A camera in the older AP203 setup is refused; it has no view distance to write.
- A drawing with triangles cannot have arcs.
- The name of a placeholder's PMI kind is written as given. The schema ties some names to record types; a "linear dimension" for a distance between two features is one it does not list.
- Hidden or restyled components of a view are read, not written.
- The curve lengths and centroids of single callouts are not stated.
- The text of #426 could not be read in the session that wrote this; please compare with the issue's list of checks before closing it.

## Checks

At `1a6a207eea52d802199599bbeb85533bc4d75ad0`:

- `cargo test -p scx-step --test write --test views` with the NIST PMI corpus: pass.
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo xtask lint`: clean.
- `cargo test -p scx-step --no-fail-fast` (whole crate, with the corpus): 894 passed, 0 failed, 11 ignored.

A plate with every form of drawn PMI reads back as given. A section written on a box keeps the half its normal points to, both ways round. 31 broken inputs each give their cause and place, and are left out one by one when asked. The drawn PMI of the 22 NIST files is written again and reads back with the same lengths, areas and places.
