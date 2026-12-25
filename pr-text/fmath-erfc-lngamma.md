scx-num: `erfc` and `ln_gamma`, correctly rounded (#522)

Part of #522 and #526.

## Problem

The failure rates of a tolerance study need two functions that `scx_num::fmath` does not have. The share of a normal process outside a limit is `erfc(z / √2) / 2`, and `1 - erf` in doubles is 0 from about 5.9 on. The confidence limits of a count of failures need `ln(n!)`, which is `ln_gamma(n + 1)`. The platform's libm gives other bits on other systems.

## Change

`fmath` gains `erfc` and `ln_gamma` (`ln |Gamma(x)|`), correctly rounded as every function there. No existing function and no existing pinned bit changes.

- **Fast path.** Double-double with a proven error bound and a rounding test. `erfc` takes the series of `erf` below 1/2, and from there `e^(-x²)` times a table of Taylor series. `ln_gamma` takes a series about 2, the recurrence below 16 and the Stirling series from 16.
- **Accurate path**, where the test does not decide: the same value in 192 bits, then in 512, with a bound and a test of its own. For `x ≤ -1/2` `ln_gamma` goes there at once.
- **Special values** as in C99: `erfc(-∞) = 2`, `erfc(∞) = 0`, `ln_gamma` is `+∞` at 0, at the negative integers and at ±∞, and `+0` at 1 and 2. A NaN gives `f64::NAN`.
- `docs/research/70-fmath-correct-rounding.md` holds each bound (4.2b) and what is known of halfway points (5).

The tables are computed with `mpmath`. CORE-MATH's code was not used. Its lists of worst cases are (MIT, stated in its `LICENSE` and in the header of each file, commit `441f0ee772d5`): `tests/data/core-math/erfc.wc` and `lgamma.wc` hold 1,000 inputs each, with their headers.

## Is the correct rounding proved?

Each value returned after a passed rounding test is proved: every number within the error bound rounds to that double. One thing is different from the other functions. For those a theorem excludes a result halfway between two doubles, or such results are decided exactly. For `erfc` and `ln_gamma` we know of no such theorem. That the accurate path always decides rests on CORE-MATH's search for the nearest cases:

| | nearest to a halfway point, relative to the value | decided from |
|---|---|---|
| `erfc` | 2^-113, at `0x1.32cf39dceda5ap-16` | 2^-119 (192 bits), 2^-439 (512 bits) |
| `ln_gamma` | 2^-118.05, at `0x1.129b17eed6bebp+579` | 2^-143 (192 bits), 2^-463 (512 bits), of max(\|value\|, 1) |

The docs of the module say this too.

## Result

| Case | Expected | Measured |
|---|---|---|
| `erfc(1)` | 0.157299207050285 | 0.15729920705028513 |
| `erfc(5)` | 1.53745979442803e-12 | 1.537459794428035e-12 |
| `erfc(2.4/√2)/2` | 0.0081975359245961 | 0.008197535924596136 |
| `ln_gamma(1/2)` | 0.572364942924700 | 0.5723649429247001 |
| `ln_gamma(10001)` | 82108.9278368144 | 82108.92783681436 |
| 0, ±∞, NaN, negative integers, underflow | C99's values | the same, to the bit |
| `ln_gamma` at the edge of overflow | finite up to 2.5599833278516383e305 | `f64::MAX` there, `∞` at the next double |
| CORE-MATH's 1,000 worst cases of each (`tests/fmath_worst.rs`) | 0 misrounded | 0 |
| All of CORE-MATH's `erfc.wc`, 118,638 inputs | 0 misrounded | 0 |
| All of CORE-MATH's `lgamma.wc`, 1,618,159 inputs | 0 misrounded | 0 |
| Random and boundary inputs against interval references (`tests/fmath.rs`) | correctly rounded | all |
| Same bits on every platform (`tests/fmath_pin.rs`) | the same | x86-64 and wasm32-wasip1 agree |

Time per call, release build, one machine under other load, so only its order counts: `erfc` 90 to 150 ns, `ln_gamma` 200 to 280 ns up to 16, 40 to 60 ns above, about 43 µs for `x ≤ -1/2`.

## Limits

- `ln_gamma` below -1/2 is slow, as it always takes the accurate path. The counts of a tolerance study are positive.
- If no precision decided, the 512-bit value would be rounded as it is. No input known does that.
- The sign of `Gamma(x)` for negative `x` is not returned.

## Checks

At 5c10b47c01, on x86-64 Linux:

- `cargo test -p scx-num -p scx-testkit`: 805 passed, 0 failed, 19 ignored (slow sweeps that were ignored before).
- `scx-num`'s library tests and `fmath_pin` on wasm32-wasip1 under wasmtime 51: 371 passed, 0 failed.
- The full `erfc.wc` and `lgamma.wc` against the references of `scx-testkit`, by a program outside the repository: at c289cbe2da, since which only comments of the two functions changed.
- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`: passed at 344c20e0c7. After it only comments, notes and tests of `scx-num` changed. `cargo clippy -p scx-num --all-targets -- -D warnings` and `cargo xtask lint-static` passed at 5c10b47c01.
- `cargo xtask tests` did not run to its end on the 4 cores here. The crates it had finished, or that ran alone, are green:
  - At 344c20e0c7, the integration tests of 23 library crates: 5,622 passed, 0 failed.
  - At 5c10b47c01 merged with the pull request for the tolerance chain (d956ca1328), all tests of 20 crates that use `scx-algo` and the library tests of `scx-blend`: 18,206 passed, 0 failed. The 34 other library crates, at the same state: 5,925 passed, 0 failed.
  - The integration tests of `scx-blend`, at the same state: 4,026 of 4,107 passed, 0 failed, 78 are ignored in the repository. Three of `two_rotated_boxes` need more memory than the 15 GB here allow.
  - Left to CI: those three, and the tools (`scx-lab`, `scx-difftest` and the like).

No row in `docs/04-decisions.md`: the ruling is the maintainers'.
