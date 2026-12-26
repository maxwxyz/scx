Edge cases found by building small bodies with known results

This issue collects faults that showed up when small bodies were built through scx's public API and compared with results worked out without scx. Each fault has an issue of its own with the smallest example, the expected number and where it comes from, the place in the source and steps for a fix.

## How it was tested

- scx at `27c3cbc4105f4d35e2866502f93cf80ac48e3be8`, release build, each case in its own process with a limit of 120 s, exact proofs (`Proofs::Prove`).
- Expected volumes come from formulas, or from numeric integration with a stated error. None comes from scx.
- Each result was also put through the full check, the result contract and the display mesh.
- The programs, all numbers and the results are in [`edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases) on the branch `claude/kernel-edge-cases` of the fork.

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

"Gap" means that scx has no function for the case yet. All of them belong to #610.

## Faults

The four rows with "wrong body, no error" come first in importance: the caller gets a solid and does not learn that it is wrong.

| Area | Issue | What is wrong | Kind |
|---|---|---|---|
| Rounds | #{lens-top-round} | Rounding or chamfering the whole top of a lens-shaped body by half its thickness gives a broken solid instead of an error | wrong body, no error |
|  | #{touching-foot-rounds} | Rounding the feet of two posts fails when the two rounds just touch and both posts have their seam there | refused or internal error, depends on the seam |
|  | #{tube-end-seams} | Rounding a tube's end fully works only if the inner and the outer wall have their seams at the same angle | refused, depends on the seam |
|  | #{foot-round-past-side} | Rounding the foot of a post fails when the round reaches a few thousandths past the plate's side, depending on the post's seam | refused or internal error, depends on the seam |
|  | #{half-ball-full-round} | Rounding the rim of a half ball with half its radius is refused, although a whole ball is the answer | refused, though solvable |
|  | #{crescent-rounds} | Rounding both rims of an off-centre hole near the wall is refused as soon as the two rounds overlap | refused, though solvable |
| Loft | #{loft-circle-start} | Lofting between two circles gives a twisted, too small body when the circles start at different angles | wrong body, no error, check clean |
|  | #{loft-planes-cross} | Lofting between two equal squares whose planes cut through each other gives a solid that runs through itself, without an error | wrong body, no error |
| Sweep | #{sweep-crosses-itself} | Sweeping a round bar along a path that crosses itself gives a solid whose arms run through each other, without an error | wrong body, no error |
| Boolean | #{hinged-blocks} | Joining or cutting two equal blocks fails when one is tilted by a tiny angle about their shared edge | internal error on two plain blocks |
|  | #{viviani-turned} | Ball and cylinder that touch from inside: the common part builds along the axes but is refused once the pair is turned | refused, though solvable |
|  | #{large-crossing-slow} | Intersecting a large ball with a large cylinder that touches it from inside takes 15 s, small ones take a fraction of a second | slow, 15 s at 100 m |
| Offset | #{offset-closes-hole} | Growing a plate until its round hole closes is refused, while the same works for a slot | refused, though solvable |
| Draft | #{draft-beside-round} | Drafting one side of a block is refused when an upright edge next to it is rounded | refused, though solvable; an everyday step |
|  | #{draft-to-a-point} | Drafting a round post until its walls meet in a point is refused, while a square block becomes a pyramid | refused, though solvable |
| Mesh | #{mesh-touch-on-edge} | No display mesh when a round's outline touches the middle of an edge exactly at its own start point | body right, no mesh |
|  | #{mesh-ball-resting} | No display mesh for a ball that rests on a plate, depending on how the ball is turned | body right, no mesh |
|  | #{mesh-thin-ring} | The display mesh of a thin ring gets a million triangles and takes seconds, while a thin pin gets twelve | slow, a million triangles |
| Check | #{check-thin-gaps} | The full check cannot decide thin gaps and thin webs far above the resolution, and takes up to 40 s to say so | body right, check undecided, up to 40 s |
|  | #{check-cone-on-face} | The full check cannot decide a cone that lies on a flat face along one line of its side | body right, check undecided |
| Place | #{far-crossing-bars} | Two crossing round bars, turned and 100 m from the origin, give a failed check or an internal error | broken body or internal error |
|  | #{far-full-round-post} | Rounding a post's rim with the post's own radius fails when the post is turned and far from the origin | refused, though solvable |
|  | #{far-volume-sign} | Bodies with a tangent contact lose their proof, and sometimes their mesh, when they stand 10 m or more from the origin | body right, proof or mesh fails |

## What several of them have in common

- **The seam decides.** Where a cylinder or a circle starts is not part of the shape, but it decides in #{loft-circle-start}, #{touching-foot-rounds}, #{tube-end-seams}, #{foot-round-past-side}, #{mesh-touch-on-edge}, #{mesh-ball-resting} and #{far-crossing-bars}. A test that builds the same body with several seams finds this kind of fault cheaply.
- **Exactly at the limit.** Just below and just above a limit most cases are right. At the limit itself (a face of no width, a point contact, a radius of zero) #{lens-top-round}, #{tube-end-seams}, #{offset-closes-hole}, #{draft-to-a-point} and #{half-ball-full-round} fail. The draft in #{draft-beside-round} works when it starts 0.001 mm below the edge and fails when it starts exactly on it.
- **Turned and far away.** Along the axes nearly everything also builds 1e6 mm from the origin. Turned in space and far away, #{far-crossing-bars}, #{far-full-round-post} and #{viviani-turned} fail.

## Done when

- [ ] All issues in the table are closed.
- [ ] The programs run without a wrong result, an internal error or a timeout.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
