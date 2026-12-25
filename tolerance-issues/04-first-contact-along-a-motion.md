Find the first contact of two bodies along a motion, proved for the whole way

## Goal

A cover slides into place, a lever turns, a shaft moves to its stop. The question is where the moving part first touches the other one, or first comes nearer than an allowed clearance. Checking a number of positions can jump over a thin obstacle. The answer has to hold for the whole way: either the part is proved clear, or the first place is bracketed.

## Today

At scx `f61b022f77` there is no such query. A search of the crates and of `docs/` for first contact, time of impact, collision along a path and swept clearance finds only steps inside blends, offsets and mesh reduction.

The queries for one position are there: `contact` (`crates/scx-bodyq/src/contact.rs:284`) with a proved bracket of the gap, and `interference` (`crates/scx-boolean/src/interference.rs:149`).

Both take the bodies as they lie. A body has no placement (`docs/07-conventions.md`, section 5), so a position is made with `Draft::transform` (`crates/scx-brep/src/draft/transform.rs:1051`). `docs/01-architecture.md`, decision C14, chooses `Placed { body, frame }` operands for these reads, but the type does not exist in the code yet.

Speed is not the reason to want it here. Measured in a release build with a ⌀9.8 pin in one hole of a plate:

| Faces of the plate | Move the plate | `contact` at `Aim::Width(1e-6)` |
|---|---|---|
| 7 | 0.07 ms | 3.2 ms |
| 31 | 0.8 ms | 9.9 ms |
| 106 | 3.0 ms | 19.8 ms |
| 406 | 12.7 ms | 65.4 ms |

The move is 2 to 19 % of the query, and moving the pin instead costs 0.05 ms. What a caller cannot do from outside is prove the way between two positions.

An example of the jump, with a cube of 2 mm and a wall 0.4 mm thick that starts 10.3 mm ahead of it. `contact` at positions every 5 mm gives gaps of 10.3, 5.3, 0.3, 2.3 and 7.3 mm. All are clear, and the cube has gone through the wall. At 11 mm it overlaps.

## Proposed

One query in `scx-bodyq`:

`first_contact(a, b, motion, clearance, aim, budget, stop)`

- **Motion of `b`:** a shift along a direction over a length, a turn about an axis over an angle, or both together as a screw. The place on the way is s from 0 to 1.
- **Clearance:** 0 asks for the first touch. A positive value asks for the first place nearer than that.
- **Pairs of faces to leave out:** faces that are meant to slide on one another, such as a guide.

| Answer | Meaning |
|---|---|
| `Clear` | proved: the gap stays above the clearance on the whole way. Gives the least gap as a bracket |
| `At` | the first place as a bracket of s, no wider than the aim, with the nearest points and their faces |
| `Already` | the bodies are nearer than the clearance at the start |
| `Short` | the budget or the precision ended first. Gives how far the way is proved clear |

A known method fits what is there. At a place with a proved gap g, no point of `b` can use up g before it has moved that far. For a shift the speed is known, for a turn it is at most the angle times the distance of the farthest point from the axis. So the way can advance by a safe step, take the gap again and go on. The method is known as conservative advancement, for example in M. Tang, Y. J. Kim and D. Manocha, [Controlled conservative advancement for continuous collision detection of polygonal models](https://doi.org/10.1109/ROBOT.2009.5152234). The lower end of `contact`'s bracket makes the step a proof. Searching the pairs of faces over a range of s at once is the faster way and needs `Placed`. Which one comes first is for the builder to choose.

A way that only grazes, where the least gap equals the clearance, ends as `Short` and names the place. It is never called clear.

## Not part of this

- Paths of a mechanism with several joints. The application splits them into shifts, turns and screws.
- Bodies that bend, and friction.
- Where the bodies intersect after the first contact. `boolean` answers that.

## Acceptance

Lengths in mm.

| Case | Expected |
|---|---|
| Block 3 from a stop, shifted by 5, clearance 1 | `At`, 2 mm on the way |
| The same, clearance 0 | `At`, 3 mm |
| The stop moved 0.2 closer | 1.8 mm and 2.8 mm |
| The cube and the thin wall above, shifted by 20 | `At`, 10.3 mm, and not `Clear` |
| Pin of radius 1 on an arm of 100, turned from 0° to 60° toward a flat wall 50 from the arm's axis, parallel to the arm at 0° | `At`, 29.340582° |
| The same, clearance 0.5 | `At`, 29.012472° |
| Ball of radius 1 shifted by 100 along a wall, 1.001 from centre to wall, clearance 0 | `Clear`, least gap holds 0.001 |
| The same, clearance 0.01 | `Already` |
| Ball of radius 1 along a wall, 1.5 from centre to wall, clearance 0.5 | `Short`, because the gap equals the clearance all the way |
| Pin ⌀9.8 centred in a hole ⌀10, shifted across by 0.2 | `At`, 0.1 mm |

- [ ] Seeded random pairs and motions: a dense sampling of positions never finds a contact before the bracket, and always finds the bodies nearer than the clearance plus the aim inside it.
- [ ] A smaller budget gives `Short` with a proved part of the way, never `Clear`.
- [ ] The motion run backwards from just before the contact is `Clear`.

## Order

It needs `contact` only. The tilted pin in its bore should be fast first, because this query asks for the gap many times.

## Open question

Should `Placed` from C14 come with this issue? The recommendation is yes, but only as far as this query needs it. The numbers above show that the other reads gain little.
