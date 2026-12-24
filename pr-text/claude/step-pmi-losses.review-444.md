# PR 444: the review findings

The review has eleven findings, not nine: nine on the code, which are six different faults, and two on the research note. Each was first checked against `271cc866`. All eleven apply. For each of the six faults a test failed at `271cc866` and passes now. The fixes are seven commits on `claude/step-pmi-losses`, `271cc866..6391844b`, without a rebase.

| Finding | Result | Commit | Test (in `tests/write/losses.rs`) |
| --- | --- | --- | --- |
| 5050218645 | Fixed. A read looks at a bounded number of members of shared lists: 16 for each loss it may list. A record past that has one `Loss::More`. | `7e964fad` | `lists_that_many_records_share_are_not_gone_through_for_each`, `many_records_on_what_a_drawing_shares_have_each_loss` |
| 5050218648 | Fixed. The unit basis, disposition and maximum tolerance of a simple instance are read after the inherited attributes. | `10054cb4` | `the_sizes_of_a_simple_tolerance_are_read_after_the_inherited_attributes` |
| 5050218656 | Fixed. The length comes from `PROJECTED_ZONE_DEFINITION` alone; the offset record gives only its `Entity` entry. A simple offset instance still gives both. | `187d6086` | `a_projected_zone_with_an_offset_is_one_projected_zone` |
| 5050232454 | Fixed. Duplicate letters take from the same room as every other loss. Past it, each further datum has one `Loss::More`, as every other record has, and not one for all of them as suggested. | `51637d19` | `datums_of_the_same_letters_are_within_the_bound_of_the_file` |
| 5050232460 | Fixed. The modifiers of a simple instance are read at index 4, for `GEOMETRIC_TOLERANCE_WITH_MODIFIERS` and its subtype with a maximum tolerance, for no other kind. | `ee591c86` | `the_modifiers_of_a_simple_tolerance_are_read_after_the_inherited_attributes` |
| 5050232466 | Fixed, same fault as 5050218645. With a bound on the work and not a cache: it also covers affected planes, datum modifiers, value items and compounds, and takes no memory for a hostile file. | `7e964fad` | as 5050218645 |
| 5050232473 | Fixed, same fault as 5050218648. The area unit is included. | `10054cb4` | as 5050218648 |
| 5050232477 | Fixed. `systems` reads index 4 of a simple `GEOMETRIC_TOLERANCE_WITH_DATUM_REFERENCE`. The simple known kinds are read as before. | `4f1a14ff` | `the_datum_systems_of_a_simple_tolerance_are_read_after_the_inherited_attributes` |
| 5050232482 | Fixed, same fault as 5050218656. | `187d6086` | as 5050218656 |
| 5050232487 | Fixed in the note and in the doc comment of `Read::losses`: an entry is a loss of a record, and `Loss::More` stands for what is past a bound. In the NIST files each zone has one tolerance, so the counts there hold. | `6391844b` | text only |
| 5050232492 | Fixed. The note names `non uniform` (`Zone::Unknown` with `Loss::NonUniformZone`) and the two non-equidistant names (a width with the same loss). | `6391844b` | text only |

## Run time

One zone shared by 4000 tolerances with 4000 `NON_UNIFORM_ZONE_DEFINITION`s, `pmi::read` alone, in the test build: 873 ms before, 10 ms after. Affected planes of one feature 187 to 4 ms, modifiers of one datum reference 116 to 4 ms, a compound of a value 1.7 s to 15 ms. A zone form name of 400,000 blanks on 4000 zones went from 8.3 s to 16 ms; it was trimmed for each record.

Not changed: reading the records themselves goes through a shared datum system or value for each tolerance or dimension, as `main` does. 4000 tolerances on one system of 4000 compartments take 3.6 s (7.0 s before the fix), 4000 dimensions on one value of 4000 items 1.6 s (5.1 s before).

## Checks at `6391844b`

`cargo test -p scx-step -j 4 --no-fail-fast`: 853 passed, 0 failed, 11 ignored (all ignored before the PR). Clippy for the workspace, format and `xtask lint-static` passed. Tests of other crates were not run.
