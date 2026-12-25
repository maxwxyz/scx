A pin tilted in its bore: `contact` takes 0.2 to 1 s, and an overlap of 0.001 mm is answered as 0 to 15 mm

## Goal

A pin in a bore is the most common pair in a tolerance study of an assembly. Parts are placed on pins and screws, so the clearance between them decides how far everything else can move. A study asks for the gap at many positions, and in most of them the pin is off centre and leans by a fraction of a degree. That query has to be fast, and a small overlap has to come back as a small number.

## Today

At scx `f61b022f77`. The test bodies are a plate of 40 × 40 × 10 mm with a hole of ⌀10 through its middle and a pin of ⌀9.8 and 20 mm length, both exact cylinders. The pin turns about the middle of the hole. Release build, one thread, 4-core cloud machine.

`scx_bodyq::contact` (`crates/scx-bodyq/src/contact.rs:284`) with an unlimited budget:

| Tilt | Gap, exact | `Aim::Width(1e-3)` | `Aim::Width(1e-6)` | `Aim::Against(0)` |
|---|---|---|---|---|
| 0° | 0.100000 | 663 units, 3.6 ms | 663 units, 3.0 ms | 45 units, 1.2 ms |
| 0.25° | 0.078136 | 47,236 units, 209 ms | 66,166 units, 392 ms | 1,177 units, 10 ms |
| 0.5° | 0.056177 | 50,684 units, 228 ms | 63,777 units, 315 ms | 24,911 units, 121 ms |
| 1° | 0.011976 | 66,280 units, 249 ms | 79,890 units, 348 ms | 39,234 units, 174 ms |
| 1.13° | 0.000423 | `Undecided` after 262 units | 251,060 units, 1,054 ms | 155,773 units, 673 ms |

Every bracket holds the exact gap, so the answers are right. With a width as the aim, they cost 70 to 380 times the units of the straight pin. Asking only the two walls with `faces_contact` (`:328`) takes 78 to 184 ms at `1e-6`.

10,000 trials with one such pin at 0.35 s each are about an hour of pure distance queries. A straight pin takes half a minute.

`scx_boolean::interference` (`crates/scx-boolean/src/interference.rs:149`) with the straight pin moved sideways:

| Shift | Truth | Answer |
|---|---|---|
| 0.099 | clear by 0.001 | `Apart`, gap at least 0.000990 |
| 0.100 | touches | `Touch` |
| 0.101 | overlaps, a shift back by 0.001 clears it | `Overlap`, depth 0 to 15 |
| 0.150 | overlaps, a shift back by 0.05 clears it | `Overlap`, depth 0 to 15 |

The bracket is true and says nothing. Its upper end is the push that takes the pin out of the plate lengthwise, because the depth is bounded above only by pushes that leave the two bodies' ranges along a direction apart (module text of `interference.rs`), and a pin inside a plate has no such push sideways. Its lower end is 0 because the points tried are the middle of the two boxes' overlap and points a quarter of it away. They lie in the pin but in the empty hole of the plate, not in the thin crescent where the bodies overlap.

## Proposed

- **Gap of two cylinder walls that are nearly parallel.** Where the angle between the axes is small, the wall pair is long and thin and the search has to cut it into many cells. The nearest places are on a rim of the hole or on an end of the pin, and the distance from a point on a rim to a cylinder is a closed form. A bound for the pair that uses this ends the search where the straight pin ends it. The exact method is for whoever builds it to choose. What counts is the work in the table below.
- **Depth of an overlap that has no separating plane.** Two more steps in `interference`: also start the lower bound from the nearest points the contact search already has, and try as a push the direction across the axes, proved by one more contact search on the moved body.

No signature changes.

## Acceptance

Same bodies as above. θ is the tilt about the middle of the hole. The gap is `5 cos θ − 5 sin θ − 4.9` until the pin touches at 1.134753°.

| Case | Expected |
|---|---|
| θ = 0.25°, 0.5°, 1° at `Aim::Width(1e-6)` | bracket holds 0.078135857, 0.056176938, 0.011976444, in at most 5,000 units each |
| θ = 1.13° at `Aim::Width(1e-6)` | bracket holds 0.000422906, in at most 20,000 units |
| θ = 1.13° at `Aim::Against(0)` | `Disjoint`, in at most 20,000 units |
| θ = 1.2° | `Overlap` |
| The pin moved by 0.05 across the hole, then turned by 0.25° in the same plane about the middle of its own axis inside the plate | bracket holds 0.028136333 |
| Straight pin shifted by 0.101 | `Overlap`, depth holds 0.001 and its bracket is at most three coincidences wide |
| Straight pin shifted by 0.150 | `Overlap`, depth holds 0.05 and its bracket is at most three coincidences wide |

- [ ] The same table in three turned and moved frames.
- [ ] The straight pin costs no more units than today.
- [ ] No answer in `crates/scx-bodyq/tests/contact*.rs` changes other than by a tighter bracket.

The unit limits are a proposal. They sit well above the straight pin and more than ten times below today.

## Not part of this

- A flush pin of the same diameter as its bore. `docs/14-missing-from-solidcore.md` lists it as PF864.
- Tapered pins, threads and slots.

## Order

It depends on nothing and helps every query that follows, so it can go first.
