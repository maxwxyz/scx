# Edge cases for scx

Small bodies built through scx's public API and compared with results that were worked out without scx. This page says what is here, in which order the issue texts matter, and why each of them is new.

- Tested commit: `27c3cbc4105f4d35e2866502f93cf80ac48e3be8` of tangency-labs/scx (main).
- Checked again at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (newer main, 26 December 2026), see the last column below.
- Issue #610 on pull request #620 at `575ae0f6d6394a0c936f474d3db373ae977e8e74`.

## Files

| File | What it is |
|---|---|
| `issue-*.md` | one finished text per cause; the first line is the title |
| [umbrella.md](umbrella.md) | text for the collecting issue, with `#{name}` where the numbers go |
| [comment-610.md](comment-610.md) | the cases for issue #610, mainly without a plate; it has one placeholder, `#{check-thin-gaps}` |
| [known-cases.md](known-cases.md) | existing issues run again with their own numbers |
| [matrix.tsv](matrix.tsv) | every case with input, expected, actual, verdict and time |
| `results/` | the same per area; `*-sample.tsv` are runs with sampled proofs |
| `src/` | the programs |
| `images/` | the sketches (SVG and PNG) and `draw.py`, which draws them from the numbers |

The texts link the PNG files on this branch. If the branch is deleted, the pictures in the issues are gone, so upload them with the issues or keep the branch.

## Issues in order of importance

| | Text | Kind | Similar issues | Why it is not a duplicate | Newer main |
|---|---|---|---|---|---|
| 1 | [Rounding or chamfering the whole top of a lens-shaped body by half its thickness gives a broken solid instead of an error](issue-lens-top-round.md) | wrong body, no error | #319, #38, #86 | they are about a sharp tip or a narrow neighbour; here the rounded face itself vanishes in its middle and a broken body comes back | the same, 7 of 7 cases |
| 2 | [Lofting between two circles gives a twisted, too small body when the circles start at different angles](issue-loft-circle-start.md) | wrong body, no error, check clean | none | the start point of a circle is mentioned in no loft issue; the fix exists for holes in `loft_capped` only | the same, 15 of 15 cases |
| 3 | [Sweeping a round bar along a path that crosses itself gives a solid whose arms run through each other, without an error](issue-sweep-crosses-itself.md) | wrong body, no error | #60, #66 | they concern legs that share a wall and overlaps on smooth paths; here straight legs with corners run through each other | the same, 3 of 3 cases |
| 4 | [Lofting between two equal squares whose planes cut through each other gives a solid that runs through itself, without an error](issue-loft-planes-cross.md) | wrong body, no error | #75 | #75 builds; here the end faces cross exactly from edge to edge and the test for it misses them | the same, 5 of 5 cases |
| 5 | [Joining or cutting two equal blocks fails when one is tilted by a tiny angle about their shared edge](issue-hinged-blocks.md) | internal error on two plain blocks | #290, #297, #399, #70, #309 | none has two flush end walls; whether #309 has the same cause is open | the same, 15 of 15 cases |
| 6 | [Two crossing round bars, turned and 100 m from the origin, give a failed check or an internal error](issue-far-crossing-bars.md) | broken body or internal error | #50 | #50 is a ball and a cylinder along the axes | the same, 6 of 6 cases |
| 7 | [Rounding the feet of two posts fails when the two rounds just touch and both posts have their seam there](issue-touching-foot-rounds.md) | refused or internal error, depends on the seam | #41, #275 | #41 is about rounds that cross; the contact itself builds unless both seams lie in it | the same, 3 of 3 cases |
| 8 | [Rounding a tube's end fully works only if the inner and the outer wall have their seams at the same angle](issue-tube-end-seams.md) | refused, depends on the seam | #275, #312, #331, #408 | other shapes and other places in the code; none is about a ring of no width | the same, 6 of 6 cases |
| 9 | [Rounding the foot of a post fails when the round reaches a few thousandths past the plate's side, depending on the post's seam](issue-foot-round-past-side.md) | refused or internal error, depends on the seam | #275, #319, #38 | #275 is a chamfer of the plate beside a post; the others are about a sharp tip; none has a round that is cut off at a side by a tiny amount | the same, 18 of 18 cases |
| 10 | [No display mesh when a round's outline touches the middle of an edge exactly at its own start point](issue-mesh-touch-on-edge.md) | body right, no mesh | none | no issue about meshing a loop that touches an edge | the same, 10 of 10 cases |
| 11 | [No display mesh for a ball that rests on a plate, depending on how the ball is turned](issue-mesh-ball-resting.md) | body right, no mesh | none | no issue about meshing a face with a touching point | the same, 21 of 21 cases |
| 12 | [Drafting one side of a block is refused when an upright edge next to it is rounded](issue-draft-beside-round.md) | refused, though solvable; an everyday step | #97, #96 | #97 drafts the walls together with their rounds, #96 a side that already leans; none drafts one side and leaves the round beside it | the same, 11 of 11 cases |
| 13 | [Ball and cylinder that touch from inside: the common part builds along the axes but is refused once the pair is turned](issue-viviani-turned.md) | refused, though solvable | #50 | #50 builds; it has the pair along the axes only | the same, 11 of 11 cases |
| 14 | [The full check cannot decide thin gaps and thin webs far above the resolution, and takes up to 40 s to say so](issue-check-thin-gaps.md) | body right, check undecided, up to 40 s | #521, #270 | #521 is about the distance query `contact` of a tilted pin, #270 about the speed of an intersection; here it is the full check of a finished body | the same, 14 of 14 cases |
| 15 | [Growing a plate until its round hole closes is refused, while the same works for a slot](issue-offset-closes-hole.md) | refused, though solvable | #318, #11 | #318 is an inside round that vanishes and builds; here it is a whole hole | the same, 4 of 4 cases |
| 16 | [Drafting a round post until its walls meet in a point is refused, while a square block becomes a pyramid](issue-draft-to-a-point.md) | refused, though solvable | #291, #93 | other shapes; no issue has a draft that ends in a point | the same, 10 of 10 cases |
| 17 | [The display mesh of a thin ring gets a million triangles and takes seconds, while a thin pin gets twelve](issue-mesh-thin-ring.md) | slow, a million triangles | none | no issue about the number of triangles | the same, 2 of 2 cases |
| 18 | [Rounding the rim of a half ball with half its radius is refused, although a whole ball is the answer](issue-half-ball-full-round.md) | refused, though solvable | #610 | #610 meets the same limit between two walls, but there the refusal is planned | the same, 6 of 6 cases |
| 19 | [Rounding both rims of an off-centre hole near the wall is refused as soon as the two rounds overlap](issue-crescent-rounds.md) | refused, though solvable | #41, #38 | #41 needs the same trimming between two foot rounds; if both are solved together, this one can be closed with it | the same, 2 of 2 cases |
| 20 | [Rounding a post's rim with the post's own radius fails when the post is turned and far from the origin](issue-far-full-round-post.md) | refused, though solvable | none | no issue about a full round far from the origin | the same, 5 of 5 cases |
| 21 | [Bodies with a tangent contact lose their proof, and sometimes their mesh, when they stand 10 m or more from the origin](issue-far-volume-sign.md) | body right, proof or mesh fails | #50 | #50 asks for the body; this is about the proof after it | the same, 10 of 10 cases |
| 22 | [Intersecting a large ball with a large cylinder that touches it from inside takes 15 s, small ones take a fraction of a second](issue-large-crossing-slow.md) | slow, 15 s at 100 m | #50, #270 | other sizes and another reason | the same, 15.7 s |
| 23 | [The full check cannot decide a cone that lies on a flat face along one line of its side](issue-check-cone-on-face.md) | body right, check undecided | none | no issue about this contact | the same, 4 of 4 cases |

Order: first bodies that are wrong without an error, then broken bodies and internal errors on everyday shapes, then results that depend on the seam, then missing meshes, then refusals and slowness. The search for duplicates covered all 223 issues that were open or closed on 26 December 2026.

Two texts can be merged with others if the maintainers prefer: `crescent-rounds` with #41, and `far-volume-sign` holds three effects of one contact that may turn out to have different causes.

## Results

| Area | Cases | right | refused, rightly | refused, though solvable | wrong result | right, but no mesh | right, but check undecided | too slow | gap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Round between two faces (issue 610) | 78 | 9 |  | 1 |  |  |  |  | 68 |
| Rounds and chamfers of edges | 361 | 285 | 23 | 35 | 6 | 10 | 2 |  |  |
| Boolean operations | 671 | 635 |  | 15 |  | 3 | 18 |  |  |
| Shell, offset, draft | 256 | 207 | 23 | 25 |  |  |  | 1 |  |
| Extrude, revolve, sweep, loft | 274 | 217 | 34 | 3 | 20 |  |  |  |  |
| Turned, mirrored, far, small, large | 477 | 427 |  | 20 | 2 | 19 | 9 |  |  |
| Known issues run again | 31 | 24 | 1 | 3 | 3 |  |  |  |  |
| **All** | **2148** | **1804** | **81** | **102** | **31** | **32** | **29** | **1** | **68** |
| Round between two faces, on pull request #620 | 78 | 38 | 26 | 13 |  |  | 1 |  |  |

Time limit 120 s for each case with all its checks, each in its own process. `seconds` is the time of the operation alone; a check or a mesh that took more than 5 s is named in the note. `matrix.tsv` has one more column, `tree`, which names the source tree.

| Verdict | Meaning |
|---|---|
| right | the expected solid within the stated tolerance, closed, clean in the full check, with a mesh; or a refusal where the case allows both |
| refused, rightly | there is no such solid, and scx says so |
| refused, though solvable | there is a solid, and scx refuses it or ends with an internal error |
| wrong result | wrong volume, or a body that the full check rejects |
| right, but no mesh | the body is right, `tessellate` fails |
| right, but check undecided | the body is right, the full check or the contract cannot prove it |
| too slow | stopped after 120 s |
| gap | scx has no function for it at this commit |

No case ended in a panic or gave an open body.

With sampled proofs (`Proofs::Sample`) all 2039 cases of areas 2 to 6 were run once more. 22 verdicts differ: all 18 foot rounds that fail with exact proofs because they reach a tiny bit past a side are built (`a2-foot-past-side`, `a2-foot-at-side-past`), and the rounds between two equal crossing bars are right, but the full check cannot decide them (`a2-tee-equal`, four seams).

## Run it

This folder is a workspace of its own and changes nothing in the rest of the repository.

```bash
cd edge-cases
```

```bash
cargo run --release --bin a2_edges -- -j 2
```

- `--only TEXT` runs the cases whose id contains the text, `--one ID` a single one, `--list` lists them.
- A run without a filter writes `results/<area>.tsv`.
- `EDGE_CASES_PROOFS=sample` runs with sampled proofs.
- `a1_between` needs `--features between` on a tree with pull request #620.
- `measure` times the operation, the check and the mesh of single shapes.

## Limits of this work

- Expected values are independent of scx. Where a value is numeric, its error is in `matrix.tsv` after `+-`.
- Causes are read from the source, some of them confirmed with extra output. Each text says where a cause is a guess.
- Splines, helices, sheets and assemblies are not covered. Variable radii are covered only where they run to zero.
- A round pipe along a closed path in space is refused by `scx_make::sweep` as `ClosedTurned`. That is documented, and `scx_paths::sweep_point_path` builds it (258.114449830 against 258.114402242), so it has no issue.
- Findings without a text of their own: two hole mouths whose rounds are 0.00002 apart are right, but the full check cannot decide them (`a2-mouths-meet-2+2e-5`, one case). The full check also takes 5 to 21 s on some ordinary bodies that it then finds clean, such as rounds between two equal crossing bars (10 s), a cube joined to a ball that touches all its edges (8 to 10 s) and the pins of #100 (7 to 18 s). The notes in `matrix.tsv` name them.
- No test of the repository itself was run.
