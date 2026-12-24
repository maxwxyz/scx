// Written for solidcorex. Apache-2.0.
//! Encoders for the tests: the counterparts of `scx_jt::coding`'s packets, written with it.
//! What they and the decoders agree on shows that the two fit together, not that another
//! program's files read.

#![allow(dead_code, missing_docs)]

use std::collections::BTreeMap;

/// Bytes in one byte order.
#[derive(Clone, Default)]
pub struct Out {
    pub bytes: Vec<u8>,
    pub big: bool,
}

impl Out {
    pub fn new(big: bool) -> Self {
        Self {
            bytes: Vec::new(),
            big,
        }
    }
    pub fn u8(&mut self, v: u8) {
        self.bytes.push(v);
    }
    pub fn u32(&mut self, v: u32) {
        let raw = if self.big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        };
        self.bytes.extend(raw);
    }
    pub fn u64(&mut self, v: u64) {
        let raw = if self.big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        };
        self.bytes.extend(raw);
    }
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    pub fn vec_u32(&mut self, v: &[u32]) {
        self.i32(v.len() as i32);
        for &x in v {
            self.u32(x);
        }
    }
}

/// A text of bits, the high bit first.
#[derive(Default)]
pub struct BitsOut(pub Vec<bool>);

impl BitsOut {
    pub fn put(&mut self, v: u64, n: u32) {
        for i in (0..n).rev() {
            self.0.push(v >> i & 1 == 1);
        }
    }
    fn words(&self) -> Vec<u32> {
        self.0
            .chunks(32)
            .map(|c| (0..32).fold(0, |w, i| w << 1 | u32::from(c.get(i) == Some(&true))))
            .collect()
    }
    fn bytes(&self) -> Vec<u8> {
        self.0
            .chunks(8)
            .map(|c| (0..8).fold(0, |w, i| w << 1 | u8::from(c.get(i) == Some(&true))))
            .collect()
    }
}

/// How to pack an array.
#[derive(Clone, Debug)]
pub enum Codec {
    Stored,
    /// Bit-length, one width.
    Even,
    /// Bit-length, a changing width.
    Changing,
    /// Arithmetic: the values that occur at least so often in the table, the rest set aside.
    Arithmetic(usize, Box<Codec>),
    /// Chopper: so many high bits.
    Chopper(u8, Box<Codec>, Box<Codec>),
    /// Move to front: the values and the offsets.
    Front(Box<Codec>, Box<Codec>),
}

fn signed_bits(v: i64) -> u32 {
    if v == 0 {
        0
    } else if v < 0 {
        65 - (!v).leading_zeros()
    } else {
        65 - v.leading_zeros()
    }
}

/// Write `v`, values of `width` bits, as a packet. `plain`: in a segment packed as a whole.
pub fn packet(out: &mut Out, v: &[i64], width: u32, plain: bool, codec: &Codec) {
    out.i32(v.len() as i32);
    if v.is_empty() {
        return;
    }
    let long = |out: &mut Out, x: i64| {
        if width > 32 {
            out.u64(x as u64);
        } else {
            out.i32(x as i32);
        }
    };
    let text = |out: &mut Out, b: &BitsOut| {
        out.i32(b.0.len() as i32);
        out.vec_u32(&b.words());
    };
    match codec {
        Codec::Stored => {
            out.u8(0);
            let mut words = Vec::new();
            for &x in v {
                words.push(x as u32);
                if width > 32 {
                    words.push((x >> 32) as u32);
                }
            }
            out.i32(words.len() as i32 * 32);
            out.vec_u32(&words);
        }
        Codec::Even => {
            out.u8(1);
            let mut b = BitsOut::default();
            let field = v.iter().map(|&x| signed_bits(x)).max().unwrap();
            b.put(0, 1);
            b.put(field.into(), if width > 32 { 7 } else { 6 });
            v.iter().for_each(|&x| b.put(x as u64, field));
            text(out, &b);
        }
        Codec::Changing => {
            out.u8(1);
            let mut b = BitsOut::default();
            b.put(1, 1);
            let mut field = 0;
            for &x in v {
                let need = signed_bits(x).next_multiple_of(2);
                if need == field {
                    b.put(0, 1);
                } else {
                    let up = need > field;
                    b.put(1, 1);
                    for _ in 0..need.abs_diff(field) / 2 {
                        b.put(up.into(), 1);
                    }
                    b.put((!up).into(), 1);
                    field = need;
                }
                b.put(x as u64, field);
            }
            text(out, &b);
        }
        Codec::Arithmetic(often, aside) => {
            out.u8(3);
            let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
            v.iter().for_each(|&x| *counts.entry(x).or_default() += 1);
            counts.retain(|_, n| *n >= *often);
            let kept: usize = counts.values().sum();
            // Scaled so that all counts together stay far below the registers' 2^14.
            let scale = |n: usize| (n * 4000 / v.len()).max(1) as u32;
            let mut table: Vec<(Option<i64>, u32)> =
                counts.iter().map(|(&x, &n)| (Some(x), scale(n))).collect();
            if kept < v.len() {
                table.insert(table.len() / 2, (None, scale(v.len() - kept)));
            }
            let mut b = BitsOut::default();
            let symbols: Vec<_> = v
                .iter()
                .map(|x| counts.contains_key(x).then_some(*x))
                .collect();
            if kept > 0 {
                arithmetic(&mut b, &table, &symbols);
            }
            text(out, &b);
            // The table.
            let least = counts.keys().next().copied().unwrap_or(0);
            let most = counts.keys().last().copied().unwrap_or(0);
            let value_bits = 64 - (most.wrapping_sub(least) as u64).leading_zeros();
            let count_bits = 32 - table.iter().map(|t| t.1).max().unwrap().leading_zeros();
            let mut t = BitsOut::default();
            let put_long = |t: &mut BitsOut, x: u64, n: u32| {
                t.put(x & 0xffff_ffff, n.min(32));
                t.put(x >> 32, n.saturating_sub(32));
            };
            t.put(table.len() as u64, 16);
            t.put(count_bits.into(), 6);
            t.put(value_bits.into(), 7);
            put_long(&mut t, least as u64, width);
            for &(x, n) in &table {
                t.put(x.is_none().into(), 1);
                t.put(n.into(), count_bits);
                put_long(
                    &mut t,
                    x.map_or(0, |x| x.wrapping_sub(least)) as u64,
                    value_bits,
                );
            }
            out.bytes.extend(t.bytes());
            let rest: Vec<i64> = v
                .iter()
                .filter(|x| !counts.contains_key(x))
                .copied()
                .collect();
            if plain {
                out.i32(rest.len() as i32);
                out.i32(rest.len() as i32);
                rest.iter().for_each(|&x| long(out, x));
            } else {
                packet(out, &rest, width, plain, aside);
            }
        }
        Codec::Chopper(chop, high, low) => {
            out.u8(4);
            let bias = *v.iter().min().unwrap();
            let span = v
                .iter()
                .map(|&x| 64 - (x.wrapping_sub(bias) as u64).leading_zeros())
                .max()
                .unwrap()
                .max((*chop).into());
            assert!(span <= width);
            let low_bits = span - u32::from(*chop);
            let biased: Vec<u64> = v.iter().map(|&x| x.wrapping_sub(bias) as u64).collect();
            out.u8(*chop);
            long(out, bias);
            out.u8(span as u8);
            let part = |f: &dyn Fn(u64) -> u64| -> Vec<i64> {
                biased
                    .iter()
                    .map(|&x| {
                        if width > 32 {
                            f(x) as i64
                        } else {
                            i64::from(f(x) as i32)
                        }
                    })
                    .collect()
            };
            packet(out, &part(&|x| x >> low_bits), width, plain, high);
            packet(
                out,
                &part(&|x| x & ((1 << low_bits) - 1)),
                width,
                plain,
                low,
            );
        }
        Codec::Front(values, offsets) => {
            out.u8(5);
            let (mut window, mut new, mut at) = (Vec::new(), Vec::new(), Vec::new());
            for &x in v {
                if let Some(i) = window.iter().position(|&w| w == x) {
                    window.remove(i);
                    at.push(i as i64);
                } else {
                    new.push(x);
                    at.push(-1);
                }
                window.insert(0, x);
                window.truncate(16);
            }
            packet(out, &new, width, plain, values);
            packet(out, &at, width, plain, offsets);
        }
    }
}

/// The arithmetic encoder of the reference's own worked example (its Table 77), in base two.
fn arithmetic(b: &mut BitsOut, table: &[(Option<i64>, u32)], symbols: &[Option<i64>]) {
    let total: u64 = table.iter().map(|t| u64::from(t.1)).sum();
    let mut shares = BTreeMap::new();
    let mut at = 0;
    for &(x, n) in table {
        shares.insert(x, (at, at + u64::from(n)));
        at += u64::from(n);
    }
    let (mut low, mut high, mut held) = (0_u64, 0xffff_u64, 0);
    let emit = |b: &mut BitsOut, bit: u64, held: &mut u32| {
        b.put(bit, 1);
        while *held > 0 {
            b.put(1 - bit, 1);
            *held -= 1;
        }
    };
    for x in symbols {
        let (from, to) = shares[x];
        let range = high - low + 1;
        high = low + range * to / total - 1;
        low += range * from / total;
        loop {
            if (low ^ high) >> 15 == 0 {
                emit(b, low >> 15, &mut held);
            } else if low & 0x4000 != 0 && high & 0x4000 == 0 {
                held += 1;
                low &= 0x3fff;
                high |= 0x4000;
            } else {
                break;
            }
            low = low << 1 & 0xffff;
            high = high << 1 & 0xffff | 1;
        }
    }
    held += 1;
    emit(b, low >> 14 & 1, &mut held);
}

/// The packet of 32-bit values.
pub fn i32s(out: &mut Out, v: &[i32], plain: bool, codec: &Codec) {
    let v: Vec<i64> = v.iter().map(|&x| x.into()).collect();
    packet(out, &v, 32, plain, codec);
}

/// `v` with each value less the one before it.
pub fn lag1(v: &[i32]) -> Vec<i32> {
    let mut last = 0;
    v.iter()
        .map(|&x| x.wrapping_sub(core::mem::replace(&mut last, x)))
        .collect()
}

/// A plain generator of numbers for test data.
pub struct Draw(pub u64);

impl Draw {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }
}

/// Every cut-off of `whole`, and every byte of it changed in four ways, through `read`, which
/// says whether it took the input. No panic is the point; the cut-offs taken are returned.
pub fn spoil(whole: &[u8], mut read: impl FnMut(&[u8]) -> bool) -> usize {
    let taken = (0..whole.len()).filter(|&n| read(&whole[..n])).count();
    let mut bytes = whole.to_vec();
    for i in 0..bytes.len() {
        let was = bytes[i];
        for flip in [1, 0x80, 0xff, was] {
            bytes[i] = was ^ flip;
            read(&bytes);
        }
        bytes[i] = was;
    }
    taken
}

/// `data` in an xz container without packing it: LZMA2 chunks of plain bytes, CRC32.
pub fn xz_stored(data: &[u8]) -> Vec<u8> {
    let crc = |b: &[u8]| {
        let sum = b.iter().fold(!0_u32, |r, &x| {
            (0..8).fold(r ^ u32::from(x), |r, _| (r >> 1) ^ (0xedb8_8320 * (r & 1)))
        });
        (!sum).to_le_bytes()
    };
    let number = |out: &mut Vec<u8>, mut n: usize| {
        while n > 0x7f {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
    };
    let flags = [0, 1];
    let mut out = b"\xfd7zXZ\0".to_vec();
    out.extend(flags);
    out.extend(crc(&flags));
    // The block's header: its size, no flags, filter 0x21 with one byte of properties.
    let header = [2, 0, 0x21, 1, 40, 0, 0, 0];
    out.extend(header);
    out.extend(crc(&header));
    let start = out.len();
    for (i, chunk) in data.chunks(1 << 16).enumerate() {
        out.push(if i == 0 { 1 } else { 2 });
        out.extend((chunk.len() as u16).wrapping_sub(1).to_be_bytes());
        out.extend(chunk);
    }
    out.push(0);
    let unpadded = out.len() - start + header.len() + 4 + 4;
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out.extend(crc(data));
    let mut index = vec![0, 1];
    number(&mut index, unpadded);
    number(&mut index, data.len());
    while !index.len().is_multiple_of(4) {
        index.push(0);
    }
    out.extend(&index);
    out.extend(crc(&index));
    let mut footer = (index.len() as u32 / 4).to_le_bytes().to_vec();
    footer.extend(flags);
    out.extend(crc(&footer));
    out.extend(footer);
    out.extend(b"YZ");
    out
}
