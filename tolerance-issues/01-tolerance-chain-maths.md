Take over the tolerance chain maths: a chain of placements with a proved range, and `erfc` and `ln_gamma`

## Goal

A tolerance chain runs from one face of an assembly through its parts to another. Each link is a shift or a turn with a tolerance, and the question is how far the end can move while every input stays inside its range. SolidCraft gets this maths in two open pull requests, both in `cad_geom`, a crate of solidcore. scx is to replace solidcore, so the parts that are geometry or shared maths need a home here before `cad_geom` goes away.

This issue settles which parts come over, where they go and what they gain on the way.

## Today

At scx `f61b022f77`:

- scx has no tolerance chain. A search of the crates and of `docs/` finds none, and `docs/14-missing-from-solidcore.md` does not list one, because the code is newer than the pin.
- Most of what a chain needs is there:

| Needed | In scx |
|---|---|
| Intervals that always round outward | `Ivl`, `crates/scx-num/src/interval.rs:190` |
| Sine and cosine enclosed over any interval | `Trig` for `Ivl`, `crates/scx-num/src/trig.rs:253`, checked in `crates/scx-num/tests/trig_enclosure.rs` |
| Vectors of intervals, their length and direction | `crates/scx-num/src/vector3d.rs:587`, `:594`, `:600` |
| Rigid maps | `Affine`, `crates/scx-num/src/math.rs:111`, `is_rigid` at `:458` |
| Bounded, cancellable work | `Budget`, `Stop`, `crates/scx-num/src/budget.rs:45` |
| Proof that a closed set of equations has exactly one solution in a region | `krawczyk`, `crates/scx-algo/src/krawczyk.rs:149` |

- `scx_num::fmath` has no `erfc` and no `ln_gamma`. The error and gamma functions are the only special functions the statistics part needs.

In SolidCraft:

- [40178](https://github.com/tangency-labs/solidcraft/pull/40178) adds `cad_geom::placement_chain`: fixed placements, shifts and turns in a row, the effect of each input, and the range of the result by branch and bound with intervals. It answers `Within`, `Outside` with the inputs that show it, or `Undecided`.
- [40179](https://github.com/tangency-labs/solidcraft/pull/40179) adds `process_spread`, `normal_tail`, `failure_limit` and `correlation`, and `erfc` and `ln_gamma` in `cad_geom::det`.

`docs/research/107-app-geometry-onto-scx.md` already decides the pattern: no new crate, generic maths goes into a base crate, and `cad_geom::det` is `scx_num::fmath`.

## Proposed

| From SolidCraft | To | Why |
|---|---|---|
| `placement_chain` | `scx_algo::geom::placement_chain` | Geometry on intervals. `scx-algo` is a base crate, so SolidCraft can call it beside any kernel |
| `det::erfc`, `det::ln_gamma` | `scx_num::fmath` | One maths library with the same bits on every platform |
| `process_spread`, `normal_tail`, `failure_limit`, `correlation` | stay with the application | Statistics without geometry. No kernel crate would call them |

The chain is rewritten into scx's types, not copied:

- `Rigid3` becomes `Affine`, refused when it is not rigid. `Box3` becomes `Vec3<Ivl>`. `sin_cos_certified` becomes `Trig::sin_cos`.
- The private work counter becomes `Budget` and `Stop`. When the work runs out, the answer still carries the range reached so far.
- The limits of 256 links and 64 inputs become typed refusals.

Two measures are missing in 40178 and are added here, because every later step of the plan needs them:

- **Angle:** the angle between a direction in the end frame and a direction in the start frame, in radians.
- **Axis offset:** the distance of a point on an axis of the end frame, at a stated station, from an axis of the start frame.

The signed distance to a plane needs nothing new. It is the coordinate along the plane's normal, which `Measure::Along` gives, less a constant.

## Not part of this

- Limits, distributions, capability, sensitivity shares, sampling and reports. They belong to the application.
- Closed loops. `krawczyk` is the tool for them, and an issue makes sense once a study needs one.
- Finding the links in an assembly.

## Acceptance

Lengths in mm, angles in degrees here and in radians in the code.

| Case | Expected |
|---|---|
| Shift 3, turn 90°, shift 4: distance from start to end | 5. Effects 0.6 and 0.8 mm per mm and −2.4 mm per radian |
| Shift 3 ±0.1, turn 90 ±1°, shift 4 ±0.1 | 4.819256 to 5.183015. The low end at 2.9, 91° and 3.9, the high end at 3.1, 89° and 4.1 |
| The same with the limit 5.2 above | `Within` |
| The same with the limit 5.18 above | `Outside`, with inputs that give more than 5.18 when put back in |
| 100 along x, turned about +y by 1° | z = −1.745241, effect −99.984770 mm per radian. At 0° the effect is −100 |
| 100 along x, turned by 0 ±1° | largest x is 100, reached inside the range. Both ends give 99.984770 |
| Turns of ±1° about x, then ±1° about y | the end's z axis leans by at most 1.414178° |
| An axis turned by 0.1° about its start | offset 0.087266 at station 50 |

- [ ] Every proved range encloses a dense sampling of the same chain, on seeded random chains in the plane and in space.
- [ ] A budget that is too small gives `Undecided` with the range reached, and a set `Stop` ends the search.
- [ ] The same chain gives the same bits on every platform the CI runs.
- [ ] `erfc` and `ln_gamma` meet the rule of `fmath`: correctly rounded, with a case list in `tests/fmath_worst.rs`. Fixed points: `erfc(1)` = 0.157299207050285, `erfc(5)` = 1.53745979442803e-12, `erfc(2.4/√2)/2` = 0.0081975359245961, `ln_gamma(1/2)` = 0.572364942924700, `ln_gamma(10001)` = 82108.9278368144.

## Order

After 40178 and 40179 are merged in SolidCraft, so the port follows reviewed code. It depends on nothing else in the tracker and can run beside every other issue in it.

## Open questions

1. Do the statistics modules stay outside? The recommendation is yes. If the rule that every `cad_geom` module gets a home here should hold without exception, `scx-num` is the place.
2. Must `erfc` and `ln_gamma` be correctly rounded from the first day? The recommendation is yes, because `fmath` promises that for every function. [CORE-MATH](https://core-math.gitlabpages.inria.fr/) shows that both can be done in binary64 and publishes them under the MIT license.
