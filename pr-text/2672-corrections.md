# Corrections on top of e6905c3e50

Four commits, in this order. Numbers measured with a tolerance of 0.004 mm.

| Commit | What it does |
|---|---|
| `6147965ebd82e1d7ff3500e1c2a4e5dd8defbc78` | Sections of any degree and any scale of weights are compared right |
| `5111515f74acd6f66c79d1eb84066f333ed1735b` | The 12 lofts main builds right are built |
| `221cc920f4727f25cd5971bedfe0f294c104d31d` | A bar along a rail that climbs round a corner stays upright |
| `f58d3a8dee5541854c5210f17b584bad08d0865a` | Question 3: a rail that goes round the sections or along their side is followed |

## The 12 lofts main builds right

They are built now, on this branch. It needs no joint with a speed of its own on each side. Beside a straight run or a bend, a point of the section goes on from a row at three times the speed of either side at most, and the next row on the straight run has the way of the run again. So the inner side slows in the bend as the rail asks, and does not run back.

Measured on the same 1996 rails as before, 5988 lofts:

| | Before | Now |
|---|---:|---:|
| Refused with `loft_passes_through` | 55 | 2 |
| Of these, main right and with room | 12 | 0 |
| Lofts with a wall that runs back along the way | 173, by up to 0.02 mm | 8, by at most 0.0004 mm |

The two left are one rail whose inner side does fold. Of the lofts built before, all are built. 65 are closer to the shape drawn by hand, one is 0.023 mm off it instead of 0.009, all others are as they were.

## Rails that climb

Right: a bar 10 by 10, 30 long on both sides of a corner, its rail 20 mm up on the way, was up to 41 % too large at a corner of 60 degrees and up to 81 % at 90, and nothing said so. With the third commit, 144 such lofts (corners of 10, 30, 60 and 90 degrees, sharp, as an arc and as chords, 2 and 20 mm up and down) are all built. With a sharp corner each has the right volume. Round an arc they are within 0.02 % up to 30 degrees, 0.07 % at 60 and 0.29 % at 90. Before, 3 of them were refused, and the rest were off by up to 178 %.

## Question 3: a rail beside the section it was laid in

Volume before and after, 30 mm on both sides of a sharp corner:

| Rail | Right volume | 10° | 30° | 60° | 90° |
|---|---:|---|---|---|---|
| Bar, 0 to 3 mm up its side | 6000.000 | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % |
| Bar, 4 mm under the middle to 4 above | 6000.000 | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % | refused, `loft_rail_off_section` → 0.0000 % |
| Pipe, 95 to 85 degrees round it | 4706.412 | +1.1 % → 0.0000 % | +9.7 % → 0.0000 % | +34.5 % → 0.0000 % | +60.2 % → 0.0000 % |
| Pipe, 0 to 90 degrees | 4252.313 | -25.6 % → 0.0000 % | -24.3 % → -0.0002 % | -22.1 % → -0.0014 % | -19.4 % → -0.0051 % |
| Pipe, 0 to 120 degrees | 3926.991 | -39.3 % → 0.0000 % | +39.7 % → +0.0001 % | +97.4 % → -0.0011 % | +153.5 % → -0.0048 % |
| Pipe, 0 to 150 degrees | 3548.145 | +6.4 % → refused, `loft_turn_undecided` | +28.1 % → refused, `loft_turn_undecided` | +76.5 % → refused, `loft_turn_undecided` | +125.3 % → refused, `loft_turn_undecided` |

What was wrong, and what the last commit does:

- **On top of the pipe or under it the corner was not seen.** The way from the rail to the middle says little there. The planes of the sections do: where the rail turns about their axis as far as they do, but for half of it, it is followed.
- **The section laid in was not on the rail.** The two sections brought to the mitre run through the rail at different places of theirs, and what is halfway between passes beside it. It is now turned as far between them as it is on the way, and put on the rail. Where on it the rail is goes by length, so a seam elsewhere gives the same solid.
- **The mitre was between the rail's ways.** The pipe goes another way than a rail that goes round it. The mitre is now between the sections' own ways. Without that the pipe was out of round by 0.05 mm beside the mitre for a rail that goes 10 degrees round.

This is all #3438 asks for: its rails (90 to 100, 90 to 92 and 95 to 85 degrees), the same under the pipe, a corner to the right, outlines and curves, are in the test `a_rail_that_goes_round_its_pipe_is_followed`. It also holds the pipe round to 0.012 mm (measured: 0.0097 for a rail that goes 120 degrees round, 0.001 for 30), each with the circles' seams in three places.

The 5988 lofts after it: every loft that was built is built, and none comes out other than with the first three commits. 17 that were refused with `loft_turns_within` are now refused with `loft_turn_undecided`: their sections are matched so that the rail comes out on the far side.

## The two new remarks

- 5098872372: right, the products of two sections of degree 29 or more could not be compared, and each share is now told from the one before it instead of from whole binomials (`products_are_told_to_the_highest_degree`, `sections_of_a_high_degree_are_told_apart`, in `6147965ebd82e1d7ff3500e1c2a4e5dd8defbc78`).
- 5098872380: right, very small weights gave products of zero, and each piece now takes its weights by the largest of them (`sections_of_other_weights_are_told_apart_by_their_points`, now also with 1e-200 and 2e-200, in `6147965ebd82e1d7ff3500e1c2a4e5dd8defbc78`).

## What is left

- **A rail that goes far round the pipe at a small corner** is still read as if there were no corner, and nothing says so. The pipe is then too thick or too thin. Measured with circles of radius 5, the rail about eight places round the pipe and corners from 0.5 to 60 degrees:

  | The rail goes round by | Legs of 30 mm: wrong up to a corner of | Worst | Legs of 10 mm: wrong up to | Worst |
  |---:|---:|---:|---:|---:|
  | 10° | right from 0.5° on | | right from 0.5° on | |
  | 30° | 1° | 1.8 % | 4° | 3.4 % |
  | 60° | 5° | 8.5 % | 16° | 9 % |
  | 90° | 10° | 16.4 % | 60° and maybe more | 29.7 % |
  | 134° | 20° | 30.4 % | 60° and maybe more | 31 % |

  With legs of 30 mm main is wrong at every corner I tried, and none of the values here is worse than main's. An issue of its own describes it with exact shapes.
- **More than 135 degrees round the pipe past a corner** is refused with `loft_turn_undecided`: the rail does not say which way round it goes.
- **Two sections laid in at the two ends of one chord of a drawn arc** are taken as standing on a straight run, square to it. With a section given within half a millimetre behind a tight arc of many chords that can be refused as `loft_turns_within`. None of the 5988 lofts is such a case.

## Checked

On `f58d3a8dee5541854c5210f17b584bad08d0865a`:

- `cargo xtask lint`: passed
- `cargo test -p scx-make --test all loft_`: 579 passed, 2 ignored
- `cargo test -p scx-make --lib rail_turns`: 11 passed
- the 5988 lofts and the two series above, with programs that are not part of the commits

The rest of the workspace is left to CI.
