scx-fuzz: the seed with product data builds again

## Problem

`scx-fuzz` does not build on main. c5ee25c7c3 (#420, 2026-12-25) gave `scx_step::write::Part` a `description` and `attributes`, and the seed that scx writes at the start of a run does not set them. The nightly run (`.github/workflows/fuzz.yml`) ends at its first step, so no input is tried.

The package is a workspace of its own, so neither `cargo xtask lint` nor `cargo clippy --workspace` says so.

## Change

The seed sets the two fields, both empty, so its product data is what it was. The lock file gets `scx-bodyq`, which `scx-step` uses since. Nothing else in the package was broken.

## Result

```sh
cargo clippy --manifest-path crates/scx-fuzz/Cargo.toml --all-targets -- -D warnings
```

Before, at c1155d612a:

```text
error[E0063]: missing fields `attributes` and `description` in initializer of `scx_step::write::Part<'_>`
   --> src/seeds.rs:199:16
error: could not compile `scx-fuzz` (lib) due to 1 previous error
```

After: passes without a warning.

## Not changed: CI

A break like this will go unseen again until the night. That is a decision on record (12-25, PF8882, #498): the targets run every night "and never for a push or a pull request", with "branch CI does not build it" named as what speaks against it. So this change leaves CI alone. The lint job already checks one lock file of a separate workspace (PF7075). A `cargo check --manifest-path crates/scx-fuzz/Cargo.toml --all-targets` beside it would find this without running a target, if you want it.

## Checks

At 7d0e793b6f, on main c1155d612a:

- `cargo clippy --manifest-path crates/scx-fuzz/Cargo.toml --all-targets -- -D warnings`: passed.
- `cargo test --release --manifest-path crates/scx-fuzz/Cargo.toml`: 11 passed, 0 failed.
- `cargo run --release --manifest-path crates/scx-fuzz/Cargo.toml -- run --seconds 120 --seed 560`: all four targets ran, 365,627 inputs, no findings.
