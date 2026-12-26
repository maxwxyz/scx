# Edge cases, second round

Seven more causes found by building small bodies whose results are known. All of them were run on main at ab25196efe0128a8fde98d4703dfd9d38e8ada3c. The programs are in `src/main.rs`, one table for each cause, and what they print is in `results.md`.

The order is the one I would take them in: first a wrong body without an error, then what stops people in everyday work, then the checks.

| Text | Kind | Similar issues | Why it is not a duplicate |
|---|---|---|---|
| [issue-small-loop.md](issue-small-loop.md) | wrong solid without an error | #274 | #274 is about where a connector joins a section that crosses itself, not about accepting such an outline |
| [issue-long-screw-contract.md](issue-long-screw-contract.md) | sound body cannot be proved | #8 | #8 asks for a round groove of 120 turns to be cut. It is cut and proved. The limit here is met by threads with a flat root |
| [issue-cone-cut-mesh.md](issue-cone-cut-mesh.md) | sound body without a mesh | #643, #644, #702 | those are bodies that touch themselves and a round on joined cylinders. No cone, another error or another cause |
| [issue-steep-top.md](issue-steep-top.md) | refusal of a sound result | #646, #96 | a round post drafted to a point, and a second draft of a slanting face. No plane side face is used up |
| [issue-check-run-out.md](issue-check-run-out.md) | full check undecided on a sound body | #655, #656 | thin gaps and a cone on a face. No swept walls |
| [issue-check-tight-curve.md](issue-check-tight-curve.md) | full check finds a fault in a sound body | none found | follows a rule of solidcore on purpose, so it is a question first |
| [issue-ball-dome.md](issue-ball-dome.md) | full check finds a fault in a sound body | #63, #291 | domes lower than half a ball |

## Looked at, no text written

- A turned lens whose round has the largest radius that fits is refused at 2 of 40 places (`LooseSpan`). Row PF9836 of the port inventory already names this under "Left".

## Pictures

`images/draw.py` draws the sketches as SVG from the numbers of the cases. The PNG files are the same drawings.
