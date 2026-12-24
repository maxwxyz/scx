// Written for solidcorex. Apache-2.0.
//! The connections of a mesh (§6.1.4 and the text of Annex D).
//!
//! What is stored is the dual of a closed mesh: a **vertex** of the dual is a polygon of the
//! mesh, or a cover that closes a hole in it, and a **face** of the dual is a point. The coder
//! goes from vertex to vertex and states how many faces meet there (its valence) and, for each
//! face not met before, how many vertices are round it (its degree).
//!
//! # The rules here
//!
//! The reference's text gives the idea and says that the arrays describe a mesh only together
//! with "the exact coder implementation", a listing this crate is not written from. So these
//! rules are the crate's own (`docs/research/113-jt.md`), each in one place below. **No file of
//! another program confirms them.** They fit a file written as separate triangles, and the
//! round trips of the tests.
//!
//! 1. A face's degree is in the array numbered by how many faces were already known at the
//!    vertex when it was reached, at most 7: [`degree_array`].
//! 2. A mask is in the group numbered by its face's degree less 2, at most 7: [`mask_group`].
//! 3. Faces leave the queue in the order they entered it. A face takes in all its vertices,
//!    counter-clockwise from the first, before the next one is taken: [`Decoder::run`].
//! 4. A face met again that no known edge leads to has the degree 0 in place of its own. Its
//!    number, counted from 0 as faces are met, is in the array of split faces, and the place in
//!    it, counter-clockwise from its first vertex, in the array of positions:
//!    [`Decoder::met_again`].
//! 5. The lowest bit of a mask is the face's first vertex, and records are in the order of the
//!    faces, then round each: [`Decoder::records`].
//!
//! Where the queue runs empty with vertices left, the next vertex starts a piece of its own.
//!
//! A mesh coded otherwise does not come out: every array has to be used up, both ways round
//! every vertex have to agree, and the number of records has to fit. That is
//! [`Unsupported::Topology`](crate::Unsupported::Topology).

use std::collections::VecDeque;

use crate::error::{JtError, Limit, TopologyFault as Fault};

/// The arrays of face degrees, and of masks.
pub(crate) const GROUPS: usize = 8;
/// The largest degree whose mask is in a group.
const LONG: usize = 64;
/// No vertex, no face, no record.
const NONE: u32 = u32::MAX;

/// Which array the degree of a face first met at a vertex is in, by the faces already known at
/// the vertex when it was reached.
pub(crate) const fn degree_array(known: usize) -> usize {
    if known < GROUPS { known } else { GROUPS - 1 }
}

/// Which group the mask of a face of this degree is in, up to degree 64.
pub(crate) const fn mask_group(degree: usize) -> usize {
    let group = degree.saturating_sub(2);
    if group < GROUPS { group } else { GROUPS - 1 }
}

/// The arrays a mesh's connections are stored in.
#[derive(Clone, Debug, Default)]
pub(crate) struct Coded {
    pub(crate) degrees: [Vec<i32>; GROUPS],
    pub(crate) valences: Vec<i32>,
    /// Each vertex's face group.
    pub(crate) groups: Vec<i32>,
    /// 1 for a cover.
    pub(crate) flags: Vec<i32>,
    pub(crate) masks: [Vec<i32>; GROUPS],
    /// The high halves of the last group's masks.
    pub(crate) masks_high: Vec<i32>,
    /// The masks of more than 64 bits, end to end.
    pub(crate) masks_long: Vec<u32>,
    pub(crate) split_faces: Vec<i32>,
    pub(crate) split_places: Vec<i32>,
}

/// A polygon of the mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Polygon {
    /// Its face group.
    pub(crate) group: i32,
    /// Where its corners start in [`Net::corners`], and how many there are.
    start: usize,
    len: usize,
}

/// A polygon's corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corner {
    /// The point.
    pub(crate) point: u32,
    /// The record of the point's other data there.
    pub(crate) record: u32,
}

/// A mesh's connections.
#[derive(Clone, Debug, Default)]
pub(crate) struct Net {
    /// The polygons, the covers left out.
    pub(crate) polygons: Vec<Polygon>,
    corners: Vec<Corner>,
    /// How many points there are.
    pub(crate) points: usize,
    /// How many records there are.
    pub(crate) records: usize,
}

impl Net {
    /// A polygon's corners, counter-clockwise from outside.
    pub(crate) fn corners(&self, p: &Polygon) -> &[Corner] {
        self.corners.get(p.start..p.start + p.len).unwrap_or(&[])
    }
}

/// A place in a ring: of a face, which of its vertices; of a vertex, which of its faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    owner: u32,
    at: u32,
}

const NOWHERE: Place = Place { owner: NONE, at: 0 };

/// Rings of places, one after another.
#[derive(Default)]
struct Rings {
    /// Where each ring starts, and how long it is.
    spans: Vec<(usize, u32)>,
    places: Vec<Place>,
}

impl Rings {
    fn push(&mut self, len: u32) -> Result<u32, JtError> {
        let number = u32::try_from(self.spans.len())
            .ok()
            .filter(|&n| n < NONE)
            .ok_or(Limit::Mesh)?;
        let n = len as usize;
        self.places.try_reserve(n).map_err(|_| Limit::Memory)?;
        self.spans.push((self.places.len(), len));
        self.places.resize(self.places.len() + n, NOWHERE);
        Ok(number)
    }

    fn len(&self, ring: u32) -> u32 {
        self.spans.get(ring as usize).map_or(0, |s| s.1)
    }

    fn slot(&self, at: Place) -> Option<usize> {
        let &(start, len) = self.spans.get(at.owner as usize)?;
        (at.at < len).then(|| start + at.at as usize)
    }

    /// What is at a place, if anything is.
    fn get(&self, at: Place) -> Option<Place> {
        let p = *self.places.get(self.slot(at)?)?;
        (p != NOWHERE).then_some(p)
    }

    /// Put `what` at an empty place.
    fn set(&mut self, at: Place, what: Place) -> Result<(), Fault> {
        let slot = self.slot(at).and_then(|i| self.places.get_mut(i));
        let slot = slot.filter(|p| **p == NOWHERE).ok_or(Fault::Rings)?;
        *slot = what;
        Ok(())
    }

    /// The place `by` 1 on, or back for -1, round its ring.
    fn next(&self, p: Place, by: i64) -> Place {
        let len = i64::from(self.len(p.owner)).max(1);
        Place {
            owner: p.owner,
            at: (i64::from(p.at) + by).rem_euclid(len) as u32,
        }
    }
}

/// An array and how far it has been read.
struct Symbols<'a, T>(std::slice::Iter<'a, T>);

impl<'a, T: Copy> Symbols<'a, T> {
    fn new(all: &'a [T]) -> Self {
        Self(all.iter())
    }
    fn next(&mut self) -> Result<T, Fault> {
        self.0.next().copied().ok_or(Fault::Symbols)
    }
    fn done(&self) -> bool {
        self.0.as_slice().is_empty()
    }
}

struct Decoder<'a> {
    degrees: [Symbols<'a, i32>; GROUPS],
    valences: Symbols<'a, i32>,
    split_faces: Symbols<'a, i32>,
    split_places: Symbols<'a, i32>,
    /// For each vertex, where it is in each of its faces.
    vertices: Rings,
    /// For each face, where it is in each of its vertices.
    faces: Rings,
    /// The faces not yet taken in.
    queue: VecDeque<u32>,
}

impl Decoder<'_> {
    /// Record that `of_vertex`, a place at a vertex, is `of_face`, a place in a face.
    fn join(&mut self, of_vertex: Place, of_face: Place) -> Result<(), Fault> {
        self.vertices.set(of_vertex, of_face)?;
        self.faces.set(of_face, of_vertex)
    }

    /// Go round a vertex from a place where its face is known, `way` 1 counter-clockwise or -1
    /// clockwise, as long as the edge crossed has its other vertex: that one's ring names the
    /// next face. Gives how many were found.
    ///
    /// Counter-clockwise, the edge between a face and the next is shared with the vertex
    /// before this one in the face; the next face is the one clockwise of the first at that
    /// vertex, and this vertex comes before that one in it. Clockwise it is the mirror of
    /// that.
    fn spread(&mut self, mut from: Place, way: i64) -> Result<usize, Fault> {
        let mut found = 0;
        loop {
            let in_face = self.vertices.get(from).ok_or(Fault::Rings)?;
            let Some(other) = self.faces.get(self.faces.next(in_face, -way)) else {
                return Ok(found);
            };
            if other.owner == from.owner {
                return Err(Fault::Rings);
            }
            let there = self
                .vertices
                .get(self.vertices.next(other, -way))
                .ok_or(Fault::Rings)?;
            let place = self.faces.next(there, -way);
            from = self.vertices.next(from, way);
            if let Some(known) = self.vertices.get(from) {
                return if known == place {
                    Ok(found)
                } else {
                    Err(Fault::Rings)
                };
            }
            self.join(from, place)?;
            found += 1;
        }
    }

    /// Take in the next vertex, at an empty place of a face or as the start of a piece.
    fn vertex(&mut self, at: Option<Place>) -> Result<(), JtError> {
        let valence = self.valences.next()?;
        let valence = u32::try_from(valence).map_err(|_| Fault::Symbols)?;
        if valence == 0 {
            return Err(Fault::Symbols.into());
        }
        let owner = self.vertices.push(valence)?;
        let mut known = 0;
        if let Some(at) = at {
            let first = Place { owner, at: 0 };
            self.join(first, at)?;
            known = 1 + self.spread(first, 1)? + self.spread(first, -1)?;
        }
        let array = degree_array(known);
        for at in 0..valence {
            let here = Place { owner, at };
            if self.vertices.get(here).is_some() {
                continue;
            }
            let degree = self.degrees.get_mut(array).ok_or(Fault::Symbols)?.next()?;
            let degree = u32::try_from(degree).map_err(|_| Fault::Symbols)?;
            if degree == 0 {
                self.met_again(here)?;
            } else {
                let face = self.faces.push(degree)?;
                self.join(here, Place { owner: face, at: 0 })?;
                self.queue.push_back(face);
            }
        }
        Ok(())
    }

    /// The face at `here` was met before.
    fn met_again(&mut self, here: Place) -> Result<(), JtError> {
        let owner = u32::try_from(self.split_faces.next()?).map_err(|_| Fault::Split)?;
        let at = u32::try_from(self.split_places.next()?).map_err(|_| Fault::Split)?;
        self.join(here, Place { owner, at })
            .map_err(|_| Fault::Split)?;
        self.spread(here, 1)?;
        self.spread(here, -1)?;
        Ok(())
    }

    /// Take in every vertex.
    fn run(&mut self) -> Result<(), JtError> {
        while !self.valences.done() {
            self.vertex(None)?;
            while let Some(owner) = self.queue.pop_front() {
                // A place once filled stays filled, and the first one is.
                for at in 1..self.faces.len(owner) {
                    let at = Place { owner, at };
                    if self.faces.get(at).is_none() {
                        self.vertex(Some(at))?;
                    }
                }
            }
        }
        let used = self.degrees.iter().all(Symbols::done)
            && self.split_faces.done()
            && self.split_places.done();
        if used {
            Ok(())
        } else {
            Err(Fault::Symbols.into())
        }
    }

    /// The record of each place of each face, by the masks, and how many there are. A bit
    /// that is set starts a new record; the others go on with the one clockwise of them.
    fn records(&self, coded: &Coded) -> Result<(Vec<u32>, usize), JtError> {
        let mut out = Vec::new();
        out.try_reserve_exact(self.faces.places.len())
            .map_err(|_| Limit::Memory)?;
        let mut groups = coded.masks.each_ref().map(|m| Symbols::new(m));
        let mut high = Symbols::new(&coded.masks_high);
        let mut long = coded
            .masks_long
            .iter()
            .flat_map(|&w| (0..32).map(move |i| w >> i & 1 == 1));
        let mut count = 0_u32;
        let mut long_bits = 0;
        for &(start, degree) in &self.faces.spans {
            let degree = degree as usize;
            let mut mask = 0_u64;
            if degree <= LONG {
                let group = mask_group(degree);
                let low = groups.get_mut(group).ok_or(Fault::Masks)?.next()?;
                mask = u64::from(low.cast_unsigned());
                if group == GROUPS - 1 {
                    mask |= u64::from(high.next()?.cast_unsigned()) << 32;
                }
                if degree < LONG && mask >> degree != 0 {
                    return Err(Fault::Masks.into());
                }
            } else {
                long_bits += degree;
            }
            let before = count;
            for i in 0..degree {
                let new = if degree <= LONG {
                    mask >> i & 1 == 1
                } else {
                    long.next().ok_or(Fault::Symbols)?
                };
                if new {
                    count = count.checked_add(1).ok_or(Limit::Mesh)?;
                }
                out.push(if count == before { NONE } else { count - 1 });
            }
            // The places before the first bit go on with the last record.
            if count > before {
                for r in out.iter_mut().skip(start).take_while(|r| **r == NONE) {
                    *r = count - 1;
                }
            }
        }
        let words = long_bits.div_ceil(32);
        let used = groups.iter().all(Symbols::done) && high.done();
        if !used || coded.masks_long.len() != words || long.any(|bit| bit) {
            return Err(Fault::Symbols.into());
        }
        Ok((out, count as usize))
    }
}

/// The sum of numbers none of which is negative.
fn sum<'a>(all: impl IntoIterator<Item = &'a i32>) -> Option<u64> {
    all.into_iter()
        .try_fold(0_u64, |s, &x| Some(s + u64::try_from(x).ok()?))
}

/// The mesh the arrays describe. `most`: points, and polygons with covers.
pub(crate) fn decode(coded: &Coded, most: usize) -> Result<Net, JtError> {
    let n = coded.valences.len();
    if coded.groups.len() != n || coded.flags.len() != n {
        return Err(Fault::Symbols.into());
    }
    let points = coded.degrees.iter().flatten().filter(|&&d| d != 0).count();
    // Every vertex of a face is a face of that vertex: the two sums are of the same places.
    // Checked first, as a number costs the file nothing and a place takes memory here.
    let places = sum(&coded.valences).ok_or(Fault::Symbols)?;
    if sum(coded.degrees.iter().flatten()) != Some(places) {
        return Err(Fault::Symbols.into());
    }
    if points > most || n > most.saturating_mul(2) || places > (most as u64).saturating_mul(6) {
        return Err(Limit::Mesh.into());
    }
    // By Euler's formula a closed net has as many edges as vertices and faces, less two for
    // each piece and two more for each handle, and a handle takes a face met again. So a few
    // numbers that state long rings are not a net, and take no memory here.
    let sides = (n + points + 2 * coded.split_faces.len()) as u64;
    if places > 2 * sides {
        return Err(Fault::Rings.into());
    }

    let mut decoder = Decoder {
        degrees: coded.degrees.each_ref().map(|d| Symbols::new(d)),
        valences: Symbols::new(&coded.valences),
        split_faces: Symbols::new(&coded.split_faces),
        split_places: Symbols::new(&coded.split_places),
        vertices: Rings::default(),
        faces: Rings::default(),
        queue: VecDeque::new(),
    };
    decoder.run()?;
    let (record_of, records) = decoder.records(coded)?;

    let mut net = Net {
        points,
        records,
        ..Net::default()
    };
    let about = decoder.vertices.spans.iter().enumerate();
    let about = about.zip(coded.groups.iter().zip(&coded.flags));
    for ((owner, &(_, len)), (&group, &flag)) in about {
        match flag {
            0 => {}
            1 => continue,
            _ => return Err(Fault::Symbols.into()),
        }
        let start = net.corners.len();
        for at in 0..len {
            let here = Place {
                owner: owner as u32,
                at,
            };
            let place = decoder.vertices.get(here).ok_or(Fault::Rings)?;
            let slot = decoder.faces.slot(place).ok_or(Fault::Rings)?;
            net.corners.push(Corner {
                point: place.owner,
                record: record_of.get(slot).copied().unwrap_or(NONE),
            });
        }
        net.polygons.push(Polygon {
            group,
            start,
            len: len as usize,
        });
    }
    Ok(net)
}
