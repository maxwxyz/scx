scx-p21: read files with many short parameters

Part of https://github.com/tangency-labs/scx/issues/436. Found by the fuzz targets of https://github.com/tangency-labs/scx/pull/498. Base: `main` (`f61b022f77`).

## The fault

`scx_p21::parse` refused a valid file that is dense with short parameters. The smallest one found has 126 bytes and a list of 31 ones, and was refused with `Exhausted(TooMany { what: Params, limit: 31 })`:

```
ISO-10303-21;HEADER;ENDSEC;DATA;#1=A((1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1));ENDSEC;END-ISO-10303-21;
```

The reader allows as many parameters as a text of that length can hold, and reckoned four bytes for each. A parameter takes two: `1,`, or the two parentheses of a list. So scx could also refuse a file it had written itself, although `scx_p21::write` promises `parse(write(x)) == x`.

## What changes

`BYTES_PER_PARAM` is 2, and its comment says why no valid text holds more.

**Memory.** `PEAK_PER_BYTE` promises at most 32 bytes of memory for each byte of text. With the constant alone, dense lists took up to 59 in the measurement below. The promise did not hold before either: a file of `#1=(A((1),(1)));` repeated took 46.6 on `main`. The cause is the room a list reserves: four parameters for a list of one, and double the length for a long one that grows.

`Lexer::push` now decides how a list grows. A list of one parameter gets room for one, and a growing list gets no more room than the rest of the text can fill. The parts of a complex instance keep no spare room. `PEAK_PER_BYTE`, `check_memory` and `Limits` stay as they are, so no caller has to change anything. A compile-time check ties the size of `Param` to the two constants.

Measured with a counting allocator that copies on every growth, outside the repository because it needs `unsafe`:

| Data | `main` | only the constant changed | this change |
|---|---|---|---|
| list of `$` | refused | 48.0 | at most 32.0 |
| list of `(1)` | refused | 56.0 | at most 32.0 |
| list of `((1))` | refused | 58.7 | at most 32.0 |
| `#1=(A((1),(1)));` repeated | 46.6 | 46.6 | 25.6 |

The highest value over 3,810 generated texts was 32.0. 810 of them are lists of a length at or near which the storage grows, the other 3,000 are random, and 1,494 of the random ones were refused partway by a limit.

**Time.** Unchanged within the noise of the measurement: 2.4 ms for `coil_groove_sphere_g1066.step` (510 KB), and 170 to 176 ms at best for a generated file of 17.8 MB, against 171 to 172 ms on `main`.

## A changed expectation

The test `limits` in `crates/scx-p21/tests/grammar.rs` expected a list of 401 `$` to be refused. That is the fault itself, so the assertion is gone. `the_densest_text_is_read` takes its place.

## Tests

- `the_densest_text_is_read`: the 126-byte file is read. A dense file is still refused when it is over the caller's limit on bytes, parameters or memory.
- `lists_of_short_parameters_round_trip`: `parse(write(x)) == x` for five kinds of dense list, and for a file in looser form that scx writes shorter.
- `lists_hold_no_more_than_twice_their_parameters`: the room each list keeps after the read.

All three fail with the parser of `main`.

## Limits

- Instances and records are still counted at 16 bytes each, so a file of nothing but instances like `#1=A();` is refused as before. The comment on that constant speaks of real data, and this change leaves it alone.
- The HEADER can still take more than the promised 32 bytes: 36 for a header full of tiny records, 60 for one full of lines that are skipped. That was so before.

## Checks

All at `6a12a8d350fa8b286e0039033aeb33a9c7bbd0a6`:

- `cargo test -p scx-p21 -j 4`: 136 passed.
- `cargo test -p scx-step -j 4 --no-fail-fast -- --skip coil_groove_tip`: 902 passed, 0 failed, 9 ignored. The two coil groove tip tests were not run.
- `cargo xtask lint`: passed. There was no pin checkout, so the derivation records were not compared.
- Fuzz target `parse` of https://github.com/tangency-labs/scx/pull/498, built with this parser: 935,106 inputs in 7 minutes, no finding. The inputs it had found before are read.

final: `6a12a8d350fa8b286e0039033aeb33a9c7bbd0a6`
