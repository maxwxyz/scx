// Written for solidcorex. Apache-2.0.
//! scx#417: which side of its loops a face on a ball or a ring is. A closed surface has no
//! outside of its own, so a rim bounds a patch and, run the other way, all the rest; the reader
//! must take the side the file means, whichever way the sphere's axes point, wherever the file
//! starts the loop, and with the cut a hair off the edge it is given. Every volume is a closed
//! form, or a figure integrated on its own.

use std::f64::consts::PI;
use std::fmt::Write as _;

use scx_num::fmath;
use scx_num::vector3d::Vec3;
use scx_step::{Built, ImportWarning, Note, ReadOptions, SolidOrSheet, import};

use super::{measured, run, text};

const CLIPPED: &str = include_str!("../data/ball_through_hole_and_flat_axes_turned.step");
const BESIDE: &str = include_str!("../data/ball_through_hole_beside_flat_axes_turned.step");
const SEVERAL: &str = include_str!("../data/ball_through_hole_seams_in_two_and_three_edges.step");
const TO_A_POLE: &str = include_str!("../data/ball_two_flats_seam_runs_on_to_a_pole.step");
const TWO_HOLES: &str = include_str!("../data/ball_two_holes_one_touching_the_seam.step");
const RING: &str = include_str!("../data/torus_ring_flat_one_loop.step");

/// A cap of height `h` of a ball of radius `r`.
fn cap(r: f64, h: f64) -> f64 {
    PI * h * h * (3.0 * r - h) / 3.0
}

/// The height of the cap of a ball of radius `r` whose rim has radius `rim`.
fn height(r: f64, rim: f64) -> f64 {
    r - (r * r - rim * rim).sqrt()
}

/// A ball of radius `r` less a hole of radius `hole` through its middle.
fn holed(r: f64, hole: f64) -> f64 {
    let inner = r * r - hole * hole;
    4.0 / 3.0 * PI * inner * inner.sqrt()
}

/// The four files of scx#417 with their volumes. In the first the flat clips the hole: the
/// 0.2 mm³ where the cap and the hole overlap are integrated apart (scx#417 gives the sum).
fn balls() -> [(&'static str, &'static str, f64); 4] {
    [
        ("a flat that clips the hole", CLIPPED, 41363.564),
        ("a flat beside the hole", BESIDE, holed(1.0, 0.3) - cap(1.0, 0.519)),
        (
            "seams in two and three edges",
            SEVERAL,
            holed(12.5, 8.863_207_988_483_653) - cap(12.5, height(12.5, 3.831_889_813_993_873_5)),
        ),
        (
            "a seam that runs on to a pole",
            TO_A_POLE,
            4.0 / 3.0 * PI
                - cap(1.0, height(1.0, 0.554_008_826_270_140_4))
                - cap(1.0, height(1.0, 0.827_923_964_440_615_7)),
        ),
    ]
}

/// What a file reads to: its one body, or why it has none.
fn try_read(text: &str) -> Result<Built, String> {
    let ex = scx_p21::parse(text).unwrap().exchange;
    let imp = run(|cx| import(&ex, &ReadOptions::default(), cx)).map_err(|e| format!("{e}"))?;
    if let Some(u) = imp.unbuilt.first() {
        return Err(format!("not built: {} ({})", u.why, u.why.name()));
    }
    let mut built = imp.built;
    match (built.pop(), built.is_empty()) {
        (Some(b), true) => Ok(b),
        _ => Err("not one body".to_owned()),
    }
}

/// What is wrong with the body `text` reads to, which should be one sound solid of `volume`
/// within `within` mm³, with no face and no shell turned over.
fn fault(text: &str, volume: f64, within: f64) -> Option<String> {
    let b = match try_read(text) {
        Ok(b) => b,
        Err(e) => return Some(e),
    };
    let (v, _) = measured(&b.body);
    let turned = |n: &Note| matches!(n, Note::TurnedFace { .. } | Note::TurnedShell { .. });
    let sound = b.kind == SolidOrSheet::Solid
        && b.findings.list.is_empty()
        && !b.notes.iter().any(turned)
        && (v - volume).abs() <= within;
    (!sound).then(|| {
        format!(
            "{:?} of {v} for {volume}, findings {:?}, notes {:?}",
            b.kind, b.findings.list, b.notes
        )
    })
}

/// Asserts each case reads sound ([`fault`]), naming all that do not.
fn all_sound(cases: impl IntoIterator<Item = (String, String, f64, f64)>) {
    let failed: Vec<String> = cases
        .into_iter()
        .filter_map(|(what, text, volume, within)| {
            fault(&text, volume, within).map(|f| format!("{what}: {f}"))
        })
        .collect();
    assert!(failed.is_empty(), "{} failed:\n{}", failed.len(), failed.join("\n"));
}

/// The figure `volume` holds to: a millionth of it.
fn millionth(volume: f64) -> f64 {
    1e-6 * volume
}

/// The entity a line `#id=...` of a file defines.
fn line_of(text: &str, id: &str) -> String {
    let head = format!("#{id}=");
    text.lines()
        .find(|l| l.starts_with(&head))
        .unwrap()
        .to_owned()
}

/// `text` with the axes of its sphere along `z` and `x`.
fn with_axes(text: &str, z: Vec3, x: Vec3) -> String {
    let sphere = text
        .lines()
        .find(|l| l.contains("=SPHERICAL_SURFACE("))
        .unwrap();
    let axes = sphere.split('#').nth(2).unwrap().split(',').next().unwrap();
    let placed = line_of(text, axes);
    let mut refs = placed.split('#').skip(2);
    let origin = refs.next().unwrap().trim_end_matches(',');
    let dir = |d: Vec3| format!("DIRECTION('',({:?},{:?},{:?}))", d.x, d.y, d.z);
    let new = format!(
        "#{axes}=AXIS2_PLACEMENT_3D('',#{origin},#990001,#990002);\n#990001={};\n#990002={};",
        dir(z),
        dir(x)
    );
    text.replace(&placed, &new)
}

/// 24 directions spread evenly over the ball, each with an x axis square to it.
fn directions() -> Vec<(Vec3, Vec3)> {
    (0..24)
        .map(|k| {
            let c = 1.0 - (2.0 * f64::from(k) + 1.0) / 24.0;
            let s = (1.0 - c * c).sqrt();
            let (t, u) = fmath::sin_cos(2.4 * f64::from(k));
            (Vec3::new(s * u, s * t, c), Vec3::new(c * u, c * t, -s))
        })
        .collect()
}

/// The uses of the longest loop of `text` (the ball's), as the file lists them.
fn longest_loop(text: &str) -> &str {
    text.split("EDGE_LOOP('',(")
        .skip(1)
        .filter_map(|l| l.split(')').next())
        .max_by_key(|l| l.matches('#').count())
        .unwrap()
}

fn turned_every_way(k: usize) {
    let (what, text, volume) = balls()[k];
    all_sound(directions().into_iter().enumerate().map(|(i, (z, x))| {
        let what = format!("{what}, axes {i} along {z:?}");
        (what, with_axes(text, z, x), volume, millionth(volume))
    }));
}

fn started_everywhere(k: usize) {
    let (what, text, volume) = balls()[k];
    let list = longest_loop(text);
    let mut uses: Vec<&str> = list.split(',').collect();
    all_sound((0..uses.len()).map(|start| {
        let shifted = text.replace(list, &uses.join(","));
        uses.rotate_left(1);
        let what = format!("{what}, from use {start}");
        (what, shifted, volume, millionth(volume))
    }));
}

/// The four files as they are written. The first two came in closed as the rest of the ball
/// with no finding, the last two were refused.
#[test]
fn a_ball_whose_rims_are_joined_by_seams_keeps_the_side_the_seams_are_on() {
    all_sound(balls().map(|(what, text, volume)| {
        (what.to_owned(), text.to_owned(), volume, millionth(volume))
    }));
}

/// The volume of the first file on its own: the cap past the flat and the hole overlap in
/// 0.2 mm³, integrated over the hole's disc (at each point of it the hole runs from the lower
/// end of the ball to the flat, where the flat stands above that end).
#[test]
fn the_clipped_ball_s_volume_is_integrated_apart() {
    let (r, hole) = (25.0_f64, 7.5_f64);
    // The flat's normal and its distance from the ball's middle.
    let n = Vec3::new(
        0.750_390_373_604_611_4,
        -0.656_299_601_214_412_4,
        0.078_645_538_000_164_13,
    );
    let c = Vec3::new(-6.914_096_902_392_889, 6.047_144_525_589_587, -0.724_639_987_133_509);
    let d = c.dot(n);
    let steps = 2000_u32;
    let mut overlap = 0.0;
    for i in 0..steps {
        let x = hole * (2.0 * (f64::from(i) + 0.5) / f64::from(steps) - 1.0);
        for j in 0..steps {
            let y = hole * (2.0 * (f64::from(j) + 0.5) / f64::from(steps) - 1.0);
            if x * x + y * y >= hole * hole {
                continue;
            }
            // Where the flat meets this line: past it (n . p < d) lies the cap.
            let flat = (d - n.x * x - n.y * y) / n.z;
            let half = (r * r - x * x - y * y).sqrt();
            overlap += (flat.min(half) + half).max(0.0);
        }
    }
    let cell = 2.0 * hole / f64::from(steps);
    let volume = holed(r, hole) - cap(r, r + d) + overlap * cell * cell;
    assert!((volume - 41363.564).abs() < 1e-3, "{volume}");
}

#[test]
fn the_clipped_ball_is_the_same_whichever_way_its_axes_point() {
    turned_every_way(0);
}

#[test]
fn the_ball_with_a_flat_beside_its_hole_is_the_same_whichever_way_its_axes_point() {
    turned_every_way(1);
}

#[test]
fn the_ball_with_seams_of_several_edges_is_the_same_whichever_way_its_axes_point() {
    turned_every_way(2);
}

#[test]
fn the_ball_with_a_seam_to_a_pole_is_the_same_whichever_way_its_axes_point() {
    turned_every_way(3);
}

#[test]
fn the_same_ball_is_read_wherever_its_loop_starts() {
    for k in 0..4 {
        started_everywhere(k);
    }
}

/// Files that were right before stay so.
#[test]
fn a_ball_with_two_holes_and_a_ring_cut_flat_stay_as_they_were() {
    all_sound([
        ("two holes".to_owned(), TWO_HOLES.to_owned(), 3739.897_664, 1e-5),
        ("a ring cut flat".to_owned(), RING.to_owned(), 9738.568_039, 1e-5),
    ]);
}

/// The 13 further regression files of SolidCraft that came in right before scx#417.
#[test]
fn the_other_regression_files_stay_as_they_were() {
    macro_rules! file {
        ($name:literal) => {
            ($name, include_str!(concat!("../data/", $name, ".step")))
        };
    }
    for (name, text) in [
        file!("ball_screw_flank"),
        file!("bar_stepped_end_sloped"),
        file!("block_hole_two_half_arc_rims"),
        file!("block_hole_two_half_arc_rims_reversed"),
        file!("block_vertex_off_its_edges"),
        file!("elliptic_ring_ends_a_rounding_apart"),
        file!("elliptic_ring_seam_opposite_spline_start"),
        file!("elliptic_ring_seam_opposite_spline_start_above"),
        file!("elliptic_ring_stretched_ends_a_rounding_apart"),
        file!("elliptic_segment"),
        file!("thin_plate_spline_round"),
        file!("tiny_rounds_stepped_bar"),
    ] {
        let b = try_read(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let m = measured(&b.body);
        println!("{name}: {:?} {m:?} {:?} {:?}", b.kind, b.findings.list, b.notes);
    }
}

/// A STEP file written entity by entity: one solid in millimetres, its uncertainty stated.
struct Part {
    s: String,
    n: u32,
    faces: Vec<u32>,
}

impl Part {
    fn new() -> Self {
        Self {
            s: String::new(),
            n: 0,
            faces: Vec::new(),
        }
    }

    fn add(&mut self, entity: &str) -> u32 {
        self.n += 1;
        writeln!(self.s, "#{}={entity};", self.n).unwrap();
        self.n
    }

    fn point(&mut self, p: Vec3) -> u32 {
        self.add(&format!("CARTESIAN_POINT('',({:?},{:?},{:?}))", p.x, p.y, p.z))
    }

    fn axes(&mut self, o: Vec3, z: Vec3, x: Vec3) -> u32 {
        let o = self.point(o);
        let [z, x] = [z, x]
            .map(|d| self.add(&format!("DIRECTION('',({:?},{:?},{:?}))", d.x, d.y, d.z)));
        self.add(&format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"))
    }

    fn vertex(&mut self, p: Vec3) -> u32 {
        let p = self.point(p);
        self.add(&format!("VERTEX_POINT('',#{p})"))
    }

    /// A whole circle about `z` from its point along `x`.
    fn circle(&mut self, o: Vec3, z: Vec3, x: Vec3, r: f64) -> u32 {
        let v = self.vertex(o + x * r);
        let a = self.axes(o, z, x);
        let c = self.add(&format!("CIRCLE('',#{a},{r:?})"));
        self.add(&format!("EDGE_CURVE('',#{v},#{v},#{c},.T.)"))
    }

    /// A bound of one edge.
    fn bound(&mut self, edge: u32, forward: bool) -> u32 {
        let way = if forward { ".T." } else { ".F." };
        let o = self.add(&format!("ORIENTED_EDGE('',*,*,#{edge},{way})"));
        let l = self.add(&format!("EDGE_LOOP('',(#{o}))"));
        self.add(&format!("FACE_BOUND('',#{l},.T.)"))
    }

    /// A bound of a point.
    fn at_point(&mut self, p: Vec3) -> u32 {
        let v = self.vertex(p);
        let l = self.add(&format!("VERTEX_LOOP('',#{v})"));
        self.add(&format!("FACE_BOUND('',#{l},.T.)"))
    }

    fn face(&mut self, bounds: &[u32], surface: u32, same: bool) {
        let bounds: Vec<String> = bounds.iter().map(|b| format!("#{b}")).collect();
        let way = if same { ".T." } else { ".F." };
        let f = self.add(&format!(
            "ADVANCED_FACE('',({}),#{surface},{way})",
            bounds.join(",")
        ));
        self.faces.push(f);
    }

    fn sphere(&mut self, z: Vec3, x: Vec3, r: f64) -> u32 {
        let a = self.axes(Vec3::default(), z, x);
        self.add(&format!("SPHERICAL_SURFACE('',#{a},{r:?})"))
    }

    fn plane(&mut self, o: Vec3, z: Vec3, x: Vec3) -> u32 {
        let a = self.axes(o, z, x);
        self.add(&format!("PLANE('',#{a})"))
    }

    fn file(mut self, uncertainty: f64) -> String {
        let faces: Vec<String> = self.faces.iter().map(|f| format!("#{f}")).collect();
        let shell = self.add(&format!("CLOSED_SHELL('',({}))", faces.join(",")));
        let solid = self.add(&format!("MANIFOLD_SOLID_BREP('',#{shell})"));
        let mm = self.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
        let rad = self.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
        let sr = self.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
        let u = self.add(&format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE({uncertainty:?}),#{mm},'distance_accuracy_value','')"
        ));
        let cx = self.add(&format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{u}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('',''))"
        ));
        self.add(&format!("ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),#{cx})"));
        format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
            self.s
        )
    }
}

const AXES: [(&str, [f64; 3], [f64; 3]); 3] = [
    ("x", [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ("y", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ("z", [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
];

fn vec(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// A ball of radius 5 cut flat at z = 3, its sphere's axis along `axis`, the plane written
/// `off` past the rim.
fn cut_ball((z, x): (Vec3, Vec3), off: f64, uncertainty: f64) -> String {
    let (up, across) = (Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0));
    let mut p = Part::new();
    let rim = p.circle(up * 3.0, up, across, 4.0);
    let sphere = p.sphere(z, x, 5.0);
    let b = p.bound(rim, false);
    p.face(&[b], sphere, true);
    let plane = p.plane(up * (3.0 + off), up, across);
    let b = p.bound(rim, true);
    p.face(&[b], plane, true);
    p.file(uncertainty)
}

/// The cutting plane a hair off the rim the file gives the cut, as other programs round it: the
/// ball less its cap, 448 pi / 3, whichever way the sphere's axes point. With the axis along x or
/// y it came in as the cap, 54.454 mm³, closed and with no finding. The disc a hair off moves the
/// volume by its area times the offset at most.
#[test]
fn a_ball_cut_a_hair_off_its_rim_is_the_ball_less_the_cap() {
    let mut cases = Vec::new();
    for (name, z, x) in AXES {
        for size in [0.0, 1e-6, 1e-5, 1e-4, 3e-3] {
            for off in if size > 0.0 { vec![size, -size] } else { vec![size] } {
                for uncertainty in [1e-6, 1e-5, 1e-2] {
                    let volume = 448.0 * PI / 3.0;
                    cases.push((
                        format!("axis {name}, off {off:?}, uncertainty {uncertainty:?}"),
                        cut_ball((vec(z), vec(x)), off, uncertainty),
                        volume,
                        millionth(volume) + 16.0 * PI * size,
                    ));
                }
            }
        }
    }
    all_sound(cases);
}

/// The ring cut flat with its plane a hair off the edge, or tilted: the ring less its cap.
/// The spline edge lies 1.3e-4 mm off the ring as the file is.
#[test]
fn a_ring_cut_a_hair_off_its_edge_is_the_ring_less_the_cap() {
    let at = line_of(RING, "138");
    let normal = line_of(RING, "139");
    let mut cases = Vec::new();
    // The flat's area, over 28 mm², times the offset; a tilt moves it by its span at most.
    let within = |size: f64| 1e-5 + 60.0 * size;
    for off in [1e-6, -1e-6, 5e-6, -5e-6, 1e-5, -1e-5, 1e-4, -1e-4, 3e-3, -3e-3_f64] {
        cases.push((
            format!("off {off:?}"),
            RING.replace(&at, &format!("#138=CARTESIAN_POINT('',({:?},0.0,0.0));", 23.0 + off)),
            9738.568_039,
            within(off.abs()),
        ));
    }
    for tilt in [1e-6, 1e-5, -1e-5, 1e-4_f64] {
        cases.push((
            format!("tilted {tilt:?}"),
            RING.replace(&normal, &format!("#139=DIRECTION('',(1.0,0.0,{tilt:?}));")),
            9738.568_039,
            within(10.0 * tilt.abs()),
        ));
    }
    all_sound(cases);
}

/// A `VERTEX_LOOP` at a point that is no pole bounds nothing: a ball of radius 6 with one is the
/// whole ball, 288 pi and 144 pi, and says so.
#[test]
fn a_ball_with_a_point_on_it_that_is_no_pole_is_the_whole_ball() {
    for (name, z, x) in AXES {
        let mut p = Part::new();
        let sphere = p.sphere(vec(z), vec(x), 6.0);
        let b = p.at_point(Vec3::new(2.0, 4.0, 4.0));
        p.face(&[b], sphere, true);
        let b = try_read(&p.file(1e-5)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (v, a) = measured(&b.body);
        assert_eq!(b.kind, SolidOrSheet::Solid, "{name}");
        assert!(b.findings.list.is_empty(), "{name}: {:?}", b.findings.list);
        assert!((v - 288.0 * PI).abs() < millionth(v), "{name}: {v}");
        assert!((a - 144.0 * PI).abs() < millionth(a), "{name}: {a}");
    }
}

/// Each body of scx#417 written and read back is the same body.
#[test]
fn the_balls_and_the_ring_are_written_and_read_back() {
    let (off, unc) = (1e-5, 1e-5);
    let mut files: Vec<(String, String, f64)> = balls()
        .map(|(what, text, volume)| (what.to_owned(), text.to_owned(), volume))
        .into();
    files.push(("two holes".to_owned(), TWO_HOLES.to_owned(), 3739.897_664));
    files.push(("a ring cut flat".to_owned(), RING.to_owned(), 9738.568_039));
    for (name, z, x) in AXES {
        let text = cut_ball((vec(z), vec(x)), off, unc);
        files.push((format!("a cut ball, axis {name}"), text, 448.0 * PI / 3.0));
    }
    let mut cases = Vec::new();
    for (what, file, volume) in files {
        match try_read(&file) {
            Ok(b) => cases.push((
                format!("{what}, read back"),
                text(&b.body),
                volume,
                millionth(volume) + 16.0 * PI * off,
            )),
            Err(e) => panic!("{what}: {e}"),
        }
    }
    all_sound(cases);
}
#[allow(dead_code)]
fn unused(_: ImportWarning) {}
