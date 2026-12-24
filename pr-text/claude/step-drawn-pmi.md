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

Two changes outside the new module:

- The walk from a shape aspect to its items is a loop. It was recursive, so a file with a chain of 200,000 composite aspects overflowed the stack of `pmi::read` on `main`.
- `COMPLEX_TRIANGULATED_SURFACE_SET` is read as triangles.

## Decisions

- Arcs stay arcs; nothing is approximated.
- In files with no `DRAUGHTING_CALLOUT` (AP203, AP214) an annotation occurrence that a draughting model or annotation plane shows stands for one; related occurrences of one name are one callout.
- A representation with no units draws nothing unless the caller assumes them.
- A line spacing that is not positive reads as none, and a leader line of one point is kept, because NIST files have both.
- Points, triangles and linked items each have a budget for the whole read, asked before memory is taken.

## Limits

- Text given as characters, symbols and pictures is listed, not read.
- A link gives the record's entity id. `pmi::read` does not give ids with its records yet, so a caller cannot go from a link to a `Record` index.
- An aspect on a tessellated face is listed as `NotAnItem`.
- The text of #426 could not be read in the session that wrote this (no API access to this repository). The scope follows the task description derived from it; please compare with the issue's list of checks.

## Checks

At `18c04b092c54278857fabb14c2ee4da6f1170cbc`:

- `cargo test -p scx-step --test callouts --test tessellated` with the NIST PMI corpus: pass.
- `cargo clippy -p scx-step --all-targets -- -D warnings`: clean.
- `cargo test -p scx-step --no-fail-fast` (whole crate, with the corpus): 876 passed, 0 failed, 11 ignored.

The corpus test reads all 22 NIST files with PMI: every callout, plane, placeholder, leader line and link, against the files' entity counts. The drawings match 223 stated segment counts, 290 stated lengths and 41 stated areas (within 2e-5), and 20 stated polyline lengths of `ctc_05`, ten of them less the filling of leader ends that its writer leaves out. Without `SCX_CORPUS_CACHE` these tests say so and pass.
