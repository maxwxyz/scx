// Written for solidcorex. Apache-2.0.
//! Meshes in files made here.
//!
//! Truth: the points, triangles, volume and area that went in, the exact figures of a block and
//! of a prism, and Euler's count. The coder these files go through (`coder`) follows the rules
//! this crate chose where the reference is silent, so **a round trip here does not show that
//! another program's file reads**: no JT file with free terms exists to try.

use scx_num::fmath;
use scx_num::vector3d::{Point3, Vec3};

use super::coder::{AS_THEY_ARE, Drawn, Encoded, Style, encode, shape};
use super::pack::{Codec, Out as Bytes, packet, spoil, xz_stored};
use super::{GRAPH, Out, PLAIN, Scene, file, read, two_blocks};
use crate::bytes::ByteOrder;
use crate::coding::{CodingError, Damage, Unread};
use crate::guid::Guid;
use crate::{
    Checked, File, Finding, JtError, Limit, Limits, Refusal, SegmentKind, ShapeMesh, TopologyFault,
    Unsupported, kinds,
};

/// A prism over a convex polygon: caps cut into triangles from the first point, walls in two.
fn prism(base: &[[f64; 2]], height: f64) -> Drawn {
    let n = base.len();
    let mut d = Drawn::default();
    for z in [0.0, height] {
        d.points.extend(base.iter().map(|&[x, y]| [x, y, z]));
    }
    let mut add = |t: [usize; 3], normal: [f64; 3], group: usize| {
        d.polygons.push(t.to_vec());
        d.normals.push(vec![normal; 3]);
        d.groups.push(group as i32);
    };
    for i in 1..n - 1 {
        add([0, i + 1, i], [0.0, 0.0, -1.0], 0);
        add([n, n + i, n + i + 1], [0.0, 0.0, 1.0], 1);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (x, y) = (base[j][1] - base[i][1], base[i][0] - base[j][0]);
        let normal = [x / (x * x + y * y).sqrt(), y / (x * x + y * y).sqrt(), 0.0];
        add([i, j, n + j], normal, 2 + i);
        add([i, n + j, n + i], normal, 2 + i);
    }
    d
}

fn block() -> Drawn {
    prism(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]], 5.0)
}

fn cylinder(sides: u32) -> Drawn {
    let at = |i| f64::from(i) * core::f64::consts::TAU / f64::from(sides);
    let base: Vec<_> = (0..sides)
        .map(|i| [10.0 * fmath::cos(at(i)), 10.0 * fmath::sin(at(i))])
        .collect();
    prism(&base, 30.0)
}

/// A ring of `n` by `m` quads.
fn torus(n: usize, m: usize) -> Drawn {
    let turn = |i: usize, n: usize| i as f64 / n as f64 * core::f64::consts::TAU;
    let mut d = Drawn::default();
    for i in 0..n {
        for j in 0..m {
            let (a, b) = (turn(i, n), turn(j, m));
            let r = 10.0 + 3.0 * fmath::cos(b);
            let z = 3.0 * fmath::sin(b);
            d.points.push([r * fmath::cos(a), r * fmath::sin(a), z]);
            let at = |i: usize, j: usize| i % n * m + j % m;
            d.polygons
                .push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
            d.groups.push(0);
        }
    }
    d
}

/// The element of a shape as the data of its segment.
fn segment_data(order: ByteOrder, kind: Guid, data: &[u8]) -> Vec<u8> {
    let head = Out(order, Vec::new()).i32(data.len() as i32);
    head.guid(kind).u8(4).i32(1).raw(data).1
}

const SHAPE: Guid = Guid(2, 0, 0, [0; 8]);

fn order(style: &Style) -> ByteOrder {
    if style.big {
        ByteOrder::Big
    } else {
        ByteOrder::Little
    }
}

/// A file of one shape segment.
fn shape_file(drawn: &Drawn, style: &Style) -> Vec<u8> {
    let data = segment_data(order(style), kinds::TRIANGLE_DATA, &shape(drawn, style));
    file(order(style), &[(SHAPE, 7, data)])
}

fn mesh(bytes: &[u8]) -> Result<ShapeMesh, JtError> {
    let limits = Limits::default();
    let file = File::open(bytes, &limits)?;
    ShapeMesh::read(&file.segment(SHAPE, &limits)?, 1.0, &limits)
}

/// The corners of each triangle, a triangle turned so that its least corner is first, sorted.
fn soup(triangles: impl Iterator<Item = [[f64; 3]; 3]>) -> Vec<[[f64; 3]; 3]> {
    let less = |a: &[f64; 3], b: &[f64; 3]| {
        let mut by = a.iter().zip(b).map(|(x, y)| x.total_cmp(y));
        by.find(|o| o.is_ne()).unwrap_or(core::cmp::Ordering::Equal)
    };
    let mut out: Vec<_> = triangles
        .map(|mut t| {
            while less(&t[1], &t[0]).is_lt() || less(&t[2], &t[0]).is_lt() {
                t.rotate_left(1);
            }
            t
        })
        .collect();
    out.sort_by(|a, b| {
        let mut by = a.iter().zip(b).map(|(x, y)| less(x, y));
        by.find(|o| o.is_ne()).unwrap_or(core::cmp::Ordering::Equal)
    });
    out
}

fn of_mesh(m: &ShapeMesh) -> Vec<[[f64; 3]; 3]> {
    let at = |i: u32| m.mesh.positions[i as usize].to_array();
    soup(m.mesh.triangles.iter().map(|t| t.map(at)))
}

fn of_drawn(d: &Drawn) -> Vec<[[f64; 3]; 3]> {
    let at = |i: usize| d.points[i].map(|x| f64::from(x as f32));
    soup(d.polygons.iter().map(|t| [at(t[0]), at(t[1]), at(t[2])]))
}

/// Every way of packing the numbers.
fn styles() -> Vec<Style> {
    let b = Box::new;
    let codecs = [
        Codec::Stored,
        Codec::Even,
        Codec::Changing,
        Codec::Arithmetic(2, b(Codec::Changing)),
        Codec::Chopper(
            3,
            b(Codec::Arithmetic(2, b(Codec::Even))),
            b(Codec::Changing),
        ),
        Codec::Front(
            b(Codec::Changing),
            b(Codec::Arithmetic(1, b(Codec::Stored))),
        ),
    ];
    let mut out = Vec::new();
    for codec in codecs {
        for big in [false, true] {
            out.push(Style {
                big,
                codec: codec.clone(),
                flags_by_two: big,
                normal_steps: big,
                ..AS_THEY_ARE
            });
        }
    }
    out
}

fn near(a: f64, b: f64, within: f64) -> bool {
    (a - b).abs() <= within
}

// ---- The issue's checks ----

/// The issue's file: a part of 20 × 10 × 5 mm at x = 0 and x = 50, its triangles in a segment.
fn block_file(order: ByteOrder, unit: &str, scale: f64) -> Vec<u8> {
    let mut d = block();
    for x in d.points.iter_mut().flatten() {
        *x *= scale;
    }
    let mut s = Scene::new(order);
    s.partition(1, "", &[2]);
    s.assembly(2, &[], &[3, 4]);
    s.instance(3, &[20], 5);
    s.instance(4, &[21, 22], 5);
    s.part(5, &[], &[7]);
    let high = [20.0, 10.0, 5.0].map(|x: f64| (x * scale) as f32);
    s.shape(7, &[], [0.0; 3], high);
    s.paint(20, 8, 0, [1.0, 0.0, 0.0, 1.0]);
    s.paint(21, 8, 0, [0.0, 0.0, 1.0, 1.0]);
    s.move_by(22, 50.0 * scale);
    s.say(5, "JT_PROP_MEASUREMENT_UNITS", unit);
    s.late(7, SHAPE, 7);
    let style = Style {
        big: order == ByteOrder::Big,
        ..AS_THEY_ARE
    };
    let data = segment_data(order, kinds::TRIANGLE_DATA, &shape(&d, &style));
    file(order, &[(GRAPH, 1, s.data()), (SHAPE, 7, data)])
}

#[test]
fn the_block_in_two_places_has_its_volume_and_area_in_either_unit_and_byte_order() {
    let limits = Limits::default();
    let mut all = Vec::new();
    for order in [ByteOrder::Little, ByteOrder::Big] {
        for (unit, scale) in [("millimeters", 1.0), ("Inches", 1.0 / 25.4)] {
            let bytes = block_file(order, unit, scale);
            let s = read(&bytes).unwrap();
            let [_, part] = &s.components[..] else {
                panic!("an assembly and a part");
            };
            assert_eq!(s.occurrences.iter().filter(|o| o.component == 1).count(), 2);
            let opened = File::open(&bytes, &limits).unwrap();
            assert_eq!(part.meshes(&opened, 1, &limits).len(), 0, "no second level");
            let mut read = part.meshes(&opened, 0, &limits);
            let (0, Ok(m)) = read.remove(0) else {
                panic!("a mesh");
            };
            assert_eq!(m.level, Some(0));
            assert_eq!(m.mesh.triangles.len(), 12);
            assert_eq!(m.mesh.positions.len(), 8);
            let plain = m.mesh.faceted();
            // Inches go through f32: a part in 2^24 of each length.
            assert!(
                near(plain.volume_mm3(), 1000.0, 1e-3),
                "{}",
                plain.volume_mm3()
            );
            assert!(near(plain.area_mm2(), 700.0, 1e-3), "{}", plain.area_mm2());
            assert!(plain.is_closed());
            assert_eq!((m.findings.as_slice(), m.rounding), (&[][..], 0.0));
            if scale == 1.0 {
                assert_eq!(of_mesh(&m), of_drawn(&block()));
                assert_eq!(plain.volume_mm3(), 1000.0);
                all.push(m);
            }
        }
    }
    assert_eq!(all[0], all[1], "both byte orders");
}

#[test]
fn a_cylinder_of_72_sides_keeps_its_points() {
    let d = cylinder(72);
    // Its caps' first points are on 70 cap triangles and 3 of the walls: more than 64.
    assert!(!encode(&d).coded.masks_long.is_empty());
    let exact = 0.5 * 72.0 * 100.0 * fmath::sin(core::f64::consts::TAU / 72.0) * 30.0;
    assert!(near(exact, 9412.820, 5e-4));
    for style in styles() {
        let m = mesh(&shape_file(&d, &style)).unwrap();
        assert_eq!(m.mesh.triangles.len(), 284, "{:?}", style.codec);
        assert_eq!(of_mesh(&m), of_drawn(&d));
        let volume = m.mesh.faceted().volume_mm3();
        assert!(near(volume, 9412.820, 1e-3), "{volume}");
        // Each corner still has its own face's normal, and its face.
        for ((t, n), f) in m
            .mesh
            .triangles
            .iter()
            .zip(&m.mesh.normals)
            .zip(&m.mesh.face_of)
        {
            let [a, b, c] = t.map(|i| m.mesh.positions[i as usize]);
            let flat = (b - a).cross(c - a);
            let flat = flat / flat.length();
            assert!(n.iter().all(|n| (*n - flat).length() < 1e-5));
            let side = f.raw().checked_sub(2);
            assert_eq!(side.is_none(), flat.z.abs() > 0.5);
        }
        assert_eq!(m.findings, []);
    }
}

#[test]
fn nine_packets_inside_one_another_are_refused() {
    let codec = |deep: usize| {
        (1..deep).fold(Codec::Stored, |c, _| {
            Codec::Chopper(1, Box::new(c), Box::new(Codec::Stored))
        })
    };
    let of = |deep| {
        mesh(&shape_file(
            &block(),
            &Style {
                codec: codec(deep),
                ..AS_THEY_ARE
            },
        ))
    };
    assert_eq!(of_mesh(&of(8).unwrap()), of_drawn(&block()));
    assert_eq!(of(9), Err(Limit::Packets.into()));
}

// ---- Shapes the coder treats differently ----

/// The points, edges and polygons of what `encode` was given, and how it had to code it.
fn euler(d: &Drawn) -> (isize, Encoded) {
    let corners: usize = d.polygons.iter().map(Vec::len).sum();
    let sides = d.points.len() as isize - corners as isize / 2 + d.polygons.len() as isize;
    (sides, encode(d))
}

#[test]
fn a_ring_needs_faces_met_again_and_comes_out() {
    for (n, m) in [(3, 3), (4, 5), (12, 7), (30, 20)] {
        let d = torus(n, m);
        let (sides, e) = euler(&d);
        assert_eq!(sides, 0);
        assert!(!e.coded.split_faces.is_empty(), "{n} by {m}");
        for style in styles() {
            let read = mesh(&shape_file(&d, &style)).unwrap();
            assert_eq!(read.mesh.triangles.len(), 2 * n * m);
            let plain = read.mesh.faceted();
            assert!(plain.is_closed());
            assert_eq!(read.mesh.positions.len(), n * m);
            // The quads of a ring are flat: the volume does not depend on how they are cut.
            let quads: f64 = d
                .polygons
                .iter()
                .map(|q| {
                    let p = |i: usize| {
                        let [x, y, z] = d.points[q[i]];
                        Vec3::new(x, y, z)
                    };
                    p(0).dot(p(1).cross(p(2))) / 6.0 + p(0).dot(p(2).cross(p(3))) / 6.0
                })
                .sum();
            assert!(near(plain.volume_mm3(), quads, 1e-2), "{n} by {m}");
        }
    }
}

#[test]
fn open_sheets_pieces_and_polygons_come_out() {
    // A block without its top, one without anything but its top, and both beside a cylinder.
    let part = |keep: &dyn Fn(i32) -> bool| {
        let mut d = block();
        let mut keeps = d.groups.clone().into_iter().map(keep);
        d.polygons.retain(|_| keeps.next().unwrap());
        let mut keeps = d.groups.clone().into_iter().map(keep);
        d.normals.retain(|_| keeps.next().unwrap());
        d.groups.retain(|&g| keep(g));
        d
    };
    let tube = part(&|g| g > 1);
    let lid = part(&|g| g == 1);
    let mut both = cylinder(9);
    for d in [&tube, &lid] {
        let n = both.points.len();
        both.points
            .extend(d.points.iter().map(|p| [p[0] + 40.0, p[1], p[2]]));
        both.polygons
            .extend(d.polygons.iter().map(|t| t.iter().map(|i| i + n).collect()));
        both.normals.extend(d.normals.clone());
        both.groups.extend(&d.groups);
    }
    for d in [tube, lid, both] {
        assert!(encode(&d).coded.flags.contains(&1), "a cover");
        for style in styles() {
            let m = mesh(&shape_file(&d, &style)).unwrap();
            assert_eq!(of_mesh(&m), of_drawn(&d));
        }
    }

    // An L as one polygon of six corners, both sides: cut into four triangles each.
    let mut l = Drawn::default();
    let ring = [
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [1.0, 1.0],
        [1.0, 3.0],
        [0.0, 3.0],
    ];
    l.points = ring.iter().map(|&[x, y]| [x, y, 2.0]).collect();
    l.polygons = vec![(0..6).collect(), (0..6).rev().collect()];
    l.groups = vec![4, 5];
    let data = segment_data(
        ByteOrder::Little,
        kinds::POLYGON_DATA,
        &shape(&l, &AS_THEY_ARE),
    );
    let m = mesh(&file(ByteOrder::Little, &[(SHAPE, 9, data)])).unwrap();
    assert_eq!((m.level, m.mesh.triangles.len()), (Some(2), 8));
    assert!(near(m.mesh.faceted().area_mm2(), 10.0, 1e-12));
    assert!(!m.has_normals);
    let up = Vec3::new(0.0, 0.0, 1.0);
    let top = m.mesh.face_of.iter().zip(&m.mesh.normals);
    assert!(top.filter(|t| t.0.raw() == 4).all(|t| *t.1 == [up; 3]));
}

#[test]
fn an_empty_shape_is_an_empty_mesh() {
    let m = mesh(&shape_file(&Drawn::default(), &AS_THEY_ARE)).unwrap();
    assert_eq!((m.mesh.positions.len(), m.mesh.triangles.len()), (0, 0));
}

#[test]
fn quantised_points_are_within_the_stated_rounding() {
    let d = cylinder(24);
    let mut last = f64::INFINITY;
    for bits in [8, 12, 16, 24] {
        let style = Style {
            codec: Codec::Changing,
            bits: [bits, 4, 0],
            ..AS_THEY_ARE
        };
        let m = mesh(&shape_file(&d, &style)).unwrap();
        assert!(m.rounding > 0.0 && m.rounding < last / 8.0);
        last = m.rounding;
        // Numbers in f32 are off by a part in 2^24 as well.
        let within = m.rounding + 4e-6;
        let met = encode(&d).points;
        for (p, &was) in m.mesh.positions.iter().zip(&met) {
            let [x, y, z] = d.points[was];
            assert!(p.distance(Point3::new(x, y, z)) <= within, "{bits} bits");
        }
        // A code of an angle of 4 bits still says which way is out.
        assert!(m.has_normals);
        assert_eq!(m.findings, []);
    }
}

#[test]
fn colours_at_the_points_as_numbers_and_as_codes() {
    let mut d = block();
    d.colours = d
        .groups
        .iter()
        .map(|g| [*g as f32 / 5.0, 0.2, 1.0, 0.6])
        .collect();
    for bits in [0, 4, 8] {
        let style = Style {
            bits: [0, 0, bits],
            ..AS_THEY_ARE
        };
        let m = mesh(&shape_file(&d, &style)).unwrap();
        assert_eq!(m.colours.len(), 12);
        let half = if bits == 0 {
            0.0
        } else {
            0.5 / f32::from((1_u16 << bits) - 1) + 1e-6
        };
        for (c, f) in m
            .colours
            .iter()
            .flatten()
            .zip(m.mesh.face_of.iter().flat_map(|f| [f; 3]))
        {
            assert!((c.rgb[0] - f.raw() as f32 / 5.0).abs() <= half);
            assert!((c.rgb[1] - 0.2).abs() <= half && (c.alpha - 0.6).abs() <= half);
        }
        assert_eq!(m.findings, []);
    }
}

#[test]
fn normals_that_point_inwards_are_noted() {
    let mut d = block();
    for x in d.normals.iter_mut().flatten().flatten() {
        *x = -*x;
    }
    let m = mesh(&shape_file(&d, &AS_THEY_ARE)).unwrap();
    assert_eq!(m.findings, [Finding::NormalsAgainst]);
}

// ---- What is refused ----

#[test]
fn shapes_without_triangles_are_named() {
    let line = kinds::graph(0x10dd_10a1);
    let data = segment_data(ByteOrder::Little, line, &[0; 40]);
    let e = mesh(&file(ByteOrder::Little, &[(SHAPE, 7, data)])).unwrap_err();
    assert_eq!(e, Unsupported::ShapeData(line).into());
}

#[test]
fn a_mesh_coded_by_other_rules_is_refused_not_misread() {
    // The same mesh, the degrees of its first two arrays swapped or the queue taken from its
    // other end: what another reading of the reference would give.
    let d = cylinder(12);
    let coded = encode(&d).coded;
    let decode = |c: &_| crate::topology::decode(c, 1 << 20);
    assert!(decode(&coded).is_ok());
    let mut swapped = coded.clone();
    swapped.degrees.swap(0, 2);
    let mut turned = coded.clone();
    turned.degrees.iter_mut().for_each(|a| a.reverse());
    let mut shorter = coded.clone();
    shorter.valences.pop();
    let mut more = coded.clone();
    more.split_faces.push(0);
    for c in [swapped, turned, shorter, more] {
        let Err(JtError::Unsupported(Unsupported::Topology(_))) = decode(&c) else {
            panic!("read");
        };
    }
}

#[test]
fn a_changed_number_does_not_have_its_hash() {
    let data = shape(&block(), &AS_THEY_ARE);
    let read = |data: &[u8]| {
        let data = segment_data(ByteOrder::Little, kinds::TRIANGLE_DATA, data);
        mesh(&file(ByteOrder::Little, &[(SHAPE, 7, data)]))
    };
    assert!(read(&data).is_ok());
    // From the end: the version, the hash of the normals, the last normal's z.
    let n = data.len();
    let mut normal = data.clone();
    normal[n - 1 - 4 - 4] ^= 1;
    assert_eq!(read(&normal), Err(Refusal::Hash(Checked::Normals).into()));
    // The first degree is after the versions, the bindings and its packet's head of 13 bytes.
    let mut degree = data;
    degree[16 + 13] ^= 1;
    assert_eq!(read(&degree), Err(TopologyFault::Hash.into()));
}

#[test]
fn no_cut_off_or_changed_mesh_panics() {
    for (i, style) in styles().into_iter().enumerate() {
        let mut d = if i % 2 == 0 { torus(3, 4) } else { cylinder(5) };
        d.colours = vec![[0.5; 4]; d.polygons.len()];
        let style = Style {
            bits: [i as u8 % 3 * 7, i as u8 % 2 * 2, i as u8 % 4],
            ..style
        };
        let data = shape(&d, &style);
        let limits = Limits::default();
        let taken = spoil(&data, |b| {
            let data = segment_data(order(&style), kinds::TRIANGLE_DATA, b);
            let segment = crate::Segment {
                id: SHAPE,
                kind: SegmentKind::Shape(Some(0)),
                data: data.into(),
                order: order(&style),
            };
            ShapeMesh::read(&segment, 1.0, &limits).is_ok()
        });
        // Only the last byte, a version nothing depends on, may be missing.
        assert_eq!(taken, 1, "{:?}", style.codec);
    }
}

#[test]
fn a_few_bytes_that_state_many_values_stop_early() {
    // Every array of the connections is one value stated as often as a count can say.
    let mut out = Bytes::new(false);
    out.bytes.extend([0; 16]);
    let mut one = Bytes::new(false);
    let codec = Codec::Arithmetic(1, Box::new(Codec::Stored));
    packet(&mut one, &[3; 50], 32, false, &codec);
    one.bytes[..4].copy_from_slice(&i32::MAX.to_le_bytes());
    for _ in 0..30 {
        out.bytes.extend(&one.bytes);
    }
    let data = segment_data(ByteOrder::Little, kinds::TRIANGLE_DATA, &out.bytes);
    let e = mesh(&file(ByteOrder::Little, &[(SHAPE, 7, data)])).unwrap_err();
    assert_eq!(e, Limit::Mesh.into());
    // One polygon of two thousand million corners, in an array of one value.
    let mut coded = encode(&block()).coded;
    coded.valences = vec![i32::MAX];
    (coded.groups, coded.flags) = (vec![0], vec![0]);
    coded.degrees = Default::default();
    coded.degrees[0] = vec![i32::MAX];
    let e = crate::topology::decode(&coded, 1 << 28).unwrap_err();
    assert_eq!(e, Limit::Mesh.into());
    // One of a thousand million is within the limit, and no net of one point.
    coded.valences = vec![1_000_000_000];
    coded.degrees[0] = vec![1_000_000_000];
    let e = crate::topology::decode(&coded, 1 << 28).unwrap_err();
    assert_eq!(e, TopologyFault::Rings.into());
}

// ---- Packed segments ----

/// A file whose scene graph segment holds `packed` as LZMA2 data.
fn packed_graph(packed: &[u8]) -> Vec<u8> {
    let o = Out(ByteOrder::Little, Vec::new());
    let fields = o.clone().u32(3).i32(packed.len() as i32 + 1).u8(3);
    let length = (24 + 9 + packed.len()) as u32;
    let head = Out(
        ByteOrder::Little,
        format!("{:<75}", "Version 10.6 test").into_bytes(),
    );
    let head = head
        .raw(b" \n\r\n ")
        .u8(0)
        .i32(0)
        .u64(109)
        .guid(GRAPH)
        .i32(1);
    let toc = head.guid(GRAPH).u64(145).u32(length).u32(1 << 24);
    let segment = toc.guid(GRAPH).u32(1).u32(length);
    segment.raw(&fields.1).raw(packed).1
}

#[test]
fn a_packed_scene_graph_reads_as_the_plain_one() {
    let plain = two_blocks(ByteOrder::Little, PLAIN, Some("millimeters"), 1.0);
    // The graph's data: after the header and contents, the segment's header and its fields.
    let data = &plain[145 + 24 + 9..];
    let xz = xz_stored(data);
    assert_eq!(read(&packed_graph(&xz)), read(&plain));
    assert!(read(&plain).is_ok());

    let limits = Limits {
        unpacked: data.len() - 1,
        ..Limits::default()
    };
    let bytes = packed_graph(&xz);
    let file = File::open(&bytes, &limits).unwrap();
    assert_eq!(file.segment(GRAPH, &limits), Err(Limit::Unpacked.into()));

    let mut wrong = xz.clone();
    wrong[40] ^= 1;
    let damaged = CodingError::Damaged(Damage::XzCheck);
    assert_eq!(
        read(&packed_graph(&wrong)),
        Err(Refusal::Coding(damaged).into())
    );
    spoil(&bytes, |b| read(b).is_ok());

    // Another filter: its number stands after the block's size and flags, under a check sum.
    let mut other = xz;
    other[14] = 3;
    let sum = crate::coding::check::crc32(&other[12..20]).to_le_bytes();
    other[20..24].copy_from_slice(&sum);
    let e = read(&packed_graph(&other)).unwrap_err();
    assert_eq!(e, Unsupported::Packed(Unread::XzFilter(3)).into());
}
