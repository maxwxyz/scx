scx-algo: the range of a chain of placements, proved (#522)

Closes #522 together with the pull request for `erfc` and `ln_gamma`. Part of #526.

## Problem

A tolerance study follows a chain of dimensions through an assembly: shifts, turns and fixed placements, each with its own tolerance. It asks what the result at the end is, how fast each dimension moves it, and in which range it stays. Sampling cannot prove a range. The corners of the tolerances can miss it: 100 mm turned by 0 ±1° reaches farthest at 0°, inside the tolerance, where both ends give 99.985 mm.

SolidCraft has this calculation in its pull request 40178, on types of its own. scx has the intervals, the enclosed sine and cosine, and the budget it needs, but no chain.

## Change

`scx_algo::geom::placement_chain` is new. Nothing calls it yet, and no existing result changes.

- `Chain::new` takes links (`Fixed`, `Shift`, `Turn`) whose amounts come from numbered inputs. Several links may share an input.
- `Measure` is the number read at the end: a coordinate (`Along`), the `Distance` from the start, and two that 40178 does not have: the `Angle` between a direction of the end and one of the start, and the `AxisOffset` of a point at a station of an end axis from an axis of the start.
- `effects` gives the result and its derivative by each input, each as an interval that holds the exact value.
- `range` gives a proved bound for both ends, and for each the inputs that come nearest to it.
- `verdict` answers `Within` with the range, `Outside` with inputs that show it, or `Undecided` with the range reached so far.

The range is found by dividing the box of inputs (branch and bound). An input whose effect keeps one sign is set to its extreme end. The rest is bounded by the smaller of the interval result and its mean value form. The module's docs hold the argument.

### Against SolidCraft 40178

The module follows 40178 at 1ddad36fb4, which is ready for review and not merged yet. It is written anew in scx's types. What differs:

| 40178 | Here |
|---|---|
| `Rigid3` | `Affine`. Refused by name if it is not finite, stretches, skews or mirrors (within 1e-9). It stands for the rigid motion nearest to its rounded entries, which the enclosure includes |
| `Box3`, `sin_cos_certified` | `Vec3<Ivl>`, `Trig::sin_cos` |
| A private counter that charges a fixed amount for each part of the box | `Budget`: one unit a link and one for the measure, for each reading made. `Stop` is asked after each charge |
| The result is read at the end of the chain | It is read in the frame of every link and lies in all of these. A wide turn far up the chain no longer widens the effects below it, and a turn about the start costs a distance nothing |
| First one end of the range, then the other | Both in turn, so a small budget leaves neither end without a bound |
| Coordinate and distance | Angle and axis offset as well |

`process_spread`, `normal_tail`, `failure_limit` and `correlation` of 40179 stay with the application, as the issue recommends: they are statistics without geometry.

### Choices the issue leaves open

- A set `Stop` returns the error `Stopped` and no range. `scx_num::budget` asks this of every routine. A budget that runs out is no error and returns the range.
- An axis need not have length 1, so a caller does not have to normalise first. One that is zero, or too short or too long to take a direction from, is refused by name.
- `effects` refuses a point without a derivative (`NoSlope`): a distance or offset of 0, an angle of 0 or a half turn. `range` and `verdict` handle such points.
- A result that touches its limit within the gap or rounding is `Undecided`, not `Within`.

## Result

Lengths in mm. `range` and `verdict` were asked for a gap of 1e-9.

| Case | Expected | Measured |
|---|---|---|
| Shift 3, turn 90°, shift 4: distance | 5, effects 0.6 and 0.8 mm/mm, −2.4 mm/rad | the same, each held in an interval narrower than 2e-14 |
| Shift 3 ±0.1, turn 90 ±1°, shift 4 ±0.1 | 4.819256 to 5.183015, low end at 2.9, 91°, 3.9, high end at 3.1, 89°, 4.1 | 4.81925581 to 5.18301458 at those inputs, 24 units |
| The same, limit 5.2 above | `Within` | `Within`, 24 units |
| The same, limit 5.18 above | `Outside`, with inputs that give more than 5.18 | `Outside` at 3.1, 89°, 4.1, which give 5.18301458, 12 units |
| 100 along x, turned about +y by 1° | z = −1.745241, effect −99.984770 mm/rad, at 0° −100 | −1.74524064, −99.98476952, −100 |
| 100 along x, turned by 0 ±1° | largest x is 100, inside the range, both ends 99.984770 | 100 at 0°, ends 99.98476952, 39 units |
| Turns of ±1° about x, then ±1° about y | the z axis leans by at most 1.414178° | 1.41417766°, 123 units |
| An axis turned by 0.1° about its start | offset 0.087266 at station 50 | 0.08726642 |
| Dense samples of random chains lie in their proved ranges | all | all: 60 chains in the plane and 60 in space, 4 measures each, fixed seeds |
| Budget too small | `Undecided` with the range reached | the range of each smaller budget holds that of a larger one, down to a budget of 0 |
| `Stop` set | the search ends | after one reading, with `Stopped` |
| Same bits on every platform | the same | x86-64 and wasm32-wasip1 give the hash pinned in `xplat_pin` |
| More than 256 links or 64 inputs | refused by name | `TooManyLinks`, `TooManyInputs` |

## Limits

- An extreme taken along a whole curve of inputs is divided along all of it, and the gap may stay open when the budget runs out. This happens with two turns about one axis with nothing between them, of which only the difference counts. Of the 480 random ranges five stay open after 100,000 units, by at most 1e-4. The range holds the result all the same.
- Each search keeps at most 16,384 open parts of the box. After that it ends as if the budget had run out.
- Closed loops of dimensions are not covered.

## Checks

At 21c28509c7, on x86-64 Linux:

- `cargo test -p scx-algo`: 483 passed, 0 failed.
- `scx-algo`'s library tests and `xplat_pin` on wasm32-wasip1 under wasmtime 51: 322 passed, 0 failed.

No row in `docs/04-decisions.md`: the ruling is the maintainers'. `docs/research/107-app-geometry-onto-scx.md` has a line for the module.
