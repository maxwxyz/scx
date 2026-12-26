# Replies to the review notes on #684

## 5063182196, `crates/scx-check/src/cross/band/crease/halves.rs`

Correct, and fixed in `53ae8ef119`. The slope is now read over the whole strip from the side of
the net to the far end of the pcurve's box, not over the box alone, so the bound also holds for a
pcurve off the side; it is then met with the surface's own range over the box, and that range
alone is used where there is no bound from the side. The new test
`the_heights_of_a_line_off_the_sides_hold_it` puts a line on the crest of a sheet, where the old
bound gave the height 0 instead of 1.

## 5063182184, `crates/scx-blend/src/between.rs`

Correct, and fixed in `ad5dc4f76c`. The straight path now turns the faces and the supports of each
round to the order of its own ask, with the same two functions as the tapered path. The new test
`between_faces::each_ask_may_name_the_sides_in_its_own_order` asks for the two rounds with the
sides swapped in one of them, and failed before.

## 5063182189, `crates/scx-blend/src/between/sheet.rs`

Correct, and fixed in `16b0913c60`. `fitted` and `through` now take the shop with its budget and
stop flag: each pass asks the flag and is charged for the places it reads before it starts, and
`Exhausted` and `Stopped` reach the caller as they are. The new test
`a_fit_is_charged_for_each_pass_and_stops` covers the charge, both refusals and a fit that needs
one pass only.
