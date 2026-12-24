// Written for solidcorex. Apache-2.0.
//! An encoder of meshes for the tests: the counterpart of `topology::decode`, by the same rules
//! (`docs/research/113-jt.md`) and written apart from it, over a whole mesh it can look up.
//! That the two agree says nothing about another program's files.

use std::collections::{BTreeMap, VecDeque};

use super::pack::{self, Codec, Out};
use crate::coding::hash::{hash16, hash32};
use crate::hash::halves;
use crate::topology::{Coded, degree_array, mask_group};

/// A mesh to write: polygons counter-clockwise from outside.
#[derive(Clone, Default)]
pub(super) struct Drawn {
    pub(super) points: Vec<[f64; 3]>,
    pub(super) polygons: Vec<Vec<usize>>,
    /// Each polygon's face group.
    pub(super) groups: Vec<i32>,
    /// Each polygon's normals at its corners, or none at all.
    pub(super) normals: Vec<Vec<[f64; 3]>>,
    /// Each polygon's colour, or none at all.
    pub(super) colours: Vec<[f32; 4]>,
}

/// A polygon's corner, by the polygon and its place in it.
type At = (usize, usize);

/// The arrays, the points in the order they were met, and the corner each record is of.
pub(super) struct Encoded {
    pub(super) coded: Coded,
    pub(super) points: Vec<usize>,
    pub(super) records: Vec<At>,
}

struct Encoder<'a> {
    /// The polygons, then the covers.
    all: Vec<Vec<usize>>,
    drawn: &'a Drawn,
    /// The polygon that runs from a point to another, and where in it.
    edges: BTreeMap<(usize, usize), At>,
    visited: Vec<bool>,
    /// Each point's number and its first polygon's corner.
    met: BTreeMap<usize, (usize, At)>,
    queue: VecDeque<usize>,
    out: Encoded,
    long_bits: Vec<bool>,
}

impl Encoder<'_> {
    fn point(&self, (p, i): At) -> usize {
        self.all[p][i]
    }
    fn turn(&self, (p, i): At, by: isize) -> At {
        let n = self.all[p].len() as isize;
        (p, (i as isize + by).rem_euclid(n) as usize)
    }
    /// The polygon counter-clockwise of a corner's round its point: across the edge that comes
    /// to it.
    fn round(&self, c: At) -> At {
        self.edges[&(self.point(c), self.point(self.turn(c, -1)))]
    }
    /// The polygons round a corner's point, that corner's first.
    fn ring(&self, first: At) -> Vec<At> {
        let mut out = vec![first];
        loop {
            let next = self.round(out[out.len() - 1]);
            if next == first {
                return out;
            }
            out.push(next);
        }
    }

    /// What of the data at a point differs from corner to corner.
    fn record(&self, (p, i): At) -> Option<Vec<u64>> {
        if p >= self.drawn.polygons.len() {
            return None;
        }
        let normal = self.drawn.normals.get(p).map(|n| n[i].map(f64::to_bits));
        let colour = self
            .drawn
            .colours
            .get(p)
            .map(|c| c.map(|x| x.to_bits().into()));
        Some(
            normal
                .into_iter()
                .flatten()
                .chain(colour.into_iter().flatten())
                .collect(),
        )
    }

    /// Mark what a reader can tell of a polygon's points from the edges already met.
    fn spread(&self, known: &mut [bool], (p, i0): At, from: usize, by: isize) {
        let n = known.len();
        let mut j = from;
        loop {
            // The edge from this point to the next in `by`'s sense, as the neighbour runs it.
            let here = self.turn((p, i0), j as isize);
            let there = self.turn(here, by);
            let (a, b) = (self.point(here), self.point(there));
            let across = self.edges[&if by > 0 { (b, a) } else { (a, b) }].0;
            j = (j as isize + by).rem_euclid(n as isize) as usize;
            if known[j] || !self.visited[across] {
                return;
            }
            known[j] = true;
        }
    }

    fn visit(&mut self, start: At, new_piece: bool) {
        let (p, _) = start;
        let n = self.all[p].len();
        let cover = p >= self.drawn.polygons.len();
        self.out.coded.valences.push(n as i32);
        let group = self.drawn.groups.get(p).copied().unwrap_or(0);
        self.out.coded.groups.push(group);
        self.out.coded.flags.push(cover.into());
        let mut known = vec![false; n];
        if !new_piece {
            known[0] = true;
            self.spread(&mut known, start, 0, 1);
            self.spread(&mut known, start, 0, -1);
        }
        self.visited[p] = true;
        let array = degree_array(known.iter().filter(|&&k| k).count());
        for j in 0..n {
            if known[j] {
                continue;
            }
            known[j] = true;
            let corner = self.turn(start, j as isize);
            let point = self.point(corner);
            if let Some(&(number, first)) = self.met.get(&point) {
                let place = self.ring(first).iter().position(|&c| c == corner);
                self.out.coded.degrees[array].push(0);
                self.out.coded.split_faces.push(number as i32);
                self.out.coded.split_places.push(place.unwrap() as i32);
                self.spread(&mut known, start, j, 1);
                self.spread(&mut known, start, j, -1);
                continue;
            }
            let ring = self.ring(corner);
            self.out.coded.degrees[array].push(ring.len() as i32);
            self.met.insert(point, (self.out.points.len(), corner));
            self.out.points.push(point);
            self.queue.push_back(point);
            self.mask(&ring);
        }
    }

    /// The mask of a point: a bit where the data differs from the last polygon's round it.
    fn mask(&mut self, ring: &[At]) {
        let records: Vec<_> = ring.iter().map(|&c| self.record(c)).collect();
        let last = records.iter().rev().flatten().next().cloned();
        let mut before = last;
        let mut bits: Vec<bool> = Vec::new();
        for r in &records {
            bits.push(r.is_some() && *r != before);
            before = r.clone().or(before);
        }
        if !bits.contains(&true) {
            // One record for all: it starts at the first polygon that is drawn.
            let first = records.iter().position(Option::is_some).unwrap_or(0);
            bits[first] = true;
        }
        let starts = ring.iter().zip(&bits).filter(|(_, b)| **b);
        self.out.records.extend(starts.map(|(&c, _)| c));
        if ring.len() > 64 {
            self.long_bits.extend(bits);
            return;
        }
        let mask = bits.iter().rev().fold(0_u64, |m, &b| m << 1 | u64::from(b));
        let group = mask_group(ring.len());
        self.out.coded.masks[group].push(mask as i32);
        if group == 7 {
            self.out.coded.masks_high.push((mask >> 32) as i32);
        }
    }
}

/// Code a mesh whose every edge has one polygon on each side, or none on one: the holes are
/// closed with covers here.
pub(super) fn encode(drawn: &Drawn) -> Encoded {
    let mut all = drawn.polygons.clone();
    let mut edges = BTreeMap::new();
    let add = |edges: &mut BTreeMap<_, _>, p: usize, ring: &[usize]| {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            assert_eq!(edges.insert((a, b), (p, i)), None, "an edge twice");
        }
    };
    for (p, ring) in all.iter().enumerate() {
        add(&mut edges, p, ring);
    }
    let mut open: BTreeMap<usize, usize> = BTreeMap::new();
    for &(a, b) in edges.keys() {
        if !edges.contains_key(&(b, a)) {
            assert_eq!(open.insert(b, a), None, "two holes meet in a point");
        }
    }
    while let Some((&first, _)) = open.first_key_value() {
        let mut ring = vec![first];
        let mut at = open.remove(&first).unwrap();
        while at != first {
            ring.push(at);
            at = open.remove(&at).unwrap();
        }
        add(&mut edges, all.len(), &ring);
        all.push(ring);
    }
    let mut e = Encoder {
        visited: vec![false; all.len()],
        all,
        drawn,
        edges,
        met: BTreeMap::new(),
        queue: VecDeque::new(),
        out: Encoded {
            coded: Coded::default(),
            points: Vec::new(),
            records: Vec::new(),
        },
        long_bits: Vec::new(),
    };
    for p in 0..e.all.len() {
        if e.visited[p] {
            continue;
        }
        e.visit((p, 0), true);
        while let Some(point) = e.queue.pop_front() {
            for corner in e.ring(e.met[&point].1) {
                if !e.visited[corner.0] {
                    e.visit(corner, false);
                }
            }
        }
    }
    for bits in e.long_bits.chunks(32) {
        let word = bits.iter().rev().fold(0, |w, &b| w << 1 | u32::from(b));
        // The bits fill a word from its low end.
        e.out.coded.masks_long.push(word);
    }
    e.out
}

/// How to write a shape's data.
#[derive(Clone)]
pub(super) struct Style {
    pub(super) big: bool,
    /// How the integers are packed.
    pub(super) codec: Codec,
    /// The bits of a coordinate, of a normal's angle and of a colour's component; 0 for the
    /// numbers as they are.
    pub(super) bits: [u8; 3],
    /// Two flags to a word where they are hashed, not one.
    pub(super) flags_by_two: bool,
    /// Normals held as they are are held as steps.
    pub(super) normal_steps: bool,
}

pub(super) const AS_THEY_ARE: Style = Style {
    big: false,
    codec: Codec::Stored,
    bits: [0; 3],
    flags_by_two: false,
    normal_steps: false,
};

/// The nearest code of a unit vector.
fn normal_code(n: [f64; 3], bits: u8) -> u32 {
    let mut best = (f64::MIN, 0);
    for code in 0..1_u32 << (2 * bits + 6) {
        if let Ok(d) = crate::coding::normal::direction(code, bits) {
            let dot = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
            if dot > best.0 {
                best = (dot, code);
            }
        }
    }
    best.1
}

/// The data of a shape's element.
pub(super) fn shape(drawn: &Drawn, style: &Style) -> Vec<u8> {
    let Encoded {
        coded,
        points,
        records,
    } = encode(drawn);
    let mut out = Out::new(style.big);
    let bindings = 0b10
        | u64::from(!drawn.normals.is_empty()) << 3
        | u64::from(!drawn.colours.is_empty()) << 5;
    out.u8(1);
    out.u8(1);
    out.u64(bindings);
    out.u8(1);
    out.i32(1);
    out.u8(1);

    // The connections.
    let put = |out: &mut Out, v: &[i32]| pack::i32s(out, v, false, &style.codec);
    coded.degrees.iter().for_each(|a| put(&mut out, a));
    put(&mut out, &coded.valences);
    put(&mut out, &coded.groups);
    put(&mut out, &pack::lag1(&coded.flags));
    coded.masks.iter().for_each(|a| put(&mut out, a));
    put(&mut out, &coded.masks_high);
    out.vec_u32(&coded.masks_long);
    put(&mut out, &pack::lag1(&coded.split_faces));
    put(&mut out, &coded.split_places);
    let add = |h: u32, a: &Vec<i32>| hash32(&a.iter().map(|&x| x as u32).collect::<Vec<_>>(), h);
    let h = add(
        add(coded.degrees.iter().fold(0, add), &coded.valences),
        &coded.groups,
    );
    let flags: Vec<u16> = coded.flags.iter().map(|&f| f as u16).collect();
    let h = if style.flags_by_two {
        hash16(&flags, h)
    } else {
        halves(&flags, h)
    };
    let h = hash32(
        &coded.masks_long,
        add(coded.masks.iter().fold(h, add), &coded.masks_high),
    );
    out.u32(add(add(h, &coded.split_faces), &coded.split_places));

    // What is at the points.
    out.u64(bindings);
    out.bytes.extend([0; 4]);
    out.i32(points.len() as i32);
    if points.is_empty() {
        out.u8(1);
        return out.bytes;
    }
    out.i32(records.len() as i32);
    out.i32(points.len() as i32);
    out.u8(3);
    let exact =
        |v: Vec<f64>| -> Vec<i32> { v.iter().map(|&x| (x as f32).to_bits() as i32).collect() };
    let one_by_one = |h: u32, v: &Vec<i32>| v.iter().fold(h, |h, &x| hash32(&[x as u32], h));
    let axis = |i: usize| -> Vec<f64> { points.iter().map(|&p| drawn.points[p][i]).collect() };
    let [bits, normal_bits, colour_bits] = style.bits;
    let mut coordinates = Vec::new();
    for i in 0..3 {
        let v = axis(i);
        let low = v.iter().copied().fold(f64::INFINITY, f64::min) as f32;
        let high = v.iter().copied().fold(f64::NEG_INFINITY, f64::max) as f32;
        out.f32(low);
        out.f32(high);
        out.u8(bits);
        coordinates.push(if bits == 0 {
            exact(v)
        } else {
            let last = ((1_u64 << bits) - 1) as f64;
            let width = (f64::from(high) - f64::from(low)).max(1e-9);
            let code = |x: f64| ((x - f64::from(low)) * last / width + 0.5).clamp(0.0, last);
            v.iter().map(|&x| code(x) as u32 as i32).collect()
        });
    }
    coordinates
        .iter()
        .for_each(|v| put(&mut out, &pack::lag1(v)));
    out.u32(
        coordinates
            .iter()
            .fold(0, if bits == 0 { one_by_one } else { add }),
    );

    if !drawn.normals.is_empty() {
        out.i32(records.len() as i32);
        out.u8(3);
        out.u8(normal_bits);
        let all: Vec<[f64; 3]> = records.iter().map(|&(p, i)| drawn.normals[p][i]).collect();
        if normal_bits == 0 {
            let parts: Vec<_> = (0..3)
                .map(|i| exact(all.iter().map(|n| n[i]).collect()))
                .collect();
            for v in &parts {
                put(
                    &mut out,
                    &if style.normal_steps {
                        pack::lag1(v)
                    } else {
                        v.clone()
                    },
                );
            }
            out.u32(parts.iter().fold(0, one_by_one));
        } else {
            let mut known = BTreeMap::new();
            let codes: Vec<i32> = all
                .iter()
                .map(|&n| {
                    *known
                        .entry(n.map(f64::to_bits))
                        .or_insert_with(|| normal_code(n, normal_bits) as i32)
                })
                .collect();
            put(&mut out, &codes);
            out.u32(add(0, &codes));
        }
    }
    if !drawn.colours.is_empty() {
        out.i32(records.len() as i32);
        out.u8(4);
        out.u8(colour_bits);
        let all: Vec<[f32; 4]> = records.iter().map(|&(p, _)| drawn.colours[p]).collect();
        if colour_bits == 0 {
            let part = |i: usize| exact(all.iter().map(|c| c[i].into()).collect());
            let parts: Vec<_> = (0..4).map(part).collect();
            parts.iter().for_each(|v| put(&mut out, v));
            out.u32(parts.iter().fold(0, one_by_one));
        } else {
            out.u8(0);
            for _ in 0..4 {
                out.f32(0.0);
                out.f32(1.0);
                out.u8(colour_bits);
            }
            let last = f32::from((1_u16 << colour_bits) - 1);
            let code = |c: &[f32; 4]| {
                c.iter()
                    .fold(0_u32, |w, x| w << colour_bits | (x * last + 0.5) as u32)
                    as i32
            };
            let codes: Vec<i32> = all.iter().map(code).collect();
            put(&mut out, &codes);
            out.u32(add(0, &codes));
        }
    }
    out.u8(1);
    out.bytes
}
