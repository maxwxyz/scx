# scx 2399: report

Branch `claude/gracious-ptolemy-e2lzee`. Base main 40e3be107542faed67797190b543470b6c5bea1c (0.10.0). Three commits, to be taken in this order:

1. fd2ebeba3dce22e5cea7e946013d41da7641a100 boolean: a place beside a touch is no second crossing
2. a0c39d654c01bff7723a60484b947279ba554130 blend: a dish round that passes a corner at each end
3. 21a9bdb07d9c7089832d528a742b4a017d435b79 blend: name the size that fits where the ball turns back at the end

On the PR branch they are a0b546fb09, 4f3af7dab6 and c4824f2ec7, with the same tree. One more goes directly on c4824f2ec7:

4. 41bb1edd1c0019dfae94f874e6122687ff76aa4a scx-difftest: a stalled march gets to where its ball has no place left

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

## The moved line of pt-13a20d764d5c5b14 (commit 4)

The same answer at a better place, so the line is written again and no code changed.

| | Old step rule | New step rule | Last place of the ball, without scx |
|---|---|---|---|
| pt-13a20d764d5c5b14, t | 0.20688782597929645 | 0.20685417021648808 | 0.20685417021241043 |
| distance along the edge | 1.1e-3 mm | 1.3e-10 mm | |
| spans | 65536 (the limit) | 3314 | |
| pt-2ed1184276428415, t | -0.922383618025802 | -0.9224240821219933 | -0.922424108934942 |
| distance along the edge | 1.2e-3 mm | 7.7e-7 mm | |

- It comes from `Blend::rate_shorter`. At the same knot its step is never shorter than the old one, because it never returns a higher rate than the knot's own. The step of exactly 0 comes where no span down to 2.3e-13 of the parameter passes the test. The old rule gives 0 there too, and already gave it at 1.6e-7 before the last place.
- `Sample` is the same with and without the rule: too large, 0.19140522729780002 fits, at the same place on face 3. The pin's record says 0.19140522729779996.
- Seconds for the one call in the test build: 8.5 before, 0.7 now.

`SCX_BLESS_FILLETS=1` would write 17 lines of `fillets_pin_tests_count.txt` again, not one. I ran the 17 calls on 1c79060c1e too: 15 land there exactly as they do now, so their lines were out of date on main. Most of them build now where the file still says refused or unsupported. The test reports only a worse landing or another text at the same rank, so CI says nothing about them. They are left as they are.

One of the 17 is worth a look on main: pt-2ed1184276428415 is recorded as refused with a size (3.9704410) and stalls under `Prove` without one, on 1c79060c1e too. `Sample` refuses it as too large.

In a first run with four threads, which ran out of memory, `a_concave_nxn_corner_of_a_leaning_step_is_the_rolled_ball` and `a_concave_nxn_corner_beside_a_net_round_is_the_rolled_ball` (`t_blend_replay`) were reported as failed. The output that says why was lost with the process. Alone and in the full run with two threads both pass.

Run for commit 4: `t_fillets` in full without the form twins (84 passed, 1 ignored), the other pin comparisons of rounds and chamfers without the form twins and the rig corpus (101 passed, 2 ignored), clippy of `scx-difftest` with all targets, `cargo fmt --check`, `cargo xtask lint`. The form twins, the rig corpus and `t_booleans` were not run here. The unit tests of `scx-surface` and `cone_leaning_flat` were not run again, as no code changed.
