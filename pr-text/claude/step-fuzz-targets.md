Fuzz targets for the STEP readers, in a workspace of their own, run every night

Part of https://github.com/tangency-labs/scx/issues/436 (decision 7: fuzz targets, in a workspace of their own, run on a schedule). Base: `main`, `f61b022f77` is merged in.

## What changes

`crates/scx-fuzz` is new. It changes copies of our own test files, gives them to the readers and keeps every input that panics, ends the process, does not come back, takes too much memory or breaks a rule.

| Target | What it runs | What must hold as well |
|---|---|---|
| `parse` | `scx_p21::parse` | what it reads, written and read again, is the same exchange |
| `import` | `scx_step::import`: the read and the build of every body | |
| `pmi` | `scx_step::pmi::read` and the counts beside it | |
| `rewrite` | `import`, `write_bodies`, and the read of what that wrote | the text is read as the exchange written, with a body in it and none skipped |

**Limits for each input:** 64 KiB, 512 MiB of memory for the process, 2 MiB of stack. `parse` and `pmi` have 5 s. `import` and `rewrite` get their stop flag set after 10 s and must come back within 10 s more. When the time of a run is over, no new input starts, and the one still running keeps its own time.

**No fuzzing tool from outside.** The harness is our own code (Apache-2.0) on the standard library, with no `unsafe` and on the pinned toolchain, so there is no outside licence to review. The price: it does not measure which code an input reaches. It keeps an input to change further when the reader's answer (errors, warnings, skips, notes) holds something new. A tool that measures coverage would find more for the same time. It would be an outside crate and go through the review of `docs/01-architecture.md` §1.6.

**Seeds:** 42 files of `crates/scx-step/tests/data/`, listed by name in `src/seeds.rs`, and one block with product data that scx writes at the start, as no test file holds any. `curve_warnings_block.step` is left out because its part comes from another project's data set.

**Workspace:** the crate is in the root `exclude`, with its own `Cargo.lock`. The root lock file and the members are unchanged.

**`layers.txt` and `cargo xtask layers`:** a `[fuzz]` class. A fuzz crate may use the libraries, and a test kit for its tests. Nothing may depend on it, and it is never published. `external::approves` already refuses it every outside crate, so it needs no rule of its own there.

**Schedule:** `.github/workflows/fuzz.yml` runs at 03:23 UTC every night and when started by hand, never for a push or a pull request. It has `contents: read` and no secrets. It runs Clippy and the harness's tests, then the four targets side by side for 15 minutes each. A run with findings fails and keeps them for 30 days as the artifact `fuzz-findings`. A cancelled run keeps what it has found so far.

## Run a finding again

```sh
cargo run --release --manifest-path crates/scx-fuzz/Cargo.toml -- replay parse FILE
cargo run --release --manifest-path crates/scx-fuzz/Cargo.toml -- reduce parse FILE small.step
```

A run counts only what it found itself; findings of earlier runs stay in the directory. `replay` names the finding. `reduce` leaves out records, then tokens, while the finding stays the same. `crates/scx-fuzz/README.md` says how to start a run and how to turn a finding into a test of the reader's crate.

## Found while fuzzing

Nothing here is changed by this pull request.

**1. `scx_p21::parse` refuses a valid file with many short parameters.** Fixed in https://github.com/tangency-labs/scx/pull/501. This file of 126 bytes is refused with `Exhausted(TooMany { what: Params, limit: 31 })`. With 30 ones in the list it is read.

```
ISO-10303-21;HEADER;ENDSEC;DATA;#1=A((1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1));ENDSEC;END-ISO-10303-21;
```

Cause: `Limits::for_text` (`crates/scx-p21/src/parse.rs:146`) allows one parameter for each `BYTES_PER_PARAM` bytes of text. That constant is 4 (line 63), and its comment calls it the fewest bytes a parameter takes, with `1,` as the example, which is 2. It also breaks `parse(write(x)) == x`, which `scx_p21::write` promises: a file just under the limit is written shorter and then refused. That is how the target found it.

**2. Some small files take half a minute to build.** This is no hang: each call came back once its stop flag was set. In `crates/scx-step/tests/data/spindle_pin_end_in_halves.step` (2.9 KB, read in 0.1 s), change one number:

```
#15=CARTESIAN_POINT('',(0.3500000000000000,3.141592653589793,0.));
```

`scx_step::import` with the default options then takes 25 s and refuses the body with `SignUndecided`. The time goes into `scx_mass::volume_sign` (`crates/scx-mass/src/enclose.rs:3514`), called when the body is finished. It refines as far as it may and still cannot tell the shell's volume from zero.

## Limits

- The first finding makes every nightly run fail until https://github.com/tangency-labs/scx/pull/501 has landed.
- The workflow has not run on GitHub yet: a schedule and a start by hand both need the file on the default branch. Its Clippy, test and run commands ran locally.
- Anyone who can read the repository can download the artifact. For a public repository, a finding that matters for security would be public too.
- CI for pull requests does not build this crate. A change of the readers' interface that breaks it shows in the next nightly run.
- `rewrite` writes the bodies without their product data.
- The memory limit needs `/proc/self/status`, so it holds on Linux only.

## Checks

At `32d42c7ed31ba0fb3944ed69989f9164f53097ae`:

- `cargo test --release --manifest-path crates/scx-fuzz/Cargo.toml`: 11 passed. They cover that a panic, a stack overflow, an endless loop, too much memory and a broken rule are each noticed, that every seed is read, that the last input of a run is watched to its end and none starts after the time, and that a run counts only its own findings.
- The three tests of the watch passed 40 times in a row with 16 busy processes beside them on 4 cores. With the line taken out that holds a worker whose input was given up, the test for it failed 40 times out of 40.
- `cargo clippy --manifest-path crates/scx-fuzz/Cargo.toml --all-targets -- -D warnings`: clean.

At `98e74447cb03eb62ec9397fc902a121d8eee5fa2`; only a test has changed since:

- `scx-fuzz run --seconds 120 --seed 6`, the four targets side by side on 4 cores: `parse` 179,224 inputs, `import` 7,496, `pmi` 129,745, `rewrite` 4,231. One finding, the first above.
- `cargo xtask lint`: passed. There was no pin checkout, so the derivation records were not compared.

At `73bfbdc0df938adee670a959988c572c5a98c339`, before the review:

- `scx-fuzz run --seconds 900 --seed 4`, the four targets side by side on 4 cores:

  | Target | Inputs | Findings | Stopped by their flag |
  |---|---|---|---|
  | `parse` | 2,130,642 | 1 (the first above) | has none |
  | `import` | 37,538 | 0 | 7 |
  | `pmi` | 805,583 | 0 | has none |
  | `rewrite` | 19,508 | 0 | 8 |

- `cargo test -p xtask -p scx-epoch`: 82 and 8 passed. Neither crate has changed since.
- `python3 -m unittest discover -s .github/scripts -p 'test_*.py'`: passed.

final: `32d42c7ed31ba0fb3944ed69989f9164f53097ae`
