scx-blend: `blend_between` rounds with other sections than the circle, and by the width of the chord

Part of #610. Builds on #3235, on the round between a tapered boss and a flat wall and on the one beside a side of several faces: only the last commit is new here.

## Problem

`blend_between` built the circle only. A flat face between the two contacts, a conic, a smooth section or a size given by its chord was refused (`BetweenError::Section`, `BetweenError::SizeKind`).

## Change

Between two straight bosses, or one and a flat wall along its axis, every section a face blend knows is built, in front and behind each its own.

- **The ball stays.** It decides the contacts, whatever the section: a section is drawn between them, tangent to the walls there where it is a smooth one. So the contacts don't move when only the section is changed.
- **`Section::Chord`** is a plane between the two contact lines.
- **Conics and smooth sections** take the curve the edge blend draws between the same two walls. Its face is that curve moved along the axis, with the tangent planes of the walls at both contacts.
- **`Size::ChordWidth`** finds the ball whose contacts lie that far apart.
- **What must be left between the two rounds** is measured between the curves themselves, not between the balls: a flat section lets a filling stand that a circle would cut through, and the other way round.
- Asks that name one gap twice are told apart by size, kind of size and section.

## Expected and measured

The area between the walls and the two contacts is closed form; the section's own part comes from its definition (chord: none; conic of the shoulder `rho`: the integral of the rational quadratic; smooth sections: the area below the curve as the edge blend defines it, integrated in the test). Volumes in mm³.

| Shape, 30 high | Sections in front and behind | Expected | Main | Now |
|---|---|---:|---|---:|
| Bosses of 15 and 10, 35 apart | chord, balls of 10 | 5420.816675 | refused | 5420.816675 |
| The same | conic of 0.6, balls of 10 | 2038.969384 | refused | 2038.969384 |
| The same | chord, ball of 10, in front, conic of 0.6, ball of 12, behind | 4154.147616 | refused | 4154.147616 |
| Bosses of 15, 40 apart | conic of 0.375, which is the arc of a ball of 10 there | 3748.963723 | refused | 3748.963723 |
| The same | curvature continuous, balls of 10 | 4624.603321 | refused | 4624.603321 |
| The same | third order, balls of 10 | 4171.302513 | refused | 4171.302513 |
| Boss of 15, a flat wall 25 from its axis | chord, balls of 10 | 12340.757278 | refused | 12340.757278 |
| The same | chords of balls of 12 and 20 | 20261.112220 | refused | 20261.112220 |
| The same | conic of 0.7, balls of 10 and 12 | 5089.511069 | refused | 5089.511069 |

- **Agreement.** Chords, conics and circles agree with the closed form to 1e-9 of the volume, smooth sections with their own definition to 1e-7. The filling with the conic that is the ball's own arc has the volume of the round one.
- **Contact with the walls.** 0.02 mm from its contact, a section's distance to the wall grows with the power 2.00 for circles and conics, 3.03 for curvature continuity, 4.19 for the third order and 4.87 for the fourth. The powers go to 2, 3, 4 and 5 towards the contact.
- **At random.** 60 gaps with circles, chords and conics of 0.05 to 0.9: 59 are built with the closed form's volume, 1 is refused by name.
- Every body passes the full check. A smooth section is tangent to both walls along its edges, a chord isn't meant to be.

## Decisions

- **The section's curve is the edge blend's.** One definition for the same name, so a round between two walls and one over their edge look alike.
- **Only between two straight bosses, or one and a flat wall along its axis.** Between two flat walls, beside a side of several faces, between tapered or free-form walls and with a varying radius another section than the circle keeps its refusal, and nothing builds a circle in its place. The first two could follow, as their fillings are straight too.

- **Smooth sections beside round walls.** The weight of `Fullness::EqualArea` comes from the angle between the walls alone, as in the edge blend. Beside round walls the section then doesn't have the round's area: 4624.6 mm³ against 3749.0 for the bosses of 15. I kept the one definition.

## Limits

| Case | Refusal |
|---|---|
| Another section between two flat walls, beside a side of several faces, beside tapered or free-form walls, or with a varying radius | `Section` |
| `Size::ChordWidth` there | `SizeKind` |
| A section flatter than the body's resolution, or one the walls don't admit | `Section` |
| `Fullness::MiddleRadius` | `Section`: the search for its weight takes the radius to fall while the weight grows, which isn't so beside a round wall. The edge blend refuses it too, that is an issue of its own |
| A chord wider than any ball reaches | `TooLarge` or `NoBall` |
| An end that is not a level plane under a conic or smooth section | `EndNotSquare` |
| Sections that leave no material between them | `RollsThrough` |

## Checks

On commit `COMMIT`:

- `cargo xtask lint`
- TESTS

The rest of the workspace is left to CI.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
