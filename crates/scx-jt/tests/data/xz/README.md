# xz files for the decoder's tests

Written for scx. The bytes in them are made by `text` in `../../coding_xz.rs`; there is no
other content. They were packed by XZ Utils 5.4.5 (liblzma 5.4.5) through Python's `lzma`, and
`four_blocks.xz` by `xz --block-size=6000`, so the decoder is tested on another program's
output. The settings of each are in the test that reads it.
