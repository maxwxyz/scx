scx-blend: `blend_between` rounds with other sections than the circle, and by the width of the chord

Closes #610. Builds on #3235, on the round between a tapered boss and a flat wall and on the one beside a side of several faces: of the changes only the last one is new here, and a merge brings the correction of the payment for faces across a rim. All of it stands on 0.6.0.

## Problem

`blend_between` built the circle only. A flat face between the two contacts, a conic, a smooth section or a size given by its chord was refused (`BetweenError::Section`, `BetweenError::SizeKind`).

## Change

Between two straight bosses, or one and a flat wall along its axis, the flat section, conics and the smooth sections of equal area and with one peak are built, in front and behind each its own.

- **The ball stays.** It decides the contacts, whatever the section: a section is drawn between them, tangent to the walls there where it is a smooth one. So the contacts don't move when only the section is changed.
- **`Section::Chord`** is a plane between the two contact lines.
- **Conics and smooth sections** take the curve the edge blend draws between the same two walls. Its face is that curve moved along the axis, with the tangent planes of the walls at both contacts.
- **`Size::ChordWidth`** finds the ball whose contacts lie that far apart.
- **What must be left between the two rounds** is measured between the curves themselves, not between the balls: a flat section lets a filling stand that a circle would cut through, and the other way round.
- Asks that name one gap twice are told apart by size, kind of size and section.

## Expected and measured

The area between the walls and the two contacts is closed form. The section's own part comes from its definition: none for a chord, a closed form for a conic. For the smooth sections of equal area it was worked out apart from the kernel to 40 digits, from the definition and the walls' own circles. Volumes in mm³.

| Shape, 30 high | Sections in front and behind | Expected | Main | Now |
|---|---|---:|---|---:|
| Bosses of 15 and 10, 35 apart | chord, balls of 10 | 5420.816675 | refused | 5420.816675 |
| The same | conic of 0.6, balls of 10 | 2038.969384 | refused | 2038.969384 |
| The same | chord, ball of 10, in front, conic of 0.6, ball of 12, behind | 4154.147616 | refused | 4154.147616 |
| Bosses of 15, 40 apart | conic of 0.375, which is the arc of a ball of 10 there | 3748.963723 | refused | 3748.963723 |
| The same | curvature continuous, balls of 10 | 4624.603321 | refused | 4624.603321 |
| The same | third order, balls of 10 | 4171.302513 | refused | 4171.302513 |
| The same | fourth order, balls of 10 | 4035.314659 | refused | 4035.314659 |
| Boss of 15, a flat wall 25 from its axis | chord, balls of 10 | 12340.757278 | refused | 12340.757278 |
| The same | chords of balls of 12 and 20 | 20261.112220 | refused | 20261.112220 |
| The same | conic of 0.7, balls of 10 and 12 | 5089.511069 | refused | 5089.511069 |
| The same | curvature continuous, balls of 10 | 8782.644502 | refused | 8782.644502 |

- **Agreement.** All agree to 1e-9 of the volume; the unimodal section, which is checked against its own curve, to 1e-7. The filling with the conic that is the ball's own arc has the volume of the round one.
- **Contact with the walls.** A section of contact order `n` leaves a wall as the power `n + 1` of the way. The powers were read 0.05 mm from both contacts for the three orders and three pairs of walls and are those of the calculation apart from the kernel to 0.001, such as 3.063, 4.361 and 4.611 between two bosses of 15. There the calculation gives 3.007, 4.057 and 4.970 at 0.005 mm. Circles and conics leave with the square.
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
| `Fullness::MiddleRadius` | `Section`: the search for its weight takes the radius to fall while the weight grows, which isn't so beside a round wall. The edge blend refuses it too, see #3573. This change takes the curve from the same function, so mending it there should serve here as well; I haven't tried that |
| `Fullness::LeadIn`, and `Size::Touches` that goes with it | `Section`, `SizeKind`: it is drawn to where two flat walls would meet, so beside a round wall it misses the circle it is asked to touch. The edge blend refuses it there too |
| A chord wider than any ball reaches | `TooLarge` or `NoBall` |
| An end that is not a level plane under a conic or smooth section | `EndNotSquare` |
| Sections that leave no material between them | `RollsThrough` |

## Checks

On commit `797670fd121ce3d57cb307669a34669fe0b2822d`:

- `cargo xtask lint`
- all 224 tests of `blend_between` in `scx-blend`, the modules `between_*`, 13 of them new in `between_sections`: all pass

The rest of the workspace is left to CI.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
