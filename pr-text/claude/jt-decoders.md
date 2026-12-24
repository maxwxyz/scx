scx-jt: decoders for packed segments, integer packets and quantisers

Part of #432 (step 2, first half). Base: `main`. Head: `claude/jt-decoders` at 82edb02e.

**Draft until a maintainer accepts the terms of the JT reference** (#432, #436 decision 6).

## What changes and why

JT files pack their numbers several times over. This adds the decoders as `scx_jt::coding`, modules over plain bytes that need nothing else from the crate:

- `xz`, `lzma`, `check`: the xz container with LZMA2, with CRC32, CRC64 and SHA-256. Everything the container states twice is compared.
- `packet`: arrays of 32-bit and 64-bit integers, stored or in one of the four codecs (`bitlength`, `arithmetic`, chopper, move to front), and the predictors.
- `quantise`, `normal`: numbers and colours held as steps of a range, and packed normals.
- `hash`: the hash a file states for its contents.

No outside crates, no `unsafe`, no panic outside tests. Each decoder stops at the caller's cap on its output, takes memory only as it fills it, and allows eight packets inside one another with the outer one counted.

The branch carries the same crate skeleton lines as #440 (`Cargo.toml`, `layers.txt`, `NOTICE`, epoch list). Only `lib.rs` differs; when both land, keep #440's `lib.rs` and add `pub mod coding;`.

## Not known: whether the codecs read another program's file

No JT file with free terms was found. The reference gives some details only in the listings of its Annex B, which were not read. These are guesses of ours, each in one place:

- bit-length codec (`bitlength.rs`): the first bit says which form a text has (0 for one width, 1 for a changing one); the one width follows in 6 bits, or 7 for 64-bit values; the changing width starts at 0; values are two's complement. A text that is not used up is refused.
- bit order: the high bit of each word first, for every codec. The reference says it for the arithmetic codec.
- packed normals (`normal.rs`): sign bits in the order x, y, z from the high bit; a set bit is a minus.
- move to front (`packet.rs`): any offset outside the window of 16 marks a new value.
- 16-bit values are hashed as bytes, two to a word.
- values set aside in a segment packed as a whole: the count is read twice, as the figure shows it.

What the tests compare with:

| Part | Compared with |
|---|---|
| xz, LZMA2 | files packed by XZ Utils 5.4.5 |
| hash | values from its author's own program, compiled and run |
| check sums | published examples |
| bit-length prefixes | the reference's three examples |
| arithmetic codec | the first four numbers of the reference's worked example; its answer is of exact arithmetic, which 16-bit registers follow only so far |
| quantisers, normals | the range's ends and half a step; the inequalities of Figure 154 |
| everything else in the codecs | **round trips with our own encoders only** |

## What rests on the JT reference

Siemens' JT File Format Reference 10.6, revision D. Page ii permits software that reads JT and interprets it, asks for a copyright notice (in `NOTICE` and the crate docs), forbids copying the document, and grants no patent rights. The code is written from the description; the listings of Annexes B to D were not read. From the reference: the packet layout and the numbers of the codecs (§10.2.1, §10.2.2, Table 65), the predictors (Table 2), the quantiser formula and layouts (§10.2.11, §10.2.12, §10.3.1), the hue's range (Table 67), the two codecs' descriptions (§10.3.2, §10.3.3), and the normals' angles and the numbers of the six parts of an eighth of the sphere (§10.3.4, Figure 154).

Not from it: xz (the public xz format description 1.2.1), LZMA (the public LZMA specification) and the hash (`lookup2.c`, public domain, by the author the reference names in §11.7).

## Patents

The reference names no patent for these codecs. No patent search was made. The parts to look at, should a maintainer want one, are `arithmetic.rs` (arithmetic coding), `normal.rs` (after Deering, SIGGRAPH 1995) and `lzma.rs`.

## Checks that ran

On 82edb02e:

- `cargo clippy -p scx-jt --all-targets -- -D warnings`: passed
- `cargo test -p scx-jt`: 20 passed, among them every cut-off and four changes of every byte of xz files and packets
- `cargo doc -p scx-jt --no-deps` with warnings denied: passed
- `cargo xtask lint-static`: passed

On 11633b5c, which differs from it in one doc comment:

- `cargo metadata --locked`: passed
- by hand, not in the repository: 400 files (73 MB unpacked) packed by liblzma with random settings unpack to the same bytes

Not run: `cargo xtask lint` and `cargo xtask tests` over the whole workspace on this branch, and `cargo nextest`, which is not installed here.
