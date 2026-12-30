# Answers to the review questions (measured on 693a4ac8bf against main 9d933c0baf)

**1. Rails that main builds within 0.2 mm and the PR refuses.** Not zero. Each of the 1996 rails was lofted three times: with no section on its turns, with one on every second turn, and with one on every turn, so 5988 lofts.

| Sections on the turns | Main within 0.2 mm | PR within 0.2 mm | Main within 0.2 mm, PR refuses |
|---|---:|---:|---:|
| none | 160 | 1368 | 11 |
| every second | 432 | 1364 | 40 |
| all | 1139 | 1314 | 164 |

None of the lofts both build is worse in the PR. The 215 by name:

| Name | Lofts | What they are |
|---|---:|---|
| `loft_turns_within` | 201 | The rail turns more tightly than the bar is wide there, so its inner side runs back over itself. Main builds these folded, and says nothing. |
| `loft_passes_through` | 1 | Such a fold too |
| Defect `Pcurve` | 1 | Such a fold too |
| `loft_passes_through` | 12 | **There is room, and main is right.** See below. |
| `loft_end_at_turn`, budget | 0 | |

In the 203 folds the inner side runs back by 0.05 mm or less in 43, by up to 0.5 mm in 66 and by more in 94.

The 12 are wrong refusals: rails 152, 348 and 1478 with a section on every second turn, and 181, 348, 378, 552, 1131, 1199, 1269, 1478 and 1579 with one on every turn. In each a straight run goes into a bend of radius 13 with the bar on the inner side, 10 wide, so the inner side has radius 3. The PR keeps the straight run straight and goes on from it at the same speed. The rail keeps its speed in the bend, but the inner side has to slow to 3/13 of it, and one cubic can't slow to less than about a third without running back. So the skin goes back and forth by 0.01 to 0.1 mm along the inner side, inside the tolerance, and the check for a skin that passes through itself finds it. The refusal is true of the skin and wrong for the loft. 467 of the 513 lofts with such a bend and with room are built. More stations don't help. It needs a joint with a speed of its own on each side, for each point of the section. I will send that as a follow-up.

**2. Budget on a rail of several hundred coarse chords.** Bar 2 x 2, chords 10 long that turn by 3 degrees left and right, work units:

| Chords | Sections given | Main | PR |
|---:|---|---|---|
| 10 | every joint | 13,026 | 15,167 (+16 %) |
| 100 | every joint | 586,470 | 606,917 (+3.5 %) |
| 200 | every joint | 2,192,988 | 2,233,747 (+1.9 %) |
| 300 | every joint | 4,819,497 | 4,880,562 (+1.3 %) |
| 100 | the two ends | refused after 21,184 (`loft_rail_past_station_cap`) | 688,375, right |
| 200 | the two ends | refused after 22,669, same name | 2,604,621, right |
| 300 | the two ends | refused after 24,364, same name | refused after 702,410 (`loft_bend_past_station_cap`) |

Both grow with the square of the number of chords, and that is the skin and the body, not `stands` or `sides`: with every joint given they add 1 to 4 % from 100 chords on. A budget between the two figures runs out in the PR where main just fits, so 1.3 % at 300 chords. The default budget has no limit. The other case is a slight zigzag: with the two ends given and 100 chords that turn by 0.3 degrees main needs 131,812 units for a body with twice the volume, and the PR 799,200 for the right one. Under a budget between those the PR says that it ran out.

**3. A laid in section beside the rail.** You are right, and it is more than the refusal. A pipe of radius 5 with a corner, 30 mm on both sides of it, and a rail that goes round the pipe by 10 degrees on its way, from the side of the pipe on. Volume against the pipe; the rail's chord alone makes the straight runs 0.10 to 0.13 % thinner:

| Corner | Main | PR, curves in space | PR, planar outlines |
|---|---:|---|---:|
| 30 degrees | +63.5 % | refused, `loft_rail_off_section`, section 1 | -0.46 % |
| 60 degrees | +144 % | the same | -0.41 % |
| 90 degrees | +223 % | the same | -0.36 % |

The planar loft isn't checked for it and gets a mitre that is too small by `cos 5°`. With the rail on top of the pipe, from 90 to 100 degrees, the corner isn't seen in either tree, and both bodies are 5, 26 and 48 % too large at the three corners. That one is wrong without a word.

Moving the section on to the rail alone isn't enough. It leaves the mitre too small, so the two sections brought there have to be turned about the rail to where the one between them is first. With both steps the pipe comes out within 0.15 % at all three corners, on both ways to loft it and with the rail on top as well. I don't call that finished yet: a square bar of 10 whose rail slides along its side from -4 to 4 mm then builds too, and at a corner of 90 degrees it is 0.84 % too large. The mitre plane there comes from the rail's direction, and the slide tilts it. The PR refuses that bar by name today (`loft_rail_off_section`), and so it stays until the plane is taken from the way the section goes and not from the rail's.

**4. The row in place of the section.** Right. `reach.meet` in `space.rs` has to go through `rows.named` as well. That is corrected, and the unit test for the names covers `loft_rail_off_section` now.

4 and the three automatic review comments are corrected in commits of their own on top of 693a4ac8bf, 3 follows. None of it is on this branch, so that your review isn't disturbed. It comes as a separate PR.
