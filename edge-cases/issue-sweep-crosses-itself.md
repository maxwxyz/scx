Sweeping a round bar along a path that crosses itself gives a solid whose arms run through each other, without an error

## What happens

Sweep a disc along a path of straight lines that comes back and crosses its own first leg. The two legs run through each other, and scx returns one closed solid without an error or a warning. Its volume counts the crossing twice. Every later step that trusts the body, a Boolean or a mass, works on a solid that goes through itself.

![The path from above, with the place where two legs cross](https://raw.githubusercontent.com/maxwxyz/scx/claude/kernel-edge-cases/edge-cases/images/sweep-crosses.png)

## Smallest example (mm)

- Profile: disc of radius 1, square to the start of the path.
- Path: (0, 0, 0), (20, 0, 0), (20, 10, 0), (10, 10, 0), (10, −10, 0). The last leg crosses the first one square at (10, 0, 0).
- `scx_make::sweep` with the plain frame. `scx_paths::sweep_point_path` gives the same body.

## Expected

Either an error that says the path runs into itself and where, or the united body of volume **183.162225882 mm³**:

- The path is 20 + 10 + 10 + 20 = 60 long. The mitres at the corners neither add nor remove volume, so the sweep has π · 60 = 188.495559215.
- Two round bars of radius 1 that cross square share 16/3 = 5.333333333.
- United: 60π − 16/3 = 183.162225882.

## Actual at 27c3cbc4105f4d35e2866502f93cf80ac48e3be8

The same at `1fd30f20f30b7aa700b9adfb735ad2ae3d76e7bd` (main of 26 December 2026).

| path | call | result |
|---|---|---|
| crosses itself | `scx_make::sweep` | **closed, volume 188.495559215, no error**; the full check finds `FacesCross` between leg 1 and leg 4 |
| crosses itself | `scx_paths::sweep_point_path` | the same |
| comes back beside itself, legs 2.001 apart (walls 0.001 apart) | `scx_make::sweep` | right |
| comes back beside itself, legs 1.9 apart (walls overlap by 0.1) | `scx_make::sweep` | sound: the legs are united (volume 130.837242438, 4 faces, clean full check) |
| comes back beside itself, legs 2 apart (walls touch along a line) | `scx_make::sweep` | refused, but as a defect: `CornerJoin(Defect(Piece))` |

## Where

The [module notes of the sweep's walls](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/sweep/walls.rs#L80-L84) name the gap: the body meeting itself across pieces that are not neighbours is checked for an oblique plain profile only (row PF2805, `sweep/clear.rs`); "a square one and a framed chain stay unchecked". For smooth paths, [`sweep/ends.rs`](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/crates/scx-make/src/sweep/ends.rs) already sweeps in halves and unites them (row PF4127).

## Suggested steps

1. After the walls are made, compare the pieces of the path that are not neighbours: first their boxes, grown by the reach of the profile, then the distance of the two centre lines against twice the reach. Most paths end there and pay almost nothing.
2. Where two pieces come closer than that, test their walls as `clear.rs` does for the oblique profile.
3. If they cross, refuse with an error that names the two pieces and the place.
4. Later, and optional: split the path there and unite the parts, as for smooth paths and as the sweep already does where two corners stand closer than their mitres (the fourth row).

## Done when

- The path above gives an error with the two legs, or the united body of volume 183.162225882 with a clean full check.
- The same holds for a square profile and for `sweep_point_path`.
- A path whose legs pass each other with the walls 0.001 apart still builds.
- Legs whose walls touch along a line build (volume 42π = 131.946891451 mm³), or are refused with the place, not as a defect.

## Run it

The cases are programs on the branch [`claude/kernel-edge-cases`](https://github.com/maxwxyz/scx/tree/claude/kernel-edge-cases/edge-cases). In its folder `edge-cases`:

```bash
cargo run --release --bin a5_profiles -- --only path-crosses
```

```bash
cargo run --release --bin a5_profiles -- --only path-returns
```

## Related

#60 and #66 (closed; sweeps that overlap), `sweep-overlaps-itself` in [docs/12](https://github.com/tangency-labs/scx/blob/27c3cbc4105f4d35e2866502f93cf80ac48e3be8/docs/12-solidcore-bugs.md?plain=1#L5503). Those concern smooth paths and tight bends; a path of lines with corners is the case left open there.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
