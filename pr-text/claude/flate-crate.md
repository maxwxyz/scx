scx-flate: Deflate and zlib data on the standard library, with a limit for the output

Part of #431 (tracker: #436). This is the first of its two pull requests: `scx-xml` is a separate one, and ZIP comes with 3MF.

PRC packs its data with Deflate, and scx has no reader for it. This adds `scx-flate`, a `[base]` crate with no dependencies.

- `inflate` and `inflate_zlib` unpack raw Deflate (RFC 1951) and zlib data (RFC 1950, Adler-32 checked). The caller gives the most bytes the output may take. Memory grows only with bytes that arrived, and damaged data is a typed `FlateError`.
- `deflate` and `deflate_zlib` pack with the fixed codes and a match search. The same input gives the same bytes.

The crate is written from the two RFCs. It is added to the workspace, `layers.txt`, the crate list of `scx-epoch` and the docs.

### Choices to review

- The crate uses the standard library alone, as `docs/research/review-78.md` (finding 15) proposes. Whether to allow outside crates instead is decision 1 of #436.
- Bytes after the stream are not an error. `Unpacked::used` says how many were read.
- `FlateError` has no `kind()`: `ErrorKind` is in `scx-num`, and the issue asks for no dependency. Its doc says which class each variant is.
- Packing always writes one block with the fixed codes. Data without repeats can grow by an eighth, rounded up, and two bytes at most.
- Preset dictionaries are refused. The window size in a zlib header is not enforced.
- `scx-epoch` lists the crate as a kernel crate, since readers will build bodies from its output. This changes the results epoch once.

### Limitations

- Raw Deflate has no checksum, so damage that still reads as Deflate gives wrong bytes without an error.
- Nothing calls the crate yet; PRC (#433) is the first planned user.
- `docs/api` is out of date across the repository, so only the new page and its index row are included.

### Tests

The tests cover streams made by hand for the three block types, Adler-32 of `Wikipedia`, a million zeros stopped at 1,000 bytes with the memory taken checked, every prefix, every flipped bit, random bytes as input, round trips, and the bound on growth (seven bytes that pack to ten).

All runs are finished. On `88e1a4e0`, the head of the branch:

- `cargo test -p scx-flate`: 20 passed
- `cargo fmt --all --check`, `cargo xtask lint-static`, `cargo xtask layers`: passed
- `cargo clippy -p scx-flate --all-targets -- -D warnings`: passed

On `76403bf9` (after it came a row in `docs/05-status.md`, one doc comment, and the test and bound for the growth):

- `cargo xtask lint` and `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test -p scx-epoch -p xtask`: 77 passed
- `scx-flate` builds for `wasm32-unknown-unknown`

Compared with zlib through Python, outside the repository, on `cb4aee44` (only a doc comment of the crate's library code changed since): 5,426 valid streams correct in both directions, and the same verdict on 60,000 damaged ones.

The rest of the workspace's tests were not run locally.
