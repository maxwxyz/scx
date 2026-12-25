Track what tolerance analysis needs from the kernel

## Goal

SolidCraft plans a tolerance analysis in [36583](https://github.com/tangency-labs/solidcraft/issues/36583): how far a closing dimension of an assembly can vary while every part stays inside its tolerances. This issue lists what that needs from scx. It is not about the tolerances the kernel computes with (`docs/09-tolerances.md`), nor about exchanging PMI, which is [436](https://github.com/tangency-labs/scx/issues/436).

## Today

At scx `f61b022f77` most of the plan needs nothing new. Distances between faces with a proved bracket, reading planes, axes and bores, outward rounded intervals, seeded random numbers, thermal growth as an affine map and the PMI of single parts are there.

## Issues

| Order | Issue | Crate | Needed by | Depends on |
|---|---|---|---|---|
| 1 | Tilted pin in its bore: work and depth of overlap | `scx-bodyq`, `scx-boolean` | [36603](https://github.com/tangency-labs/solidcraft/issues/36603), [36612](https://github.com/tangency-labs/solidcraft/issues/36612) | nothing |
| 1 | Tolerance chain maths, `erfc` and `ln_gamma` | `scx-algo`, `scx-num` | [36588](https://github.com/tangency-labs/solidcraft/issues/36588), [36593](https://github.com/tangency-labs/solidcraft/issues/36593), [36600](https://github.com/tangency-labs/solidcraft/issues/36600), [36601](https://github.com/tangency-labs/solidcraft/issues/36601) | [40178](https://github.com/tangency-labs/solidcraft/pull/40178) and [40179](https://github.com/tangency-labs/solidcraft/pull/40179) for the chain and its fixtures |
| 2 | Change of a gap under a small motion, and every nearest place | `scx-bodyq` | [36601](https://github.com/tangency-labs/solidcraft/issues/36601), [36603](https://github.com/tangency-labs/solidcraft/issues/36603) | nothing, tests gain from the first |
| 3 | First contact along a motion | `scx-bodyq` | [36612](https://github.com/tangency-labs/solidcraft/issues/36612) | the first for usable speed |
| 4 | Datum system from an ordered list of references | `scx-algo` | [36604](https://github.com/tangency-labs/solidcraft/issues/36604) | nothing |

The first two can run at the same time, they share no file. The datum system can run beside any of them. The change of a gap and the first contact both build on the search in `contact.rs` and are better done one after the other.

Two gaps in reading files are noted on existing issues: dimensions between parts of an assembly on [424](https://github.com/tangency-labs/scx/issues/424), and the measured part and the time of a result on [434](https://github.com/tangency-labs/scx/issues/434).

## What stays in SolidCraft

- Studies, their storage, editor, reports and undo
- Limits, distributions, capability, correlation, sampling and stopping rules
- The table of ISO 286 limits, general tolerances and which source wins
- Assembly order, how play is shared out, and the range over all positions the parts may take
- Bonus, play of datums and the rules of a standard's edition
- Expansion coefficients and temperature cases. The kernel already scales a body about a point

## Acceptance for the whole

- [ ] Every issue above is closed or declined with a reason.
- [ ] One shared case runs through the first three: a ⌀9.8 pin in a ⌀10 hole of a 10 mm plate, tilted by 0.5°. Gap 0.056177 mm, change −5.043442 mm per radian of further tilt, first contact at 1.134753°.

## Open question

`docs/04-decisions.md` lets a capability beyond the pin wait unless it fixes a wrong body. By that rule only the first row could start now, because it makes existing queries usable, and the rest would wait for parity. The recommendation is to do the first row now and to decide the others when SolidCraft starts on 36601.
