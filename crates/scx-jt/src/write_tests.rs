// Written for solidcorex. Apache-2.0.
//! What `write` writes, read again: the structure by the crate's reader, the triangles by a
//! reader here, made from the reference's figures apart from the writer.

use scx_num::math::Affine;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_tess_model::{FaceIndex, Mesh};

use crate::bytes::ByteOrder;
use crate::element::Element;
use crate::structure::{Colour, ComponentKind, ShapeKind};
use crate::write::{Content, Instance, Model, NewComponent, Options, write};
use crate::{Bytes, File, JtError, Limits, MeshFault, Refusal, Structure, Unit, hash, kinds};

// ---- A reader of the triangles ----

/// A shape's triangles as the file holds them.
#[derive(Debug, PartialEq)]
struct Read {
    corners: Vec<[Point3; 3]>,
    normals: Vec<[f32; 3]>,
    groups: Vec<u32>,
}

/// A packet of codec 0.
fn packet(at: &mut Bytes<'_>) -> Vec<u32> {
    let n = at.count(1).unwrap();
    if n == 0 {
        return Vec::new();
    }
    assert_eq!(at.u8().unwrap(), 0, "codec");
    assert_eq!(at.i32().unwrap() as usize, 32 * n, "bits");
    let words = at.vec_u32().unwrap();
    assert_eq!(words.len(), n);
    words
}

/// A packet of steps from each value to the next.
fn steps(at: &mut Bytes<'_>) -> Vec<u32> {
    let mut last = 0_u32;
    let add = |step: u32| {
        last = last.wrapping_add(step);
        last
    };
    packet(at).into_iter().map(add).collect()
}

/// Three packets of the bits of `f32`, one for each component, and their hash.
fn triples(at: &mut Bytes<'_>, read: fn(&mut Bytes<'_>) -> Vec<u32>) -> Vec<[f32; 3]> {
    let [x, y, z] = [read(at), read(at), read(at)];
    let sum = [&x, &y, &z]
        .into_iter()
        .flatten()
        .fold(0, |sum, &w| hash::words(&[w], sum));
    assert_eq!(at.u32().unwrap(), sum, "hash of the points or normals");
    let bits = f32::from_bits;
    let zip = x.iter().zip(&y).zip(&z);
    zip.map(|((&x, &y), &z)| [bits(x), bits(y), bits(z)])
        .collect()
}

/// A shape segment's triangles, its lengths in `unit`.
fn triangles(file: &File<'_>, segment: crate::Guid, unit: Unit) -> Read {
    let segment = file.segment(segment, &Limits::default()).unwrap();
    let element = Element::only(segment.bytes()).unwrap();
    assert_eq!(element.type_id, kinds::TRIANGLE_DATA);
    let at = &mut element.data.clone();
    at.take(2).unwrap();
    let bindings = at.u64().unwrap();
    assert_eq!(
        bindings & !0b1010,
        0,
        "points of three numbers, and normals"
    );
    at.take(1 + 4 + 1).unwrap();

    let degrees: Vec<_> = (0..8).map(|_| packet(at)).collect();
    let valences = packet(at);
    let groups = packet(at);
    let flags = steps(at);
    let masks: Vec<_> = (0..8).map(|_| packet(at)).collect();
    let high = packet(at);
    let long = at.vec_u32().unwrap();
    let split = steps(at);
    let places = packet(at);
    let sum = degrees.iter().fold(0, |sum, d| hash::words(d, sum));
    let sum = hash::words(&groups, hash::words(&valences, sum));
    let narrow: Vec<u16> = flags.iter().map(|&f| f as u16).collect();
    let sum = hash::halves(&narrow, sum);
    let sum = masks.iter().fold(sum, |sum, m| hash::words(m, sum));
    let sum = [&high, &long, &split, &places]
        .into_iter()
        .fold(sum, |sum, a| hash::words(a, sum));
    assert_eq!(at.u32().unwrap(), sum, "hash of the topology");

    assert_eq!(at.u64().unwrap(), bindings);
    assert_eq!(at.u32().unwrap(), 0, "nothing is quantised");
    let points = at.i32().unwrap() as usize;
    let records = at.i32().unwrap() as usize;
    let bits: u32 = masks.iter().flatten().map(|m| m.count_ones()).sum();
    assert_eq!(records, bits as usize, "a record for each bit");
    assert_eq!(at.i32().unwrap() as usize, points);
    assert_eq!(at.u8().unwrap(), 3);
    let ranges: Vec<_> = (0..3)
        .map(|_| (at.f32().unwrap(), at.f32().unwrap(), at.u8().unwrap()))
        .collect();
    let coordinates = triples(at, steps);
    assert_eq!(coordinates.len(), points);
    for p in &coordinates {
        for (x, &(low, high, bits)) in p.iter().zip(&ranges) {
            assert!(low <= *x && *x <= high && bits == 0);
        }
    }
    let normals = if bindings & 0b1000 == 0 {
        Vec::new()
    } else {
        assert_eq!(at.i32().unwrap() as usize, records);
        assert_eq!((at.u8().unwrap(), at.u8().unwrap()), (3, 0));
        triples(at, packet)
    };
    at.u8().unwrap();
    assert_eq!(at.left(), 0);

    // Each piece: a triangle, its three points on two faces each, and a cover.
    let n = valences.len() / 2;
    assert_eq!(valences, vec![3; 2 * n]);
    assert_eq!(degrees.concat(), vec![2; 3 * n]);
    assert_eq!(flags, [0, 1].repeat(n));
    assert_eq!((split.len(), places.len()), (0, 0));
    assert_eq!(points, 3 * n);
    let mm = |p: [f32; 3]| {
        let [x, y, z] = p.map(|x| f64::from(x) * unit.mm());
        Point3::new(x, y, z)
    };
    Read {
        corners: coordinates
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(mm))
            .collect(),
        normals,
        groups: groups.iter().copied().step_by(2).collect(),
    }
}

/// The volume inside closed triangles, and their area.
fn measure(triangles: &[[Point3; 3]]) -> (f64, f64) {
    triangles
        .iter()
        .fold((0.0, 0.0), |(volume, area), &[a, b, c]| {
            let square = (b - a).cross(c - a);
            let volume = volume + a.to_vec().dot(square) / 6.0;
            (volume, area + square.length() / 2.0)
        })
}

// ---- Models ----

/// The mesh of a prism over a convex polygon counter-clockwise from above: the caps, then the
/// walls, each its own face.
fn prism(base: &[[f64; 2]], height: f64) -> Mesh {
    let n = base.len() as u32;
    let at = |z: f64| base.iter().map(move |&[x, y]| Point3::new(x, y, z));
    let mut mesh = Mesh {
        positions: at(0.0).chain(at(height)).collect(),
        ..Mesh::default()
    };
    let up = Vec3::new(0.0, 0.0, 1.0);
    let mut add = |t: [u32; 3], normal: Vec3, face: u32| {
        mesh.triangles.push(t);
        mesh.normals.push([normal; 3]);
        mesh.face_of.push(FaceIndex::new(face));
    };
    for i in 1..n - 1 {
        add([0, i + 1, i], -up, 0);
        add([n, n + i, n + i + 1], up, 10);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let ([ax, ay], [bx, by]) = (base[i as usize], base[j as usize]);
        let out = Vec3::new(by - ay, ax - bx, 0.0);
        let out = out / out.length();
        add([i, j, n + j], out, 20 + i);
        add([i, n + j, n + i], out, 20 + i);
    }
    mesh
}

fn block() -> Mesh {
    prism(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]], 5.0)
}

const RED: Colour = Colour {
    rgb: [1.0, 0.0, 0.0],
    alpha: 1.0,
};
const BLUE: Colour = Colour {
    rgb: [0.0, 0.0, 1.0],
    alpha: 0.5,
};

fn part<'a>(name: &'a str, mesh: &'a Mesh) -> NewComponent<'a> {
    NewComponent {
        name,
        colour: None,
        content: Content::Part { mesh, chord: None },
    }
}

fn placed(component: usize, x: f64, colour: Option<Colour>) -> Instance<'static> {
    Instance {
        name: None,
        component,
        placement: Affine::translation(Vec3::new(x, 0.0, 0.0)),
        colour,
    }
}

/// The block at x = 0 in red and at x = 50 in blue.
fn two_blocks(mesh: &Mesh) -> Model<'_> {
    let instances = vec![placed(0, 0.0, Some(RED)), placed(0, 50.0, Some(BLUE))];
    Model {
        components: vec![
            part("Block", mesh),
            NewComponent {
                name: "Pair",
                colour: None,
                content: Content::Assembly(instances),
            },
        ],
    }
}

fn structure(bytes: &[u8]) -> Structure {
    let limits = Limits::default();
    Structure::read(&File::open(bytes, &limits).unwrap(), &limits).unwrap()
}

/// The only shape of a component.
fn shape(bytes: &[u8], s: &Structure, component: usize) -> Read {
    let c = &s.components[component];
    let [shape] = &c.shapes[..] else {
        panic!("one shape");
    };
    assert_eq!((shape.kind, shape.level), (ShapeKind::Triangles, 0));
    let file = File::open(bytes, &Limits::default()).unwrap();
    triangles(&file, shape.segment.unwrap(), c.unit.unwrap())
}

/// The corners of a mesh's triangles.
fn corners(mesh: &Mesh) -> Vec<[Point3; 3]> {
    let point = |i: u32| mesh.positions[i as usize];
    mesh.triangles.iter().map(|t| t.map(point)).collect()
}

// ---- The issue's checks ----

#[test]
fn a_block_in_two_places_comes_back_in_either_order_and_unit() {
    let mesh = block();
    let model = two_blocks(&mesh);
    for unit in [Unit::Millimetre, Unit::Inch] {
        let both = [ByteOrder::Little, ByteOrder::Big].map(|order| {
            let options = Options { unit, order };
            let bytes = write(&model, &options).unwrap();
            assert_eq!(write(&model, &options).unwrap(), bytes, "the same bytes");
            let s = structure(&bytes);
            assert_eq!(s.findings, []);
            let shape = shape(&bytes, &s, 1);
            (s, shape)
        });
        let [(s, read), (other, other_read)] = both;
        assert_eq!(
            (&s.components, &s.occurrences),
            (&other.components, &other.occurrences)
        );
        assert_eq!(read, other_read);

        let parts: Vec<_> = s
            .components
            .iter()
            .map(|c| (c.kind.clone(), c.name.as_deref()))
            .collect();
        assert_eq!(
            parts,
            [
                (ComponentKind::Assembly, Some("Pair")),
                (ComponentKind::Part, Some("Block"))
            ]
        );
        assert_eq!(s.components[1].unit, Some(unit));
        let placed: Vec<_> = s.occurrences.iter().filter(|o| o.component == 1).collect();
        assert_eq!(placed.len(), 2);
        let at: Vec<f64> = placed
            .iter()
            .map(|o| o.placement.translation_part().x)
            .collect();
        assert!(at[0] == 0.0 && (at[1] - 50.0).abs() < 1e-12, "{at:?}");
        let colours: Vec<_> = placed.iter().map(|o| o.colour).collect();
        assert_eq!(colours, [Some(RED), Some(BLUE)]);

        assert_eq!(read.corners.len(), 12);
        let (volume, area) = measure(&read.corners);
        // An inch is no power of two: its points are rounded to single precision.
        assert!((volume - 1000.0).abs() < 1e-3, "{volume}");
        assert!((area - 700.0).abs() < 1e-3, "{area}");
        if unit == Unit::Millimetre {
            assert_eq!(read.corners, corners(&mesh));
        }
        let normals: Vec<_> = mesh
            .normals
            .iter()
            .flatten()
            .map(|n| [n.x as f32, n.y as f32, n.z as f32])
            .collect();
        assert_eq!(read.normals, normals);
        // Two caps, then two triangles for each of the four walls.
        assert_eq!(read.groups, [0, 1, 0, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
    }
}

#[test]
fn a_cylinder_of_72_sides_comes_back_point_by_point() {
    let turn = |i: usize| {
        let (sin, cos) = scx_num::fmath::sin_cos((i as f64 * 5.0).to_radians());
        [10.0 * cos, 10.0 * sin]
    };
    let base: Vec<_> = (0..72).map(turn).collect();
    let mesh = prism(&base, 30.0);
    let model = Model {
        components: vec![part("Cylinder", &mesh)],
    };
    let bytes = write(&model, &Options::default()).unwrap();
    let s = structure(&bytes);
    let read = shape(&bytes, &s, 0);
    assert_eq!(read.corners.len(), 284);
    let (volume, _) = measure(&read.corners);
    // 36 r² sin 5° h, which the issue gives as 9412.820 mm³.
    assert!((volume - 9412.820).abs() < 1e-3, "{volume}");
    // The same points, but for the file's single precision.
    let single = |p: Point3| {
        let [x, y, z] = p.to_array().map(|x| f64::from(x as f32));
        Point3::new(x, y, z)
    };
    let want: Vec<_> = corners(&mesh).iter().map(|t| t.map(single)).collect();
    assert_eq!(read.corners, want);
}

// ---- More ----

#[test]
fn assemblies_in_assemblies_keep_names_places_and_colours() {
    let mesh = block();
    let turn = Affine::rotation(Point3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 0.5);
    let turn = turn.unwrap();
    let mut painted = part("Bolt; long", &mesh);
    painted.colour = Some(BLUE);
    let inner = Instance {
        name: Some("Bolt left ;0;1:"),
        component: 0,
        placement: turn,
        colour: None,
    };
    let assembly = |name, instances| NewComponent {
        name,
        colour: None,
        content: Content::Assembly(instances),
    };
    let model = Model {
        components: vec![
            painted,
            assembly("Größe 1 😀", vec![inner]),
            assembly("All", vec![placed(1, 7.0, None), placed(1, 9.0, Some(RED))]),
        ],
    };
    let s = structure(&write(&model, &Options::default()).unwrap());
    let names: Vec<_> = s.components.iter().map(|c| c.name.as_deref()).collect();
    assert_eq!(names, [Some("All"), Some("Größe 1 😀"), Some("Bolt; long")]);
    let bolts: Vec<_> = s.occurrences.iter().filter(|o| o.component == 2).collect();
    assert_eq!(bolts.len(), 2);
    for (bolt, (x, colour)) in bolts.iter().zip([(7.0, BLUE), (9.0, RED)]) {
        let placement = Affine::translation(Vec3::new(x, 0.0, 0.0)) * turn;
        assert_eq!(bolt.placement, placement);
        // The outer instance's colour holds over the part's own.
        assert_eq!(bolt.colour, Some(colour));
        assert_eq!(bolt.name.as_deref(), Some("Bolt left ;0;1:"));
        assert_eq!(s.occurrences[bolt.parent.unwrap()].component, 1);
    }
}

#[test]
fn the_stated_tolerance_and_sizes_are_written() {
    let mesh = block();
    let mut tolerant = part("Block", &mesh);
    tolerant.content = Content::Part {
        mesh: &mesh,
        chord: Some(Length::from_mm(0.05)),
    };
    let model = Model {
        components: vec![tolerant],
    };
    let options = Options {
        unit: Unit::Inch,
        ..Options::default()
    };
    let s = structure(&write(&model, &options).unwrap());
    let part = &s.components[0];
    assert!((part.chord[0] - 0.05).abs() < 1e-15);
    let [low, high] = part.stated_box().unwrap();
    assert!(low.distance(Point3::new(0.0, 0.0, 0.0)) < 1e-5);
    assert!(high.distance(Point3::new(20.0, 10.0, 5.0)) < 1e-5);
}

#[test]
fn a_part_without_triangles_and_a_mesh_without_normals_are_written() {
    let empty = Mesh::default();
    let mut bare = block();
    bare.normals.clear();
    bare.face_of.clear();
    let mut model = two_blocks(&bare);
    model.components.insert(0, part("Nothing", &empty));
    for (i, c) in model.components.iter_mut().enumerate() {
        if let Content::Assembly(instances) = &mut c.content {
            instances[0].component = 0;
            instances[1].component = i - 1;
        }
    }
    let bytes = write(&model, &Options::default()).unwrap();
    let s = structure(&bytes);
    assert_eq!(s.components[1].shapes, []);
    let read = shape(&bytes, &s, 2);
    assert_eq!(read.normals, Vec::<[f32; 3]>::new());
    assert_eq!(read.groups, [0; 12]);
    assert_eq!(read.corners, corners(&bare));
}

#[test]
fn models_that_cannot_be_written_are_refused() {
    let refused = |model: &Model<'_>| match write(model, &Options::default()) {
        Err(JtError::Refused(Refusal::Component { source, .. })) => *source,
        other => panic!("{other:?}"),
    };
    let nothing = write(&Model::default(), &Options::default());
    assert_eq!(nothing, Err(Refusal::Empty.into()));

    let good = block();
    let mut later = two_blocks(&good);
    let mut flat = two_blocks(&good);
    let mut bright = two_blocks(&good);
    for (model, change) in [(&mut later, 0), (&mut flat, 1), (&mut bright, 2)] {
        let Content::Assembly(instances) = &mut model.components[1].content else {
            panic!("an assembly");
        };
        match change {
            0 => instances[0].component = 1,
            1 => {
                let x = Vec3::new(1.0, 0.0, 0.0);
                instances[0].placement = Affine::from_axes(x, x, x, Point3::new(0.0, 0.0, 0.0));
            }
            _ => instances[0].colour = Some(Colour { alpha: 2.0, ..RED }),
        }
    }
    assert_eq!(refused(&later), Refusal::LaterComponent(1).into());
    assert_eq!(refused(&flat), Refusal::Transform.into());
    assert_eq!(refused(&bright), Refusal::Colour.into());

    let with = |change: fn(&mut Mesh)| {
        let mut mesh = block();
        change(&mut mesh);
        refused(&Model {
            components: vec![part("Block", &mesh)],
        })
    };
    let no_point = with(|m| m.triangles[3][1] = 8);
    assert_eq!(no_point, MeshFault::NoPoint.into());
    let not_finite = with(|m| m.positions[3] = Point3::new(1e39, 0.0, 0.0));
    assert_eq!(not_finite, MeshFault::NotFinite.into());
    let lengths = with(|m| m.face_of.truncate(3));
    assert_eq!(lengths, MeshFault::Lengths.into());
}
