Refuse a loft whose wall bows off a shared line, and tidy up after #2598

Follow-up to #2598, issue #1477. Builds on 8f11dd5525. One commit.

All eight review remarks were checked against the code first. All eight apply. Each has a test that
fails without its change.

## A wrong body (`grid.rs`)

#2598 leaves a wall out when its four sides lie on the line two section planes share. Only the sides
were read. With a section between the first and the last whose side runs off that line and back, the
wall is not on the line, and it was left out all the same. The body passed the full check.

| Sections, 10 mm high, planes through the x axis | 8f11dd5525 | Now |
| --- | --- | --- |
| Three at 0, 45 and 90 degrees over x = 0 to 20, 1 to 20 and 2 to 20, the middle one bowed 3 mm past the axis (control points of its cubic) | 1474.670512 mm³, 5 faces, check clean: the volume with a straight side | refused, `Folded` |
| Four at 0, 30, 60 and 90 degrees over x = 0 to 20, 1 to 19.5, 2 to 19 and 3 to 18.5, both inner ones bowed the same way | 1403.279554 mm³, 5 faces, check clean | refused, `Folded` |

The four walls of the second form go round 1378.239959 mm³ (divergence theorem with Gauss quadrature,
worked out apart from the kernel). Without the wall that was left out it is 1403.279554. So exactly
that wall's 25.039595 mm³ was missing.

There is no right volume to build instead. The wall runs from the line past it and back to it, so the
body would have no thickness there with three sections, and would be inside out with four. Before #2598
the first form was refused as `Folded`, and the second was built with faults that the full check found.

Now every control point of the wall has to lie on the line. The case from the issue, 20 x 10 and 15 x 10
at 45 degrees, still gives 618.71843353823 mm³ in five faces.

## Smaller faults that gave a wrong result or a panic

- **Closed sections that opened (`sheet.rs`).** When the last curves of a closed section are left out as
  too short, its last curve was not compared with its first. The sheet was then built open, without a
  word. It is `Gap` now, with the section and the curve.
- **Hulls (`hull.rs`).** The same check was missing after short segments were left out, so a hull was
  built over a gap wider than the resolution. It is `Open` now, with the segment as given.
- **Connectors (`section.rs`, `connect.rs`).** A connector on a segment the section does not have was
  marked with `usize::MAX`, and adding one to that overflowed when the section is turned round: a panic
  in a debug build. The number stays as given now, and the sum can't overflow for any number. The
  refusal is `ConnectorOffSection`, as for a section that is not turned.

## What a refusal says

- **`WallsFold` (`folds.rs`).** Where both sections stand still in the middle of a fold (two curves that
  meet there with no speed), the fold was found and then dropped. In the form tested the loft was still
  refused, by a later check, but as `PassesThrough` with 0.0007 mm where the fold is 0.03 mm deep. The
  place is now read as near to the middle as it can be.
- **`WallsCross`, walls that change places (`crossing.rs`).** The depth was read from the middle of the
  stretch in which they change. Where they change elsewhere in it, the rest of the stretch was taken for
  one side: 0.007 mm for 0.025 mm in the unit test. It is read from both ends of the stretch now.
- **`WallsCross`, a loft that starts in a point (`crossing.rs`).** The width was measured at the first
  section, which has none, and the message gave the resolution (0.00001 mm for 16.8 mm in the form
  tested). It is measured at the last section then.
- **`Located::loci` (`error.rs`)** gives the place of `WallsFold` and `WallsCross`.

## Not changed

The rule for where the middle section of a loft lies stays as it is (33739.329 mm³ for the three circles
of the issue).

## Checks

- `cargo test -p scx-make --test all -- loft circle_seam patch sweep`: 1345 passed, 18 ignored
- `cargo test -p scx-make --lib -- loft`: 187 passed
- Clippy for `scx-make` with all targets, and `cargo xtask lint`

🤖 Generated with [Claude Code](https://claude.com/claude-code)
