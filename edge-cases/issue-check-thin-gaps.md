The full check cannot decide thin gaps and thin webs far above the resolution, and takes up to 40 s to say so

## What happens

The full check answers "undecided" for a pin that sits in a hole with 0.001 mm of play, and for a web of 0.0001 mm on a post. The bodies are right. The gaps are 10 to 100 times the resolution of 0.00001 mm. If the thin web lies between two posts, that answer takes about 40 s. An app that checks each result then hangs on a body that was built in 7 ms.

![A web between two posts that share only a very low strip of height](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/check-thin-gaps.png)

## Smallest examples (mm)

1. Block with a through hole of radius 10, and in it a pin of radius 9.999 on the same axis, joined as one body of two lumps. Run `check` with the full scope.
2. Post 1: radius 15, z from 0 to 10. Post 2: radius 15, 40 beside it, z from 9.9999 to 19.9999. Between them a web, z from 9.9999 to 10, with concave arcs of radius 15 as its other two sides. Join, then `check`.

## Expected

"Clean" in well under a second. Coaxial cylinders have an exact distance (the difference of the radii), and two parallel planes too.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| body | gap or thickness | check |
|---|---|---|
| pin in a hole, same axis | 0.01 | clean |
| pin in a hole, same axis | **0.001, 0.0001, 0.00002** | undecided: `FacesCross { why: Ceiling }` |
| web on one post | 0.001 | clean |
| web on one post | **0.0001, 0.00005** | undecided: `FacesCross { why: Ceiling }` |
| web between two posts | 0.001 | clean |
| web between two posts | **0.0001, 0.00005** | undecided after about 40 s: `FacesCross { why: Ceiling }` |

Full check of the web between two posts, one run each on a cloud machine with 4 cores:

| thickness | 1 | 0.1 | 0.01 | 0.001 | 0.0003 | 0.0001 |
|---|---:|---:|---:|---:|---:|---:|
| time | 0.02 s | 0.07 s | 0.55 s | 10 s | 19 s | 42 s |

Down to 0.0003 the answer is "clean", below it is "undecided".

## Where

For each pair of faces the check searches for a place where they cross, by halving pieces until they are proved apart. A piece must become about as small as the gap. For a gap of 0.0001 on faces of 30 mm that is a very large number of pieces. The search has a [limit of work per pair](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-check/src/cross.rs#L893) and a [limit of pieces](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-check/src/cross.rs#L926), and `Ceiling` means that one was reached. The comment calls the first "some minutes of work". So a single pair may take minutes by design, and a body has several of them.

## Suggested steps

1. Before the search, take the closed forms: coaxial cylinders, cones and rings, parallel planes, concentric balls. Their distance is a number, and if it is above the allowance they are proved apart.
2. For faces that share an edge at a right angle (web and post), use the angle: away from the shared edge they part linearly, so only the neighbourhood of the edge needs a search.
3. Lower the limit per pair to about a second for calls in an app, or add an option for it. "Undecided" after a second helps more than an answer after minutes.
4. Tests: the table above, with a time limit.

## Done when

- The pin rows are "clean".
- The web rows are "clean", or undecided within about a second.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a3_boolean -- --only pin-
```

```bash
cargo run --release --bin a3_boolean -- --only web-
```

## Related

#270 is about the speed of the intersection of a pin with its hole, not of the check. #610: the web between two posts is what a round between two walls without a plate leaves when the posts overlap only slightly in height.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
