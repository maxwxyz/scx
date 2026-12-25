scx-step: a STEP file whose faces share edge loops no longer takes memory and time for faces times edges

Base: `main` at f61b022f77. No prerequisite. Independent of `claude/p21-instance-index`.

## The problem

Before it builds a body, the import looks for faces too narrow to be faces (slivers, lenses and walls with no width) and leaves them out. For this it copied the list of edges of every face.

- **Memory.** Many faces may name one `EDGE_LOOP`, one face may name one bound many times, and a shell may list one face many times, each in a few bytes. The copies then grow with faces times edges. A file of 1 MB with 4,000 faces on one loop of 4,000 edges held 16 million uses of an edge, three times over in turn.
- **Time.** Each sliver found was checked against every edge and every loop of the body, and each pair of its edges was searched for in every face. A body with twice the slivers took four times as long, and this needs no shared loop.

## What changes

- **Every face and every loop is held once**, and the body's list of faces refers to them. What is held now follows the size of the file. The three searches share one reading.
- **The face across an edge** comes from one sorted list of all uses, not from a walk over all faces.
- **A sliver is checked against the edges at its own corners.** What the slivers left out so far leave of the body is kept up to date, not worked out again for each.
- **A loop that bounds several faces** is passed over by the search for slivers and lenses: their edges have to part this face from two different others, and those of a shared loop never do. In the search for walls it is read once, and the result holds for each of its faces.
- **`body_edges` and `face_loops`** in `build.rs` walked the same shared loops again for each face; they walk each once.

What is read, left out and noted stays the same.

## Measured

Development profile, after at 128b9ad5da (a later commit rewrote one helper with the same answers), one run each, the whole import in a process of its own: wall time and peak memory. The shared loop lies on a surface the reader does not know, so only the code changed here is measured.

| File | Before | After |
|---|---|---|
| 1,000 faces on one loop of 1,000 edges | 0.77 s, 24 MB | 0.01 s, 9 MB |
| 2,000 on 2,000 (0.47 MB) | 3.14 s, 73 MB | 0.02 s, 11 MB |
| 4,000 on 4,000 (0.97 MB) | 12.95 s, 266 MB | 0.02 s, 16 MB |
| one face with 4,000 bounds on a loop of 4,000 | 9.33 s, 263 MB | 0.02 s, 13 MB |
| 500 real slivers between panels, no shared loop | 0.37 s, 24 MB | 0.06 s, 24 MB |
| 1,000 | 1.61 s, 35 MB | 0.13 s, 35 MB |
| 2,000 | 6.00 s, 55 MB | 0.24 s, 55 MB |

The tests count and use no clock: 500 faces on one loop of 500 edges hold 1,000 uses where they held 250,000, and each sliver left out asks four edges, however many there are.

## Limits

- **The step after this one still grows with faces times edges** where the shared loop is on a readable surface: the build makes each face on the loop before it refuses the body, as its edges have more than two faces. Measured with 1,000 faces on a loop of 1,000 edges in a plane (0.24 MB of text): 25.7 s and 710 MB before, 25.6 s and 710 MB after. With 1,500 on 1,500 it is 1,684 MB after. That is about 750 bytes for each use of an edge, so by calculation, not measured, a file of 1 MB with 4,000 on 4,000 would need some 12 GB. This is not changed here; `claude/step-face-build-memory` refuses such a body before it is built. With that branch in as well, the files of the first four rows above are refused before this search starts, and this change is for bodies with many slivers and for loops shared within that limit.
- Where a loop with closed edges bounds several faces, the search spends less of the work budget than before, since it reads the loop once or not at all. A body that ran out of budget at just that point could now be built. Among 2,393 altered files (see Checks), 212 were charged less, by 8 to 84 units of 22,000 (the median), none more, and every one gave the same result.
- Two vertices are made one by a walk over all vertices joined so far (`Joins::join` in `build.rs`). This is not changed here.

## Checks

Run at 4b1d97241627885fe90e203b908edf226a5b4def:

- `cargo nextest run` over `scx-p21`, `scx-step`, `scx-rig`, `scx-iges`, `scx-cadir` and the test files of `scx-difftest` that reach the changed crates (`t_p21`, `t_step_replay`, `t_cadir_replay`, `t_sc_calls`): 1,258 passed, 0 failed; 1,039 of them are those of `scx-p21` and `scx-step`. `scx-difftest` was read against the records in the repository, without a solidcore checkout.
- The whole of `scx-difftest`, on a local merge of this branch and `claude/p21-instance-index` (not pushed): 863 of 865 tests passed. The other two, `t_booleans::form_twin_booleans` and `t_fillets::form_twin_fillets`, did not finish: the first ran out of memory on a machine of 16 GB, and the second was stopped to keep the rest from the same. CI leaves both out of its `difftest` job.
- Four of the tests are new: a loop is held once however many faces it bounds (counted), a sliver asks only the edges at its corners (counted), and over 3,000 seeded sheets each the new reading of the faces, and what is left after a collapse, answer as a walk over the whole body does.
- `cargo xtask lint` (format, clippy with `-D warnings`, layers, headers): passed.
- By hand, outside the tests: the import before and after over 3,446 files, comparing the bodies, the notes and the work charged. 127 STEP files of the repository, 926 files the tests of `tp_step` write (17 of them with faces left out) and 2,393 made from those by listing faces, bounds, loops, edges or vertices again or in another's place. Every result and every note is the same; the work is the same but for the 212 files named under Limits.

final: 4b1d97241627885fe90e203b908edf226a5b4def
