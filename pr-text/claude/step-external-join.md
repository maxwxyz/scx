scx-step: join external files into one assembly, and write one file per part

Closes #430. Base: `claude/step-external-files` (stacked; that PR lands first).

## What changes and why

**Joining.** `scx_step::external::join` puts files the caller has already read into one assembly. A part that has no body in its own file and names a file that was read gets that file's product, wherever the part is used. The result points into the product trees and copies nothing. `join` matches names from the folder of the file that states them; `join_with` takes the caller's own rule. The kernel still opens no file.

**Writing.** `write::write_files` writes an assembly as a structure file (products and placements, no bodies) and one file per part with bodies. `FileNames::of_parts` makes safe, distinct file names. The structure file names the others as the CAx-IF recommended practices for external references 3.1 (sections 5.2, 6.1, 6.4) say. The files are returned as text.

What cannot be joined is left out and reported once per part, and the rest is kept:

- a file that was not read: the part stays in the tree, placed and empty;
- files that name each other, directly or through others: every name of the loop is reported;
- files nested deeper than 32, more than 32 levels of components across all files, or more than 100,000 instances or 10,000 bodies, the limits a single file already has.

## Decisions

- A part with bodies of its own keeps them and the named file is not joined, so nothing stands there twice. A part with components of its own takes only the bodies of the file's top-level product.
- If a file has several top-level products, the one with the part's number is taken, else the one with its name, else all become components of the part, with a warning.
- If several files of one part were read, the one stated to define its shape is joined, else the first.
- File names passed to `write_files` count from the structure file's folder, must be distinct there (ignoring case and the dots and spaces a name ends with) and stay below it; anything else is refused with `WriteError::FileName`.
- Colours, layers, materials, PMI and validation properties of a part's bodies are in that part's file.

## Limits

- `é` as one character and as `e` with an accent are two names here, though some macOS file systems take them for one file; to treat them as one would need Unicode tables, so a caller that writes there brings names into one spelling first.
- The structure file carries no validation properties for the assembly as a whole.
- `join` works on product trees. The caller builds each file's bodies with `import` as before.
- This overlaps with `claude/step-attributes-write` in `write.rs` and `write/error.rs`. Whichever lands second needs a small merge: the inner write function takes the external file names, and the practices line goes into the file description.

## Review findings

- **5051916277**: Correct, and not changed. Taking both spellings of an accented letter for one needs Unicode's normalization tables, so a new library, which the maintainers have not approved for the kernel. It is stated in the documentation of `FileNames` (`5db86df1`) and under Limits.
- **5051734513**: Correct, fixed in `e4fe8172`. Each letter is taken in its lower, upper and lower case again, so `ß`, `ẞ` and `ss` have one key. A test goes through every Unicode character and finds that all its cases share one key (`every_case_of_every_letter_has_one_key`); the pair is also in `letters_with_several_lower_cases_are_one_name`.
- **5051734509** (the same as 5051738814 on the base PR): Correct, fixed there in `e87a2f20` and merged here. A representation is known by its list of items, so a link to one is none itself. Test: `a_shape_is_a_representation`.
- **5051486807**: Correct, fixed in `5184c935`. Names are compared with each letter in its upper case and that in its lower case, so `Σ`, `σ` and `ς` are one. This also takes `ß` and `ss` for one: a number too many rather than a file overwritten. Test: `letters_with_several_lower_cases_are_one_name`, which failed before.
- **5051486810**: Correct, fixed in `5184c935`. A drive's letter with a colon and a separator is a root like a leading separator, so the folder of the file that names it is not put before it. `C:bolt.stp`, without a separator, stays a name. A file that itself lies at a root (`/a.stp`, `C:\a.stp`) keeps that root for what it names, which was lost before. Test: `a_location_from_a_drive_or_a_root_is_found_as_it_is`, which failed before.
- **5051486812** (the same as 5051434156): Already fixed in `552616fb`. Test: `a_structure_name_that_is_no_file_is_refused_when_written`.
- **5051434156**: Correct, fixed in `552616fb`. A structure name that names no file is not reserved, so the parts still get their names and `write_files` refuses the structure name with `WriteError::FileName { part: None }`. The search for a free name is also bounded by the number of parts. Test: `a_structure_name_that_is_no_file_is_refused_when_written`, which did not end before.
- **5051111509** (the same as 5051087377): Already fixed in `8832c366`. A part with components of its own takes none through any further file. Test: `components_do_not_come_back_through_a_second_file`.
- **5051111513** (the same as 5051087385): Already fixed in `3c9dcade`. Test: `generated_names_are_apart_from_the_structure_files`.
- **5051111515** (the same as 5051087388): Already fixed in `3c9dcade`, by a bound of 200 bytes for the part's name. Test: `generated_names_are_short_enough_in_bytes`.
- **5051087377**: Correct, fixed in `8832c366`. A part with components of its own takes none through any further file. Test: `components_do_not_come_back_through_a_second_file`.
- **5051087396**: Both parts are correct, fixed in `3c9dcade`. Part names are compared from the structure file's folder, without the dots and spaces a name ends with, by one rule for making and for checking names. A file that would be another's folder is refused too. Tests: `a_parts_file_may_not_be_the_structure_file_from_its_folder` and `file_names_that_cannot_be_used_are_refused`.
- **5051087381**: Correct, fixed in `8832c366`. Levels are counted across files; what would stand below level 32 is left out with the new `JoinWarning::ComponentTooDeep`. The limit on files inside files stays. Tests: `levels_are_counted_across_files` and `a_cut_file_is_not_gone_through_at_every_use`. In `files_built_to_grow_without_end_are_cut_and_say_so` a chain of 40 files with one level each is now cut by its levels, one step earlier; the old case is kept with files that add no level.
- **5051087385**: Correct, fixed in `3c9dcade`: names are made and checked by the same rule. Test: `generated_names_are_apart_from_the_structure_files`.
- **5051087388**: Correct, fixed in `3c9dcade`: a part's name gives at most 100 characters and 200 bytes, which leaves room for a number and the extension. Test: `generated_names_are_short_enough_in_bytes`.
- **5051087392**: Correct, fixed in the base PR (`86813f11`), where the cause was, and merged here in `7a1c9848`. `.` and `parts/.` are refused. Test: `file_names_that_cannot_be_used_are_refused`.
- **5051087400**: Correct, fixed in `8832c366`: the test compares the files of the bodies, so an empty result fails.

## Checks

Each case of the issue's table is a test: 6200 mm³ from two bolts and a plate, 200 mm³ with the plate's file missing, three levels in one file each, a loop, a structure in inches with a part in millimetres, and the round trip. The marked names are tested in the first PR.

At `5db86df1`, after `e4fe8172` with the base branch merged at `abf404e9` and one more paragraph of documentation:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_join`: 28 passed. `external_files`: 30 passed. `write`: 61 passed. The unit tests of `scx-step`: 153 passed.
- The whole `scx-step` tests were not repeated at this commit; the whole run is the one at `e4fe8172` below.

At `e4fe8172`, with `SCX_CORPUS_CACHE` set to the fetched `nist-pmi` and `mfcad` files:

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `external_join` (new): 28 passed. `external_files`: 30 passed. `write`: 61 passed.
- The whole `scx-step` tests: all 44 test programs passed, 896 passed, 0 failed, 11 ignored.

Not run: `scx-difftest` tests, and the other crates' tests.

final: 5db86df1
