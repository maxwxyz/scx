// Written for solidcorex. Apache-2.0.
//! The xz decoder on files another program packed (`data/xz/README.md`).
//!
//! Truth: the bytes that went in, made again here; the container's own check sums are left out
//! of it. Then the cap, every cut-off, and every byte changed.

#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod pack;

use scx_jt::coding::xz::unpack;
use scx_jt::coding::{CodingError, Damage, Unread};

/// The bytes in the files: words and noise, `noise` times in 16 a byte of noise.
fn text(n: usize, noise: u32) -> Vec<u8> {
    const WORDS: [&[u8]; 8] = [
        b"block ",
        b"plate ",
        b"hinge ",
        b"20 x 10 x 5 mm; ",
        b"0123456789",
        b"\n",
        b"bolt M8 ",
        &[0, 0, 0, 0, 0, 0, 0, 7],
    ];
    let mut s = 12345_u32;
    let mut out = Vec::new();
    while out.len() < n {
        s = s.wrapping_mul(1_103_515_245).wrapping_add(12345) & 0x7fff_ffff;
        let r = s >> 16;
        if r % 16 < noise {
            out.push((s >> 8) as u8);
        } else {
            for _ in 0..1 + (r >> 4) % 3 {
                out.extend(WORDS[(r % 8) as usize]);
            }
        }
    }
    out.truncate(n);
    out
}

const CAP: usize = 1 << 23;

const TEXT: &[u8] = include_bytes!("data/xz/text.xz");

#[test]
fn files_of_another_program_unpack_to_what_went_in() {
    let files: [(&str, &[u8], Vec<u8>); 8] = [
        ("lc 3, lp 0, pb 2", TEXT, text(9000, 1)),
        (
            "lc 0, lp 2, pb 0",
            include_bytes!("data/xz/literal_context.xz"),
            text(9000, 2),
        ),
        (
            "lc 1, lp 3, pb 4, SHA-256",
            include_bytes!("data/xz/position_bits.xz"),
            text(9000, 2),
        ),
        (
            "a dictionary of 4 KiB, CRC32",
            include_bytes!("data/xz/small_dictionary.xz"),
            text(20000, 1),
        ),
        (
            "bytes stored plain",
            include_bytes!("data/xz/noise.xz"),
            text(3000, 16),
        ),
        (
            "chunks of 2 MiB",
            include_bytes!("data/xz/long.xz"),
            text(700, 0).repeat(7000),
        ),
        (
            "four blocks with their sizes",
            include_bytes!("data/xz/four_blocks.xz"),
            text(20000, 1),
        ),
        (
            "two streams and zeros between",
            include_bytes!("data/xz/two_streams.xz"),
            text(9000, 1),
        ),
    ];
    for (what, packed, plain) in files {
        let out = unpack(packed, CAP).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(out == plain, "{what}");
        // The cap is on the bytes given: as many are taken, one fewer is refused.
        assert_eq!(unpack(packed, plain.len()).as_ref(), Ok(&plain), "{what}");
        assert_eq!(
            unpack(packed, plain.len() - 1),
            Err(CodingError::TooLarge),
            "{what}"
        );
    }
}

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

#[test]
fn an_empty_stream_and_one_without_a_check() {
    // Python's lzma.compress(b"") and of the text four times over with CHECK_NONE.
    let empty = "fd377a585a000004e6d6b446000000001cdf44211fb6f37d010000000004595a";
    assert_eq!(unpack(&bytes(empty), 0), Ok(Vec::new()));
    let none = "fd377a585a000000ff12d9410200210116000000742fe5a3e0006b00215d0020880846c3ad1a0d78                997335fe74dd0c71970c7ca8249bf52b99e5c30db6380000000000000001356cee5ab3c606729e7a                010000000000595a"
        .replace(' ', "");
    assert_eq!(
        unpack(&bytes(&none), CAP),
        Ok(b"A block of 20 x 10 x 5 mm. ".repeat(4))
    );
}

#[test]
fn another_filter_is_named_not_misread() {
    // A delta filter before LZMA2.
    let delta = "fd377a585a000004e6d6b4460201030103210116978f71fce0006b00285d0020880846c17c3cf070                 dffd1232e1cb5356d8a36276955fbce2c839175c304f916e5dc8b2640d8000005bb4b856b653b652                 0001446c591297f01fb6f37d010000000004595a"
        .replace(' ', "");
    let e = unpack(&bytes(&delta), CAP).unwrap_err();
    assert_eq!(e, CodingError::Unread(Unread::XzFilter(3)));
    assert_eq!(e.kind(), scx_num::error::ErrorKind::Unsupported);
}

#[test]
fn a_changed_byte_of_content_fails_its_check_sum() {
    let mut noise = include_bytes!("data/xz/noise.xz").to_vec();
    noise[1000] ^= 1;
    assert_eq!(
        unpack(&noise, CAP),
        Err(CodingError::Damaged(Damage::XzCheck))
    );
}

#[test]
fn no_cut_off_or_changed_file_panics_or_reads_as_another() {
    let plain = text(9000, 1);
    let cut = pack::spoil(TEXT, |b| match unpack(b, 1 << 16) {
        Ok(out) => {
            // Every byte is covered by a check sum: what still reads is the whole.
            assert!(out == plain);
            b.len() < TEXT.len()
        }
        Err(_) => false,
    });
    assert_eq!(cut, 0, "a cut-off file was taken");
    for file in [
        &include_bytes!("data/xz/four_blocks.xz")[..],
        include_bytes!("data/xz/two_streams.xz"),
        include_bytes!("data/xz/position_bits.xz"),
    ] {
        pack::spoil(file, |b| unpack(b, 1 << 16).is_ok());
    }
}
