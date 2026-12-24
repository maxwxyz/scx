// Written for solidcorex. Apache-2.0.
//! A triangle mesh as a shape segment's data (§6.1.1, §6.1.4).
//!
//! The topology coder the format stores triangles by works on the dual of a closed mesh: a dual
//! vertex is a triangle, or a cover that closes a hole, and a dual face is a point. Its
//! description leaves open how it goes on from one triangle to the next
//! (`docs/research/113-jt.md`). So each triangle is written as a closed piece of its own: the
//! triangle and one cover on the same three points. The coder then starts anew for each, and
//! what the description leaves open does not arise but for the conventions named below.

use scx_tess_model::Mesh;

use crate::element::HEADER;
use crate::error::{JtError, Limit, MeshFault};
use crate::hash;
use crate::kinds;
use crate::out::Out;
use crate::unit::Unit;

/// The vertex bindings: points of three coordinates, and normals.
const POINTS: u64 = 1 << 1;
const NORMALS: u64 = 1 << 3;
/// The arrays of face degrees, and of attribute masks.
const GROUPS: usize = 8;
/// The most triangles of one shape: three points each in a packet whose length in bits is an
/// `i32`.
const MOST: usize = (i32::MAX as usize / 32) / 3;

/// A mesh's triangles as the file takes them.
#[derive(Clone, Debug)]
pub(crate) struct Triangles {
    /// The corners, three for each triangle, in the file's unit.
    points: Vec<[f32; 3]>,
    /// The normals at the corners; empty where the mesh has none.
    normals: Vec<[f32; 3]>,
    /// Each triangle's face group.
    groups: Vec<u32>,
    /// The corners of the box around the points.
    pub(crate) bounds: [[f32; 3]; 2],
    /// The area in the file's unit.
    pub(crate) area: f64,
}

impl Triangles {
    /// Check a mesh and turn it into the file's numbers.
    pub(crate) fn new(mesh: &Mesh, unit: Unit) -> Result<Self, JtError> {
        let n = mesh.triangles.len();
        if n > MOST {
            return Err(Limit::Written.into());
        }
        let has = |len: usize| len == 0 || len == n;
        if !has(mesh.normals.len()) || !has(mesh.face_of.len()) {
            return Err(MeshFault::Lengths.into());
        }
        let single = |p: [f64; 3], by: f64| {
            let p = p.map(|x| (x / by) as f32);
            if p.iter().all(|x| x.is_finite()) {
                Ok(p)
            } else {
                Err(MeshFault::NotFinite)
            }
        };
        let mut points = Vec::new();
        points.try_reserve_exact(3 * n).map_err(|_| Limit::Memory)?;
        let mut area = 0.0;
        for corners in &mesh.triangles {
            let mut p = [scx_num::vector3d::Point3::new(0.0, 0.0, 0.0); 3];
            for (p, &i) in p.iter_mut().zip(corners) {
                let i = usize::try_from(i).map_err(|_| MeshFault::NoPoint)?;
                *p = *mesh.positions.get(i).ok_or(MeshFault::NoPoint)?;
                points.push(single(p.to_array(), unit.mm())?);
            }
            let [a, b, c] = p;
            area += 0.5 * (b - a).cross(c - a).length() / (unit.mm() * unit.mm());
        }
        let mut normals = Vec::new();
        normals
            .try_reserve_exact(3 * mesh.normals.len())
            .map_err(|_| Limit::Memory)?;
        for normal in mesh.normals.iter().flatten() {
            normals.push(single([normal.x, normal.y, normal.z], 1.0)?);
        }
        // Face groups count from 0 in the order of the faces' numbers (§11.13).
        let mut faces: Vec<u32> = mesh.face_of.iter().map(|f| f.raw()).collect();
        faces.sort_unstable();
        faces.dedup();
        let group = |f: u32| faces.partition_point(|&g| g < f) as u32;
        let groups = if mesh.face_of.is_empty() {
            vec![0; n]
        } else {
            mesh.face_of.iter().map(|f| group(f.raw())).collect()
        };
        let mut bounds = [[0.0; 3]; 2];
        if let Some(&first) = points.first() {
            bounds = points.iter().fold([first; 2], |[mut low, mut high], p| {
                for ((l, h), &x) in low.iter_mut().zip(&mut high).zip(p) {
                    *l = l.min(x);
                    *h = h.max(x);
                }
                [low, high]
            });
        }
        Ok(Self {
            points,
            normals,
            groups,
            bounds,
            area,
        })
    }

    /// How many triangles there are.
    pub(crate) const fn len(&self) -> usize {
        self.groups.len()
    }

    /// The hash of all the numbers by a seed.
    pub(crate) fn hash(&self, seed: u32) -> u32 {
        let sum = hash::words(&self.groups, seed);
        let all = self.points.iter().chain(&self.normals);
        all.fold(sum, |sum, p| hash::words(&p.map(f32::to_bits), sum))
    }

    /// Which data each point has.
    pub(crate) const fn bindings(&self) -> u64 {
        if self.normals.is_empty() {
            POINTS
        } else {
            POINTS | NORMALS
        }
    }

    /// The shape segment's data: one element.
    pub(crate) fn write(&self, mut out: Out) -> Result<Out, JtError> {
        let start = out.bytes.len();
        out.i32(0);
        out.guid(kinds::TRIANGLE_DATA);
        out.u8(4);
        out.i32(1);
        // The versions of the base data and the vertex shape's data.
        out.u8(1);
        out.u8(1);
        out.u64(self.bindings());
        // The mesh's version, the number its points are known by, and the coded mesh's version.
        out.u8(1);
        out.u32(1);
        out.u8(1);
        self.topology(&mut out)?;
        self.records(&mut out)?;
        out.u8(1);
        // The element's length counts its data (`element::Counts::Data`).
        let length = out.bytes.len() - start - 4 - HEADER;
        let mut head = Out::new(out.order);
        head.count(length)?;
        if let Some(place) = out.bytes.get_mut(start..start + 4) {
            place.copy_from_slice(&head.bytes);
        }
        Ok(out)
    }

    /// What the coder emits: for each piece the valence of the triangle, the degrees of its
    /// three points and the valence of the cover, which meets nothing new.
    fn topology(&self, out: &mut Out) -> Result<(), JtError> {
        let n = self.len();
        // Each point is on two faces, the triangle and the cover.
        let degrees = vec![2_u32; 3 * n];
        let valences = vec![3_u32; 2 * n];
        // A cover is in its triangle's group, by convention.
        let groups: Vec<u32> = self.groups.iter().flat_map(|&g| [g, g]).collect();
        let flags: Vec<u16> = (0..n).flat_map(|_| [0, 1]).collect();
        // One bit for each face around the point, the triangle's first: it starts a new record,
        // and the cover, which draws nothing, goes on with it. The first face's bit is the
        // lowest, by convention; were it the highest of the two, there would still be one
        // record.
        let masks = vec![1_u32; 3 * n];

        // The degrees of faces met with a piece's first vertex go in the first array, by
        // convention, and the masks of the lowest degree in the first group.
        out.packet(degrees.iter().copied())?;
        for _ in 1..GROUPS {
            out.packet([].into_iter())?;
        }
        out.packet(valences.iter().copied())?;
        out.packet(groups.iter().copied())?;
        out.packet_of_steps(flags.iter().map(|&f| f.into()))?;
        out.packet(masks.iter().copied())?;
        // The other seven groups, and the high halves of the last.
        for _ in 1..=GROUPS {
            out.packet([].into_iter())?;
        }
        // The masks longer than 64 bits: a plain count. Then the split faces and their places.
        out.i32(0);
        out.packet([].into_iter())?;
        out.packet([].into_iter())?;

        let none = |mut sum: u32, arrays: usize| {
            for _ in 0..arrays {
                sum = hash::words(&[], sum);
            }
            sum
        };
        let sum = none(hash::words(&degrees, 0), GROUPS - 1);
        let sum = hash::words(&groups, hash::words(&valences, sum));
        let sum = hash::words(&masks, hash::halves(&flags, sum));
        // The seven other groups, the last one's high halves, the long masks, the split faces
        // and their places.
        out.u32(none(sum, GROUPS + 3));
        Ok(())
    }

    /// The points and normals, as they are: no quantising (§6.1.4, §10.2.3, §10.2.4).
    fn records(&self, out: &mut Out) -> Result<(), JtError> {
        out.u64(self.bindings());
        // The bits per point, normal, texture coordinate and colour: none are quantised.
        out.u32(0);
        out.count(self.points.len())?;
        if self.points.is_empty() {
            return Ok(());
        }
        // One record for each bit set in the masks.
        out.count(self.points.len())?;

        out.count(self.points.len())?;
        out.u8(3);
        let [low, high] = self.bounds;
        for (l, h) in low.into_iter().zip(high) {
            out.f32(l);
            out.f32(h);
            out.u8(0);
        }
        let sum = components(out, &self.points, Out::packet_of_steps)?;
        out.u32(sum);

        if !self.normals.is_empty() {
            out.count(self.normals.len())?;
            out.u8(3);
            out.u8(0);
            let sum = components(out, &self.normals, Out::packet)?;
            out.u32(sum);
        }
        Ok(())
    }
}

/// How [`components`] writes one component's bits.
type Write = fn(&mut Out, std::vec::IntoIter<u32>) -> Result<(), JtError>;

/// The first, second and third components' bits, each a packet, and their hash: each value
/// hashed by itself.
fn components(out: &mut Out, all: &[[f32; 3]], write: Write) -> Result<u32, JtError> {
    let mut sum = 0;
    for i in 0..3 {
        let bits: Vec<u32> = all
            .iter()
            .filter_map(|p| p.get(i).map(|x| x.to_bits()))
            .collect();
        for &x in &bits {
            sum = hash::words(&[x], sum);
        }
        write(out, bits.into_iter())?;
    }
    Ok(sum)
}
