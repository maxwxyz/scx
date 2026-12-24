scx-step: three corrections to what an import names as unused

Follows https://github.com/tangency-labs/scx/pull/459, which has to land first: this branch starts at its head `2dfe6b12`.

## What changes

Three review findings on the warnings `ImportWarning::Unused`. No geometry changes, and nothing public does.

- A construction plane was not reported where a face lying on it is listed by itself and a body that was read has that face. What a body of the read is made of is now taken out before the search for what a record holds.
- A listed `PCURVE` and its listed two-dimensional curve gave two records. The search now goes through the `DEFINITIONAL_REPRESENTATION` between them, and they count as one.
- A standard the PMI read takes from a `DOCUMENT_FILE` or `DOCUMENT_WITH_CLASS` was reported as an unused document. Any document that stands for a product is used now, as in the PMI read.

Part of https://github.com/tangency-labs/scx/issues/427

## Review findings

- 5050783818: fixed in `c0c70970`. Used records are taken out before `held` is computed; construction geometry stays in, used or not.
- 5050791054: fixed in `098ed31f`. `DEFINITIONAL_REPRESENTATION` is one of the kinds the search goes through. The other known kinds were gone through as well: a point on a curve or surface only lies on it and does not hold it.
- 5050791058: fixed in `a9980f3d`. The document of a `DOCUMENT_PRODUCT_EQUIVALENCE` may be any kind of the documents group, also as one part of a complex instance.

Each has a test that fails without its fix.

## Checks

final: `a9980f3d44d91ad243ce7a5e2d93304e565e86db`

All on `a9980f3d`, with the NIST files in `SCX_CORPUS_CACHE`, all passed:

- `cargo xtask lint` (conflicts, format, Clippy, layers, headers)
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test -p scx-step`, run in parts, `coil_groove_tip_chamfer` and `coil_groove_tip_feet` included: 856 passed, 0 failed, 11 ignored (none of the ignores is new)
- `cargo test -p scx-p21`: 120 passed, 0 failed
- `cargo test -p scx-iges -p scx-cadir`: 89 passed, 0 failed
- `cargo metadata --locked` and the script tests in `.github/scripts` (32)

The groups of the 33 NIST files and of the 123 STEP files in the repository are the same as on `2dfe6b12`.

Not run: the tests of the other crates, and CI.
