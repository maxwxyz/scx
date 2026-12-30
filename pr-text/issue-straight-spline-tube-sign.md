A straight tube whose walls are splines is refused on import, its volume's sign is left undecided

A solid that is a plain straight tube, with both walls as B-spline surfaces instead of cylinders, is refused by the STEP reader. The faces, edges and loops are read, and then the sign of the shell's volume is not decided within the cell budget:

`Mass { shell: 159, cause: Unsupported(SignUndecided { shell: ShellId(1) }) }`

## Shape

- A tube from (0, 0, 0) to (12, 5, 0), so 13 long, with the radii 2 and 1. Its volume is 39π = 122.522.
- Each wall is an exact rational quadratic circle times a cubic along the tube. The knots along it are 2, 2, 2, 2, 4, 6, 6, 6, 6 and the centres of the rows are (0, 0), (1.2, 0.5), (4.2, 1.75), (9, 3.75), (12, 5) in x and y. All of them are on the line, but they are not evenly spaced, so the wall doesn't run at an even speed.
- Both rims are exact circles, both caps are planes.

The file is 12 kB: [`straight-spline-tube.step`](https://github.com/maxwxyz/scx/blob/claude/gracious-ptolemy-e2lzee/pr-text/straight-spline-tube.step). It was made from these numbers for this report.

## What happens

Measured on `main` at 54e2907924 with #3233 merged on top, which only changes `scx-local` and `scx-offset`:

| Tube | Result |
|---|---|
| the file above | `SignUndecided` |
| along the quadratic (0, 0, 0), (2.4, 1, 0), (12, 5, 0), radii 2 and 0.5, in the frame at (7, -3, 11) with z along (1, 2, 2) and x along (2, 1, -2) | `SignUndecided` |

Whether such a tube is read depends on where it lies: the second one is read in the frame of the part itself. All the solid ones I tried, without the hole, are read. I found it while working on #1024, where such a tube comes out of a `SWEPT_DISK_SOLID` along a spline that is straight. It is sound there and refused when it is written and read again.

## Where the budget goes

At `CELL_BUDGET` (131072 cells) the enclosure of the first tube is still [-57.75, 302.79]. Almost all of the cells belong to the columns under the seams:

| Face and piece | Cells | Width in all |
|---|---|---|
| outer wall, seam up | 44733 | 120.0 |
| outer wall, seam down | 41926 | 120.0 |
| inner wall, seam up | 23444 | 60.0 |
| inner wall, seam down | 20643 | 60.0 |
| everything else, strips and caps included | 326 | 0.46 |

`u` is constant along a seam, so such a column encloses no volume at all. Each of its cells still comes out as about ±43 Δt (for example ±0.0019687 over Δt = 4.6e-5, `order: 3`, `rem: 0.0`, `split_t: true`). A cell split along `t` gives two of half the width each, so the sum stays at 120 and 60 however often it is split, and the budget runs out.

## Expected

The tube is read. Cells under a trim that runs along `v` either come out as nothing, or are split in the direction in which they narrow.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
