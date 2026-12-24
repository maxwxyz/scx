// Written for solidcorex. Apache-2.0.
//! [`ShapeMesh`]: the triangles of one shape at one level of detail (§6.1).
//!
//! A shape segment holds one level of detail. [`Component::shapes`] names the segment of each,
//! and [`Component::meshes`] reads those of one level.
//!
//! The way a file codes a mesh's connections is described only in part, and this crate fills
//! the rest by rules of its own (`docs/research/113-jt.md`). A mesh coded by others is refused
//! with [`Unsupported::Topology`], not read wrongly: the file states hashes and counts for its
//! arrays, and all of them have to fit.

use scx_interchange::triangulate::triangulate_face;
use scx_num::vector3d::{Point3, UnitVec3, Vec3};
use scx_tess_model::{FaceIndex, Mesh};

use crate::bytes::ByteOrder;
use crate::coding::hash::{hash16, hash32};
use crate::coding::normal;
use crate::coding::packet::{Packets, Predictor};
use crate::coding::quantise::{ColourQuantiser, Quantiser};
use crate::coding::{CodingError, Damage, Input};
use crate::element::Element;
use crate::error::{Checked, Finding, JtError, Limit, Refusal, TopologyFault, Unsupported};
use crate::file::{File, Segment, SegmentKind};
use crate::hash::halves;
use crate::kinds;
use crate::limits::Limits;
use crate::structure::{Colour, Component};
use crate::topology::{self, Coded, Corner, Net};
use crate::unit::Unit;

/// The most values a packet may give for each byte of the segment, besides [`FREE`]. A mesh of
/// any use has points that differ, so a point takes some bits, and with its triangles it has a
/// few tens of values.
const VALUES_PER_BYTE: usize = 256;
/// The values a segment may give whatever its size.
const FREE: usize = 1 << 16;
/// The values stored for each point or triangle, at the most.
const VALUES_EACH: usize = 32;
/// The most corners of a polygon that is cut into triangles: the time to cut one grows faster
/// than its size.
const CORNERS: usize = 1 << 12;

// The bits of the bindings (Table 45).
const POINTS: u64 = 0b111;
const NORMALS: u64 = 1 << 3;
const COLOURS: u64 = 0b11 << 4;

/// The triangles of one shape at one level of detail.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeMesh {
    /// The level of detail its segment is for, 0 the finest; `None` where the segment is for
    /// several or does not say.
    pub level: Option<u8>,
    /// The triangles, in millimetres, before the shape's own placement
    /// ([`Shape::placement`](crate::Shape::placement)). A triangle's face is its face group.
    /// Where the file has no normals they are those of the triangles, zero for one without
    /// area. There are no edges, and no chord bound: the file states a tolerance for the whole
    /// component, [`Component::chord`].
    pub mesh: Mesh,
    /// Whether the file has normals.
    pub has_normals: bool,
    /// Each triangle's colours at its corners; empty where the file has none.
    pub colours: Vec<[Colour; 3]>,
    /// How far a point may be from the one its writer had, in millimetres, by the steps the
    /// file rounds to; 0 where it holds the points as they were.
    pub rounding: f64,
    /// What the read noticed.
    pub findings: Vec<Finding>,
}

impl Component {
    /// Read this component's shapes at one level of detail, 0 the finest: for each, its place in
    /// [`Component::shapes`] and its mesh, or why there is none.
    #[must_use]
    pub fn meshes(
        &self,
        file: &File<'_>,
        level: u32,
        limits: &Limits,
    ) -> Vec<(usize, Result<ShapeMesh, JtError>)> {
        let mm = self.unit.map_or(1.0, Unit::mm);
        let of_level = self
            .shapes
            .iter()
            .enumerate()
            .filter(|s| s.1.level == level);
        of_level
            .filter_map(|(i, shape)| {
                let segment = file.segment(shape.segment?, limits);
                Some((i, segment.and_then(|s| ShapeMesh::read(&s, mm, limits))))
            })
            .collect()
    }
}

impl ShapeMesh {
    /// Read a shape segment, whose lengths are in units of `mm` millimetres.
    ///
    /// # Errors
    ///
    /// [`Unsupported::ShapeData`] for a segment without triangles or polygons, and
    /// [`Unsupported::Topology`] for one whose connections do not come out; [`Limit::Mesh`] past
    /// that limit, or where its packets give more than [`Limits::unpacked`]; a [`Refusal`] for data that is cut off, damaged or does not have its
    /// stated hash.
    pub fn read(segment: &Segment<'_>, mm: f64, limits: &Limits) -> Result<Self, JtError> {
        let element = Element::only(segment.bytes())?;
        if ![kinds::TRIANGLE_DATA, kinds::POLYGON_DATA].contains(&element.type_id) {
            return Err(Unsupported::ShapeData(element.type_id).into());
        }
        let mut data = element.data;
        let order = data.order();
        let data = data.take(data.left())?;
        let values = (data.len().saturating_mul(VALUES_PER_BYTE)).saturating_add(FREE);
        let mut reading = Reading {
            input: Input::new(data, order == ByteOrder::Big),
            packets: Packets {
                // A shape segment is never packed as a whole (Table 6).
                in_packed_segment: false,
                values: values
                    .min(limits.mesh.saturating_mul(VALUES_EACH))
                    .min(limits.unpacked / size_of::<i64>()),
            },
            findings: Vec::new(),
        };
        let net = topology::decode(&reading.topology()?, limits.mesh)?;
        let records = reading.records(&net)?;
        let mut out = build(&net, &records, mm, limits)?;
        out.level = match segment.kind {
            SegmentKind::Shape(level) => level,
            _ => None,
        };
        out.findings.extend(reading.findings);
        Ok(out)
    }
}

/// What the file has at the points.
#[derive(Default)]
struct Records {
    points: Vec<Point3>,
    /// How far each is from its writer's, in the file's unit.
    rounding: f64,
    normals: Option<Vec<Vec3>>,
    colours: Option<Vec<Colour>>,
}

/// A place in a shape's data.
struct Reading<'a> {
    input: Input<'a>,
    packets: Packets,
    findings: Vec<Finding>,
}

impl Reading<'_> {
    fn i32s(&mut self, predictor: Predictor) -> Result<Vec<i32>, CodingError> {
        self.packets.i32s(&mut self.input, predictor)
    }

    /// Eight packets.
    fn eight(&mut self) -> Result<[Vec<i32>; topology::GROUPS], CodingError> {
        let mut out: [Vec<i32>; topology::GROUPS] = Default::default();
        for a in &mut out {
            *a = self.i32s(Predictor::Null)?;
        }
        Ok(out)
    }

    /// The arrays of the connections, compared with their hash (Figures 86, 89, 92 and 93).
    fn topology(&mut self) -> Result<Coded, JtError> {
        let input = &mut self.input;
        // The versions of the base data and the vertex shape's, and the bindings, which stand
        // again beside the points.
        input.take(1 + 1 + 8)?;
        // The mesh's version, the number its points are known by, and the coded mesh's version.
        input.take(1 + 4 + 1)?;
        let coded = Coded {
            degrees: self.eight()?,
            valences: self.i32s(Predictor::Null)?,
            groups: self.i32s(Predictor::Null)?,
            flags: self.i32s(Predictor::Lag1)?,
            masks: self.eight()?,
            masks_high: self.i32s(Predictor::Null)?,
            masks_long: self.input.vec_u32()?,
            split_faces: self.i32s(Predictor::Lag1)?,
            split_places: self.i32s(Predictor::Null)?,
        };
        let stated = self.input.u32()?;
        // The flags alone are hashed as 16-bit values, and how those make up words is not said:
        // one to a word, or two.
        let fits = [halves, hash16]
            .into_iter()
            .any(|narrow| hash_of(&coded, narrow) == stated);
        if fits {
            Ok(coded)
        } else {
            Err(TopologyFault::Hash.into())
        }
    }

    /// What is at the points (Figure 94).
    fn records(&mut self, net: &Net) -> Result<Records, JtError> {
        let bindings = self.input.u64()?;
        // The bits per point, normal, texture coordinate and colour: each array has its own.
        self.input.take(4)?;
        let mut out = Records::default();
        if self.input.count()? != net.points {
            return Err(Refusal::MeshCounts.into());
        }
        if net.points == 0 {
            return Ok(out);
        }
        if self.input.count()? != net.records {
            return Err(Refusal::MeshCounts.into());
        }
        if bindings & POINTS == 0 {
            return Err(Refusal::MeshCounts.into());
        }
        (out.points, out.rounding) = self.points(net.points)?;
        if bindings & NORMALS != 0 {
            out.normals = Some(self.normals(net.records)?);
        }
        if bindings & COLOURS != 0 {
            out.colours = Some(self.colours(net.records)?);
        }
        if bindings & !(POINTS | NORMALS | COLOURS) != 0 {
            self.findings.push(Finding::PointData);
        }
        Ok(out)
    }

    /// The count and components an array of `n` records starts with.
    fn start(&mut self, n: usize, components: &[u8]) -> Result<u8, JtError> {
        let count = self.input.count()?;
        let each = self.input.u8()?;
        if count != n || !components.contains(&each) {
            return Err(Refusal::MeshCounts.into());
        }
        Ok(each)
    }

    /// `each` packets of `n` numbers held as they are.
    ///
    /// Where the reference's text and its field's type differ on whether steps are stored
    /// (§10.2.4 to §10.2.6), the hash decides: the numbers are read as they stand, and as steps
    /// where that does not fit; points are always steps. The second answer is whether either
    /// did.
    fn exact(
        &mut self,
        n: usize,
        each: u8,
        what: Checked,
    ) -> Result<(Vec<Vec<f32>>, bool), JtError> {
        let mut raw = Vec::new();
        for _ in 0..each {
            let packet = self.i32s(Predictor::Null)?;
            if packet.len() != n {
                return Err(Refusal::MeshCounts.into());
            }
            raw.push(packet);
        }
        let stated = self.input.u32()?;
        let mut fits = false;
        let ways: &[bool] = match what {
            Checked::Points => &[true],
            _ => &[false, true],
        };
        for &steps in ways {
            let mut now = raw.clone();
            if steps {
                for packet in &mut now {
                    let mut last = 0_i32;
                    for v in packet {
                        last = last.wrapping_add(*v);
                        *v = last;
                    }
                }
            }
            // Each number is hashed by itself.
            let words = now.iter().flatten().map(|v| v.cast_unsigned());
            fits = words.fold(0, |h, w| hash32(&[w], h)) == stated;
            if fits {
                raw = now;
                break;
            }
        }
        let number = |v: i32| f32::from_bits(v.cast_unsigned());
        let mut out = Vec::new();
        for packet in raw {
            let packet: Vec<f32> = packet.into_iter().map(number).collect();
            if !packet.iter().all(|x| x.is_finite()) {
                // What does not have its hash says nothing about its numbers.
                let cause = if fits {
                    Refusal::NotFinite
                } else {
                    Refusal::Hash(what)
                };
                return Err(cause.into());
            }
            out.push(packet);
        }
        Ok((out, fits))
    }

    /// The points, and how far they are from their writer's (§10.2.3).
    fn points(&mut self, n: usize) -> Result<(Vec<Point3>, f64), JtError> {
        self.start(n, &[3])?;
        let mut axes = Vec::new();
        for _ in 0..3 {
            axes.push(Quantiser::read(&mut self.input)?);
        }
        let bits = axes.first().map_or(0, |q| q.bits);
        if axes.iter().any(|q| q.bits != bits) {
            return Err(CodingError::from(Damage::Quantiser).into());
        }
        let mut coordinates = Vec::new();
        if bits == 0 {
            let (exact, fits) = self.exact(n, 3, Checked::Points)?;
            if !fits {
                return Err(Refusal::Hash(Checked::Points).into());
            }
            for axis in exact {
                coordinates.push(axis.into_iter().map(f64::from).collect::<Vec<_>>());
            }
        } else {
            let mut hash = 0;
            let mut codes = Vec::new();
            for _ in 0..3 {
                let packet = self.packets.u32s(&mut self.input, Predictor::Lag1)?;
                if packet.len() != n {
                    return Err(Refusal::MeshCounts.into());
                }
                hash = hash32(&packet, hash);
                codes.push(packet);
            }
            if self.input.u32()? != hash {
                return Err(Refusal::Hash(Checked::Points).into());
            }
            for (codes, q) in codes.into_iter().zip(&axes) {
                let axis = codes.into_iter().map(|c| q.value(c));
                coordinates.push(axis.collect::<Result<Vec<_>, _>>()?);
            }
        }
        let [x, y, z] = coordinates.as_slice() else {
            return Err(Refusal::MeshCounts.into());
        };
        let points = x.iter().zip(y).zip(z);
        let points = points.map(|((&x, &y), &z)| Point3::new(x, y, z)).collect();
        let half = axes.iter().map(|q| q.step() / 2.0);
        Ok((points, half.map(|h| h * h).sum::<f64>().sqrt()))
    }

    /// The normals (§10.2.4).
    fn normals(&mut self, n: usize) -> Result<Vec<Vec3>, JtError> {
        self.start(n, &[3])?;
        let bits = self.input.u8()?;
        if bits == 0 {
            let (exact, fits) = self.exact(n, 3, Checked::Normals)?;
            let [x, y, z] = exact.as_slice() else {
                return Err(Refusal::MeshCounts.into());
            };
            if !fits {
                return Err(Refusal::Hash(Checked::Normals).into());
            }
            let all = x.iter().zip(y).zip(z);
            return Ok(all
                .map(|((&x, &y), &z)| Vec3::new(x.into(), y.into(), z.into()))
                .collect());
        }
        let codes = self.packets.u32s(&mut self.input, Predictor::Null)?;
        if codes.len() != n {
            return Err(Refusal::MeshCounts.into());
        }
        if self.input.u32()? != hash32(&codes, 0) {
            return Err(Refusal::Hash(Checked::Normals).into());
        }
        let normal = |c| normal::direction(c, bits).map(|[x, y, z]| Vec3::new(x, y, z));
        Ok(codes
            .into_iter()
            .map(normal)
            .collect::<Result<_, CodingError>>()?)
    }

    /// The colours (§10.2.6).
    fn colours(&mut self, n: usize) -> Result<Vec<Colour>, JtError> {
        let each = self.start(n, &[3, 4])?;
        let bits = self.input.u8()?;
        if bits > 0 {
            let q = ColourQuantiser::read(&mut self.input)?;
            let codes = self.packets.u32s(&mut self.input, Predictor::Null)?;
            if codes.len() != n {
                return Err(Refusal::MeshCounts.into());
            }
            if self.input.u32()? != hash32(&codes, 0) {
                return Err(Refusal::Hash(Checked::Colours).into());
            }
            let colour = |c| {
                q.value(c).map(|[r, g, b, a]| Colour {
                    rgb: [r, g, b].map(|x| x as f32),
                    alpha: if each == 4 { a as f32 } else { 1.0 },
                })
            };
            return Ok(codes
                .into_iter()
                .map(colour)
                .collect::<Result<_, CodingError>>()?);
        }
        let (exact, fits) = self.exact(n, each, Checked::Colours)?;
        if !fits {
            self.findings.push(Finding::ColourHash);
        }
        let mut all = exact.into_iter();
        let (Some(r), Some(g), Some(b)) = (all.next(), all.next(), all.next()) else {
            return Err(Refusal::MeshCounts.into());
        };
        let alpha = all.next().unwrap_or_else(|| vec![1.0; n]);
        let rgb = r.into_iter().zip(g).zip(b);
        Ok(rgb
            .zip(alpha)
            .map(|(((r, g), b), alpha)| Colour {
                rgb: [r, g, b],
                alpha,
            })
            .collect())
    }
}

/// The hash of the connections' arrays, the flags' by `narrow`.
fn hash_of(c: &Coded, narrow: fn(&[u16], u32) -> u32) -> u32 {
    let add = |seed: u32, all: &Vec<i32>| {
        let words: Vec<u32> = all.iter().map(|v| v.cast_unsigned()).collect();
        hash32(&words, seed)
    };
    let hash = c.degrees.iter().fold(0, add);
    let hash = add(add(hash, &c.valences), &c.groups);
    let flags: Vec<u16> = c.flags.iter().map(|&f| f as u16).collect();
    let hash = c.masks.iter().fold(narrow(&flags, hash), add);
    let hash = hash32(&c.masks_long, add(hash, &c.masks_high));
    add(add(hash, &c.split_faces), &c.split_places)
}

/// The triangles of a net and what is at its points.
fn build(net: &Net, at: &Records, mm: f64, limits: &Limits) -> Result<ShapeMesh, JtError> {
    let positions: Vec<Point3> = at
        .points
        .iter()
        .map(|p| (p.to_vec() * mm).to_point())
        .collect();
    let mut out = ShapeMesh {
        level: None,
        mesh: Mesh::default(),
        has_normals: at.normals.is_some(),
        colours: Vec::new(),
        rounding: at.rounding * mm,
        findings: Vec::new(),
    };
    let (mut along, mut against) = (0_usize, 0_usize);
    for polygon in &net.polygons {
        let corners = net.corners(polygon);
        let group = u32::try_from(polygon.group).map_err(|_| TopologyFault::Symbols)?;
        for t in cut(corners, &positions)? {
            if out.mesh.triangles.len() >= limits.mesh {
                return Err(Limit::Mesh.into());
            }
            let ids = t.map(|c| c.point);
            let mut p = [Point3::new(0.0, 0.0, 0.0); 3];
            for (p, &i) in p.iter_mut().zip(&ids) {
                *p = *positions.get(i as usize).ok_or(Refusal::MeshCounts)?;
            }
            let [a, b, c] = p;
            let flat = (b - a).cross(c - a);
            let mut normals = [flat.normalized().map_or(Vec3::ZERO, UnitVec3::as_vec); 3];
            if let Some(all) = &at.normals {
                for (n, c) in normals.iter_mut().zip(&t) {
                    *n = *all.get(c.record as usize).ok_or(TopologyFault::Masks)?;
                    match n.dot(flat) {
                        d if d > 0.0 => along += 1,
                        d if d < 0.0 => against += 1,
                        _ => {}
                    }
                }
            }
            if let Some(all) = &at.colours {
                let [a, b, c] = t.map(|c| all.get(c.record as usize).copied());
                match (a, b, c) {
                    (Some(a), Some(b), Some(c)) => out.colours.push([a, b, c]),
                    _ => return Err(TopologyFault::Masks.into()),
                }
            }
            out.mesh.triangles.push(ids);
            out.mesh.normals.push(normals);
            out.mesh.face_of.push(FaceIndex::new(group));
        }
    }
    if against > along {
        out.findings.push(Finding::NormalsAgainst);
    }
    out.mesh.positions = positions;
    Ok(out)
}

/// A polygon as triangles: itself, or cut in its own plane. One without area is cut from its
/// first corner.
fn cut(corners: &[Corner], positions: &[Point3]) -> Result<Vec<[Corner; 3]>, JtError> {
    match *corners {
        // Two corners enclose nothing.
        [] | [_] | [_, _] => return Ok(Vec::new()),
        [a, b, c] => return Ok(vec![[a, b, c]]),
        _ => {}
    }
    if corners.len() > CORNERS {
        return Err(Limit::Mesh.into());
    }
    let mut ring = Vec::new();
    for c in corners {
        let p = positions.get(c.point as usize).ok_or(Refusal::MeshCounts)?;
        ring.push(*p);
    }
    let (_, triangles) = triangulate_face(&ring, &[]);
    let out: Vec<[Corner; 3]> = triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| corners.get(i as usize).copied());
            Some([a?, b?, c?])
        })
        .collect();
    if !out.is_empty() {
        return Ok(out);
    }
    let (first, rest) = corners.split_first().ok_or(Refusal::MeshCounts)?;
    let pairs = rest.iter().zip(rest.iter().skip(1));
    Ok(pairs.map(|(&b, &c)| [*first, b, c]).collect())
}
