# scx 2399: report

Branch `claude/gracious-ptolemy-e2lzee`. Base main 40e3be107542faed67797190b543470b6c5bea1c (0.10.0). Three commits, to be taken in this order:

1. fd2ebeba3dce22e5cea7e946013d41da7641a100 boolean: a place beside a touch is no second crossing
2. a0c39d654c01bff7723a60484b947279ba554130 blend: a dish round that passes a corner at each end
3. 21a9bdb07d9c7089832d528a742b4a017d435b79 blend: name the size that fits where the ball turns back at the end

They sit directly on main and hold no `pr-text`. The PR text is `pr-text/2399.md` (the first line is the title), the causes are in `pr-text/2399-ursache.md`.

## Result

All three points are solved, each with its own tests and the values of the issue.

- Case B at 2.4 on the turned body: 7309.085378, clean full check, both modes.
- Case A at 2 on the other body: 7362.314664, clean full check, both modes.
- The leaning flat: 1.5, 1.9 and 1.95 name 1.150048908, as the rows beside them do, in both modes, mirrored, turned and with the seam at four angles.

## My choices

- **The body of point 2.** "Cone slope 1.5" can be read in two ways. I took 1.5 mm of radius per mm of height (foot at z 16) and tested the other reading too. Both were refused for the same reason and build now.
- **One PR.** Points 1 and 2 are in one path, point 3 is separate. They are three commits, so they can be split.

## To know before sending it

- **Commit 1 narrows a rule of a decision** (12-30, #2477: "but for those that pass the residual test"). The PR text says so. The same row names the two sizes solved here as what speaks against the rule.
- **`StallFit` is not touched.** Under `Prove`, 2.5 and 3 on the leaning flat are still refused without a size, as on main. `Sample` names it. The issue doesn't ask for these two under `Prove`.
- **Commit 3 changes the step rule of every certified trace**, but only where the box test does not pass over its fixed span and holds the step 390 times under the rails' own. I recorded where a slightly wider form of it was used: in 25 of the 6601 tests of `--test all` that passed, two of them new. None of them changed its expectation.

## Overlap with 3984 and 4052

- Both held only their claim commits when I looked. Nothing was changed there.
- 4052 (#4037) is about the size a refusal names. `reaching_fit` in `insert.rs` is in that area, so a conflict there is possible.
- Beside the issue's rows I saw these, all as on main, and left them to #4037:
  - the same cone with the flat ending at x = -3 at the top: 1.2 is refused as `Trim` ("the edge at the vertex cannot be trimmed back to a rail's end") and names no size. I checked this one on main;
  - the flat ending at x = -1, radii from 1.7 to 3 under `Prove`, and the flat ending at x = 3, just above its limit (3.511 and 3.62): a stalled trace without a size. `Sample` names one for x = -1. These were measured before the step rule was corrected and not again after it.

## Run

- `scx-blend`: 2635 unit tests passed. `--test all` ran once in full before the last correction: 6601 passed, 78 are marked as ignored, 2 failed. Those two (`screw_blade_runout.rs`) were a size named by this change where the bound is not settled. That is corrected, and both pass. Of `--test all` the 226 tests in the files that the changes reach were run again on the final code, and all pass: every test in which the shorter rate was used, the two that failed and the new ones.
- Case B from 2.36 to 2.98 in steps of 0.02, on the body as it stands and on three turns, in both modes: 256 of 256 build with a clean full check.
- `scx-surface`: 487 unit tests of `blend`. `scx-boolean`: all of it, 1238 unit tests and 1957 of `--test all` passed, 23 are marked as ignored.
- Clippy with all targets and `-D warnings` for the three crates, `cargo fmt --check` and `cargo xtask lint`.

Not run: the whole suite (CI), and the other crates that use `scx-surface`, `scx-blend` and `scx-boolean`.
