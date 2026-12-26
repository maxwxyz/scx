# Replies to the review notes on PRs 679, 680 and 681

## PR 679, comment 5061323906 (`crates/scx-step/src/pmi/placements.rs`)

Correct: the replay had a room of its own and left out the records before the dimension, so the ends of
one the read skips as `TooManyItems` counted as used and no warning named them. `placed_ends` now runs the
read itself and takes only the ends of the dimensions it returns, so there is no second rule that could
differ. `the_ends_of_a_dimension_there_is_no_room_for_are_unused` shows it: behind 80 sizes on a feature
of 1000 items the dimension is skipped and its two ends are named as unused, behind 60 it is read and
they are not.

## PR 680, comment 5061319696 (`crates/scx-step/src/pmi/losses.rs`)

Correct for b1d567b482, and by its description in comment 8099891223 the maintainer's change settles it:
with the `GPS_FILTER`'s entity in `Loss::Filter`, two filters that differ only in `COUNT_MEASURE(50.)` and
`COUNT_MEASURE(100.)` are no longer equal, so neither is dropped as a repeat. That code was on no public
branch to read; the same field, tried here with b1d567b482 merged, turned a test of these two filters
from one entry to two. No commit for this PR.

## PR 681, comment 5061379842 (`crates/scx-step/src/attributes.rs`, general tolerances)

Correct: the PMI read takes only the item named `tolerance class` of a `default tolerances`
representation, but the attribute read passed over the whole property. Now only the class the PMI read
keeps, the last one where there are several, is left to it, and any other value such as `Ra 1.6` is an
attribute. `what_stands_beside_the_class_of_general_tolerances_is_an_attribute` shows it against what
`pmi::read` returns; the class in an older test had no item name, which the PMI read does not take
either, and has its name now.

## PR 681, comment 5061379844 (`crates/scx-step/src/attributes.rs`, laminate tables)

Correct: a length beside a ply's thickness, or a ratio beside its share, counted as taken before the walk
chose the one it keeps, so a `stock allowance` was in no result and in no list. The walk now tells what it
passed over and the attribute read gives it, with the change to `src/composite` that 310d2fcc13 on
`ci/area-lab-pr681-land-1` has too; a value that is one ply's thickness and passed over for another is
given twice rather than lost. `a_measure_a_table_passes_over_is_an_attribute` shows it.
