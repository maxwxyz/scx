scx-step: general tolerances are written and read

Part of #425. Stacked on `claude/step-symbol-texts`.

- `Pmi::general` holds the general tolerances of the dimensions: a standard, a class and a table of values by size, decimal places or significant digits. In the file they are a `default tolerances` representation and its `DEFAULT_TOLERANCE_TABLE` (recommended practice 4.1, section 4.1; ISO/TS 10303-1052).
- `Pmi::overall` holds the geometric tolerances of the whole part, on its `PRODUCT_DEFINITION_SHAPE` (section 6.3). The two in the NIST files, in `ftc_07` and `ftc_10`, were skipped before and are now read.

**Decisions**
- Tolerances of the whole part have a list of their own, because every record of `Pmi::tolerances` has at least one item. They count as geometric tolerances.
- A general tolerance that cannot be read whole is skipped whole, with its cause. Half a table would give a dimension the wrong tolerance.
- A cell with decimal places and no deviations follows Figure 3 of the practice. Rules WR3 and WR4 of the 2014 edition of the module ask a cell for more than that.
- The NIST census test adds the tolerances of the whole part to its sum. Its expected values are unchanged.

**Limits**
- No NIST file has a table of general tolerances, so files made in the tests check that part.
- The issue's own list of checks could not be opened and has not been compared.

**Checks** (e51025ac; the head 812d4835 adds only comments and documentation from the base)
- `cargo test -p scx-step --test write` with the NIST corpus: 77 tests, passed.
- Whole tests of `scx-step` and `scx-pmi-model`, with the NIST corpus: 865 passed, none failed, 11 ignored (none of them new). They include `coil_groove_tip_chamfer` and `coil_groove_tip_feet`.
- `cargo clippy -p scx-step -p scx-pmi-model --all-targets -- -D warnings`: clean.
- `cargo xtask headers`, `layers` and `conflicts`, `cargo fmt --check`: clean (812d4835).
- `cargo clippy --workspace --all-targets`: **still running** (812d4835).
