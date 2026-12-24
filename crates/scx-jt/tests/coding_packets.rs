// Written for solidcorex. Apache-2.0.
//! The integer packets, the quantisers, the normals and the hash.
//!
//! Truth: hand-made bytes worked out from the reference's figures; the published program for
//! the hash; the range's own ends and half a step for the quantisers. Everything else is a
//! round trip with this crate's own encoders (`pack`), which shows that the two fit together
//! and **not** that they read as the reference's author meant. No file of another program is
//! free to use here.

#![allow(
    missing_docs,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod pack;

use pack::{Codec, Draw, Out, packet, spoil};
use scx_num::fmath;

use scx_jt::coding::hash::{hash16, hash32};
use scx_jt::coding::normal::direction;
use scx_jt::coding::packet::{Packets, Predictor};
use scx_jt::coding::quantise::{ColourQuantiser, Quantiser, rgba_of_hsva};
use scx_jt::coding::{CodingError, Damage, Input};

fn packets(plain: bool) -> Packets {
    Packets {
        in_packed_segment: plain,
        values: 1 << 20,
    }
}

fn b(c: Codec) -> Box<Codec> {
    Box::new(c)
}

/// Every codec, and codecs inside codecs.
fn codecs() -> Vec<Codec> {
    use Codec::*;
    vec![
        Stored,
        Even,
        Changing,
        Arithmetic(1, b(Stored)),
        Arithmetic(20, b(Changing)),
        Arithmetic(20, b(Arithmetic(3, b(Even)))),
        Arithmetic(usize::MAX, b(Stored)),
        Chopper(5, b(Arithmetic(10, b(Changing))), b(Even)),
        Chopper(1, b(Changing), b(Chopper(4, b(Stored), b(Changing)))),
        Front(b(Changing), b(Arithmetic(1, b(Stored)))),
        Front(
            b(Chopper(8, b(Even), b(Even))),
            b(Arithmetic(30, b(Stored))),
        ),
    ]
}

/// Arrays of the kinds a mesh has, and the ends of the 32 bits.
fn arrays() -> Vec<Vec<i64>> {
    let mut d = Draw(7);
    let mut pick = |n: usize, f: &dyn Fn(u64) -> i64| (0..n).map(|_| f(d.next())).collect();
    vec![
        vec![0],
        vec![-1],
        vec![3; 1000],
        vec![i32::MIN.into(), i32::MAX.into(), 0, -1, 1],
        pick(500, &|r| [3, 3, 3, 3, 4, 5, 60][(r % 7) as usize]),
        pick(500, &|r| (r % 40) as i64 - 20),
        pick(700, &|r| if r % 9 == 0 { (r >> 40) as i64 } else { 6 }),
        pick(300, &|r| i64::from(r as i32)),
        (0..400).map(|i| i * i).collect(),
    ]
}

#[test]
fn every_codec_gives_back_what_its_encoder_took() {
    for v in arrays() {
        for codec in codecs() {
            for (big, plain) in [(false, false), (true, false), (false, true)] {
                let mut out = Out::new(big);
                packet(&mut out, &v, 32, plain, &codec);
                out.u8(0xaa);
                let mut input = Input::new(&out.bytes, big);
                let got = packets(plain)
                    .i32s(&mut input, Predictor::Null)
                    .unwrap_or_else(|e| panic!("{codec:?}: {e}"));
                let got: Vec<i64> = got.into_iter().map(i64::from).collect();
                assert_eq!(got, v, "{codec:?}");
                assert_eq!(input.left(), 1, "{codec:?} read past its end");
            }
        }
    }
}

#[test]
fn every_codec_holds_64_bits() {
    let mut d = Draw(9);
    let mut wide: Vec<i64> = (0..300)
        .map(|_| 1.5 + (d.next() % 50) as f64 / 7.0)
        .map(|x: f64| x.to_bits().cast_signed())
        .collect();
    wide.extend([0, 0, 0, -1, i64::MAX - 3]);
    for codec in codecs() {
        for (big, plain) in [(false, false), (true, true)] {
            let mut out = Out::new(big);
            packet(&mut out, &wide, 64, plain, &codec);
            let mut input = Input::new(&out.bytes, big);
            let got = packets(plain).i64s(&mut input, Predictor::Null);
            assert_eq!(got.as_ref(), Ok(&wide), "{codec:?}");
            assert_eq!(input.left(), 0);
        }
    }
}

/// `words` as one packet's text of `bits` bits, after a count and a codec.
fn by_hand(count: i32, codec: u8, bits: i32, words: &[u32]) -> Vec<u8> {
    let mut out = Out::new(false);
    out.i32(count);
    out.u8(codec);
    out.i32(bits);
    out.vec_u32(words);
    out.bytes
}

fn read(bytes: &[u8]) -> Result<Vec<i32>, CodingError> {
    packets(false).i32s(&mut Input::new(bytes, false), Predictor::Null)
}

#[test]
fn packets_written_by_hand() {
    // Stored: the values are the words.
    assert_eq!(read(&by_hand(2, 0, 64, &[5, u32::MAX])), Ok(vec![5, -1]));
    // The reference's three prefixes (§10.3.2): four steps up, 111110; the same width, 0; two
    // steps down, 1001. After the bit for a changing width: 1 111110 (8 bits) 01100100 = 100,
    // 0 11111111 = -1, 1001 (4 bits) 0111 = 7. Together 32 bits.
    let text = 0b1111_1100_1100_1000_1111_1111_1001_0111_u32;
    assert_eq!(read(&by_hand(3, 1, 32, &[text])), Ok(vec![100, -1, 7]));
    // A text not used up is refused.
    assert_eq!(
        read(&by_hand(2, 1, 32, &[text])),
        Err(CodingError::Damaged(Damage::BitLength))
    );
    // Codec 2 is not one.
    assert_eq!(
        read(&by_hand(1, 2, 32, &[0])),
        Err(CodingError::Damaged(Damage::Codec(2)))
    );
}

#[test]
fn the_example_of_the_arithmetic_codec() {
    // §10.3.3's numbers, each once in ten and 12 twice, and its answer .2572167752 (Table 76)
    // in base two. The answer is of exact arithmetic. Registers of 16 bits round each share down
    // to a whole step, up to 2^-14 of the line: after four numbers that is a share of the next
    // one, so only four can be asked of the exact answer. All ten are asked of a text made in
    // such registers.
    let numbers = [2, 9, 12, 12, 0, 7, 1, 20, 5, 19];
    let table = [0, 1, 2, 5, 7, 9, 12, 19, 20];
    let text = (0.257_216_775_4 * (1_u64 << 40) as f64) as u64;
    let mut out = Out::new(false);
    out.i32(10);
    out.u8(3);
    out.i32(40);
    out.vec_u32(&[(text >> 8) as u32, (text << 24) as u32]);
    let mut t = pack::BitsOut::default();
    t.put(9, 16);
    t.put(2, 6);
    t.put(5, 7);
    t.put(0, 32);
    for v in table {
        t.put(0, 1);
        t.put(if v == 12 { 2 } else { 1 }, 2);
        t.put(v, 5);
    }
    for c in t.0.chunks(8) {
        out.u8((0..8).fold(0, |w, i| w << 1 | u8::from(c.get(i) == Some(&true))));
    }
    out.i32(0);
    assert_eq!(read(&out.bytes).unwrap()[..4], numbers[..4]);

    let mut out = Out::new(false);
    pack::i32s(
        &mut out,
        &numbers,
        false,
        &Codec::Arithmetic(1, b(Codec::Stored)),
    );
    assert_eq!(read(&out.bytes), Ok(numbers.to_vec()));
}

#[test]
fn predictors_add_up() {
    let mut out = Out::new(false);
    pack::i32s(&mut out, &[5, 1, -2, i32::MAX], false, &Codec::Stored);
    let get = |p| {
        packets(false)
            .i32s(&mut Input::new(&out.bytes, false), p)
            .unwrap()
    };
    assert_eq!(get(Predictor::Null), [5, 1, -2, i32::MAX]);
    assert_eq!(get(Predictor::Lag1), [5, 6, 4, i32::MIN + 3]);
    assert_eq!(get(Predictor::Xor1), [5, 4, 4 ^ -2, 4 ^ -2 ^ i32::MAX]);
}

/// A chopper in a chopper, `deep` packets inside one another, the outer one counted.
fn nested(deep: usize) -> Vec<u8> {
    let mut codec = Codec::Stored;
    for _ in 1..deep {
        codec = Codec::Chopper(1, b(codec), b(Codec::Stored));
    }
    let mut out = Out::new(false);
    pack::i32s(&mut out, &[0, 1, 1, 0], false, &codec);
    out.bytes
}

#[test]
fn eight_packets_inside_one_another_and_no_more() {
    assert_eq!(read(&nested(8)), Ok(vec![0, 1, 1, 0]));
    let e = read(&nested(9)).unwrap_err();
    assert_eq!(e, CodingError::TooDeep);
    assert_eq!(e.kind(), scx_num::error::ErrorKind::Exhausted);
    // Ten thousand end at the ninth.
    let endless = [1, 0, 0, 0, 4, 1, 0, 0, 0, 0, 1].repeat(10_000);
    assert_eq!(read(&endless), Err(CodingError::TooDeep));
}

#[test]
fn a_short_packet_of_many_values_stops_at_the_cap() {
    // One value with all of the line needs no bits: any count can be stated.
    let mut out = Out::new(false);
    pack::i32s(
        &mut out,
        &[7; 100],
        false,
        &Codec::Arithmetic(1, b(Codec::Stored)),
    );
    let mut bytes = out.bytes;
    bytes[..4].copy_from_slice(&i32::MAX.to_le_bytes());
    assert_eq!(read(&bytes), Err(CodingError::TooLarge));
    // The cap is on all packets read with it, not on each.
    let mut left = Packets {
        in_packed_segment: false,
        values: 150,
    };
    bytes[..4].copy_from_slice(&100_i32.to_le_bytes());
    let mut one = || left.i32s(&mut Input::new(&bytes, false), Predictor::Null);
    assert_eq!(one(), Ok(vec![7; 100]));
    assert_eq!(one(), Err(CodingError::TooLarge));
}

#[test]
fn a_negative_count_is_refused() {
    assert_eq!(
        read(&(-1_i32).to_le_bytes()),
        Err(CodingError::Damaged(Damage::Count))
    );
}

#[test]
fn no_cut_off_or_changed_packet_panics() {
    for v in [&arrays()[4][..60], &arrays()[6][..60]] {
        for codec in codecs() {
            for plain in [false, true] {
                let mut out = Out::new(false);
                packet(&mut out, v, 32, plain, &codec);
                let taken = spoil(&out.bytes, |bytes| {
                    packets(plain)
                        .i32s(&mut Input::new(bytes, false), Predictor::Lag1)
                        .is_ok()
                });
                assert_eq!(taken, 0, "{codec:?}: a cut-off packet was taken");
                let mut out = Out::new(true);
                packet(&mut out, v, 64, plain, &codec);
                spoil(&out.bytes, |bytes| {
                    packets(plain)
                        .i64s(&mut Input::new(bytes, true), Predictor::Null)
                        .is_ok()
                });
            }
        }
    }
}

#[test]
fn the_hash_is_the_published_program_s() {
    // From lookup2.c's hash2 over the first n words, and its hash over the first n shorts as
    // bytes, compiled and run on a machine with the least significant byte first.
    let words = [1, 2, 3, 0xdead_beef, 5, 6, 0x7fff_ffff];
    let of_words = [
        0xbd49d10d, 0xfa8bd2a8, 0x6f9cb46a, 0x23a7138f, 0x67d4653d, 0x42f47843, 0x33befd2c,
        0x5d2caa0e,
    ];
    for (n, h) in of_words.into_iter().enumerate() {
        assert_eq!(hash32(&words[..n], 0), h, "{n} words");
    }
    assert_eq!(hash32(&words, hash32(&words[..5], 0)), 0xe4d3_0267);
    let shorts = [0, 1, 1, 0, 1, 0, 0, 1, 65535, 7, 8, 9, 10];
    let of_shorts = [
        0xbd49d10d, 0x74278b21, 0x1cdf9dd9, 0x5cf61359, 0x31dcc63a, 0x118cd674, 0x757cb063,
        0x2c69be47, 0x29ca9e1e, 0xb3a2224a, 0xc4a7a94e, 0x04e257fc, 0x6cc70c0f, 0x83ece762,
    ];
    for (n, h) in of_shorts.into_iter().enumerate() {
        assert_eq!(hash16(&shorts[..n], 0), h, "{n} shorts");
    }
}

fn quantiser(min: f32, max: f32, bits: u8) -> Result<Quantiser, CodingError> {
    let mut out = Out::new(true);
    out.f32(min);
    out.f32(max);
    out.u8(bits);
    Quantiser::read(&mut Input::new(&out.bytes, true))
}

#[test]
fn a_quantised_number_is_within_half_a_step() {
    for bits in [1, 2, 8, 12, 16, 24, 31, 32] {
        let q = quantiser(-20.5, 71.25, bits).unwrap();
        // The encoder's formula (§10.3.1), its answer held to the range.
        let last = ((1_u64 << bits) - 1) as u32;
        let code = |v: f64| ((v + 20.5) * (f64::from(last) / 91.75) + 0.5).min(last.into()) as u32;
        assert_eq!(q.value(0), Ok(-20.5));
        assert_eq!(q.value(last), Ok(71.25));
        for i in 0..=1000 {
            let v = -20.5 + 91.75 * f64::from(i) / 1000.0;
            let off = (q.value(code(v)).unwrap() - v).abs();
            assert!(off <= q.step() / 2.0 + 1e-13, "{bits} bits: {off}");
        }
        if bits < 32 {
            assert_eq!(q.value(last + 1), Err(Damage::Code.into()));
        }
    }
    assert_eq!(quantiser(3.0, 3.0, 8).unwrap().value(200), Ok(3.0));
}

#[test]
fn a_range_that_is_none_is_refused() {
    for (min, max, bits) in [
        (0.0, 1.0, 33),
        (1.0, 0.0, 8),
        (f32::NAN, 1.0, 8),
        (0.0, f32::INFINITY, 8),
    ] {
        assert_eq!(quantiser(min, max, bits), Err(Damage::Quantiser.into()));
    }
}

#[test]
fn colours_from_both_models() {
    let mut out = Out::new(false);
    out.u8(1);
    for bits in [8, 8, 8, 0] {
        out.u8(bits);
    }
    let q = ColourQuantiser::read(&mut Input::new(&out.bytes, false)).unwrap();
    // Hue 2 of 6 is green: 85 of 255.
    assert_eq!(q.value(0x55_ff_ff), Ok([0.0, 1.0, 0.0, 0.0]));
    assert_eq!(q.value(0x00_ff_ff), Ok([1.0, 0.0, 0.0, 0.0]));
    assert_eq!(q.value(0x1_00_00_00), Err(Damage::Code.into()));
    // The six corners of the wheel and white.
    let wheel = [
        [1., 0., 0.],
        [1., 1., 0.],
        [0., 1., 0.],
        [0., 1., 1.],
        [0., 0., 1.],
        [1., 0., 1.],
        [1., 0., 0.],
    ];
    for (h, [r, g, b]) in wheel.into_iter().enumerate() {
        assert_eq!(rgba_of_hsva([h as f64, 1., 1., 0.5]), [r, g, b, 0.5]);
    }
    assert_eq!(rgba_of_hsva([4.3, 0., 1., 1.]), [1.; 4]);

    let mut out = Out::new(false);
    out.u8(0);
    for bits in [4, 4, 4, 4] {
        out.f32(0.0);
        out.f32(1.0);
        out.u8(bits);
    }
    let q = ColourQuantiser::read(&mut Input::new(&out.bytes, false)).unwrap();
    // Red in the high bits, alpha in the low ones.
    assert_eq!(q.value(0xf00f), Ok([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn normals_lie_in_the_sixth_and_eighth_their_code_names() {
    let bits = 6;
    let mut nearest = [0.0_f64; 3];
    for code in 0..1_u32 << 18 {
        let sixth = code >> 12 & 7;
        if sixth > 5 {
            assert_eq!(direction(code, bits), Err(Damage::Code.into()));
            continue;
        }
        let n = direction(code, bits).unwrap();
        let [x, y, z] = n.map(f64::abs);
        assert!((x * x + y * y + z * z - 1.0).abs() < 1e-14);
        // The two angles run over a square; the sixth is the half of it below its diagonal.
        let (theta, phi) = (code >> 6 & 63, code & 63);
        if theta + phi <= 64 {
            // Figure 154's inequalities.
            let order = match sixth {
                0 => [x, z, y],
                1 => [z, x, y],
                2 => [z, y, x],
                3 => [y, z, x],
                4 => [y, x, z],
                _ => [x, y, z],
            };
            assert!(
                order.is_sorted_by(|a, b| a >= &(b - 1e-14)),
                "{code:#x} {n:?}"
            );
        }
        let eighth = code >> 15;
        for (i, v) in n.into_iter().enumerate() {
            assert!(v == 0.0 || (v < 0.0) == (eighth >> (2 - i) & 1 == 1));
        }
        for (best, v) in nearest.iter_mut().zip([x, y, z]) {
            *best = best.max(v);
        }
    }
    // Deering gives 0.01 radian for 18 bits; an axis is met within one step.
    let step = fmath::asin(1.0 / 3.0_f64.sqrt()) / 64.0;
    assert!(
        nearest.iter().all(|v| fmath::acos(*v) <= 1.5 * step),
        "{nearest:?}"
    );
    // The most bits fill a code; one more does not fit.
    assert!(direction(0xafff_ffff, 13).is_ok());
    assert!(direction(0, 14).is_err());
    assert_eq!(direction(1 << 6, 0), Err(Damage::Code.into()));
}
