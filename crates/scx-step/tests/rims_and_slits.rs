// Written for solidcorex. Apache-2.0.
//! Faces whose bounds say little about the side they keep: a wall between two rims wound
//! alike, an ellipsoid bounded by the point at its pole or by nothing, or with its seam as a
//! bound of its own, a bound that walks lines out and back, a bent rod whose faces are all
//! written the wrong way round; and the side of an offset or a replica of a trimmed surface.
//!
//! The cases follow the pin's STEP tests (`topology_tests.rs`; each test names its own). The
//! bodies are written here entity by entity and judged by their closed forms.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::fmt::Write as _;

use scx_brep::Document;
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_check::{Scope, check};
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::fmath::{cos, sin};
use scx_p21::{Exchange, parse};
use scx_step::{Built, Note, ReadOptions, import};

type V = [f64; 3];
/// A wall's name and surface, whether the surface's own normal points out, its rims' semi-axes
/// and heights, and the volume between them.
type Wall = (
    &'static str,
    Box<dyn Fn(&mut W) -> u64>,
    bool,
    [f64; 2],
    [f64; 2],
    f64,
);
/// Writes a surface over another one (its entity), and gives its entity.
type Over<'a> = &'a dyn Fn(&mut W, u64) -> u64;

const X: V = [1.0, 0.0, 0.0];
const Y: V = [0.0, 1.0, 0.0];
const Z: V = [0.0, 0.0, 1.0];
const O: V = [0.0; 3];

fn neg(a: V) -> V {
    a.map(|c| -c)
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V) -> V {
    let l = f64::sqrt(dot(a, a));
    a.map(|c| c / l)
}

/// `o + s d`.
fn on(o: V, s: f64, d: V) -> V {
    std::array::from_fn(|i| o[i] + s * d[i])
}

/// A direction square to `d`.
fn square(d: V) -> V {
    unit(cross(d, if d[2].abs() < 0.9 { Z } else { X }))
}

fn list(ids: &[u64]) -> String {
    let ids: Vec<String> = ids.iter().map(|i| format!("#{i}")).collect();
    ids.join(",")
}

fn flag(x: bool) -> &'static str {
    if x { ".T." } else { ".F." }
}

/// Writes a STEP data section one entity at a time.
#[derive(Default)]
struct W {
    s: String,
    n: u64,
}

impl W {
    fn add(&mut self, body: impl AsRef<str>) -> u64 {
        self.n += 1;
        let _ = writeln!(self.s, "#{}={};", self.n, body.as_ref());
        self.n
    }
    fn xyz(&mut self, kind: &str, p: V) -> u64 {
        self.add(format!("{kind}('',({:?},{:?},{:?}))", p[0], p[1], p[2]))
    }
    fn axis(&mut self, o: V, z: V, x: V) -> u64 {
        let (o, z, x) = (
            self.xyz("CARTESIAN_POINT", o),
            self.xyz("DIRECTION", z),
            self.xyz("DIRECTION", x),
        );
        self.add(format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"))
    }
    fn vertex(&mut self, p: V) -> u64 {
        let p = self.xyz("CARTESIAN_POINT", p);
        self.add(format!("VERTEX_POINT('',#{p})"))
    }
    fn edge(&mut self, a: u64, b: u64, curve: u64) -> u64 {
        self.add(format!("EDGE_CURVE('',#{a},#{b},#{curve},.T.)"))
    }
    fn line(&mut self, (va, a): (u64, V), (vb, b): (u64, V)) -> u64 {
        let (o, d) = (
            self.xyz("CARTESIAN_POINT", a),
            self.xyz("DIRECTION", on(b, -1.0, a)),
        );
        let v = self.add(format!("VECTOR('',#{d},1.)"));
        let l = self.add(format!("LINE('',#{o},#{v})"));
        self.edge(va, vb, l)
    }
    fn circle(&mut self, c: V, z: V, x: V, r: f64) -> u64 {
        let a = self.axis(c, z, x);
        self.add(format!("CIRCLE('',#{a},{r:?})"))
    }
    /// The whole circle about `z` through `c + r x` as an edge on one vertex there.
    fn ring(&mut self, c: V, z: V, x: V, r: f64) -> u64 {
        let v = self.vertex(on(c, r, x));
        let k = self.circle(c, z, x, r);
        self.edge(v, v, k)
    }
    /// A bound of `uses`, each an edge and whether it is run forward.
    fn bound(&mut self, uses: &[(u64, bool)], outer: bool) -> u64 {
        let oes: Vec<u64> = uses
            .iter()
            .map(|&(e, along)| self.add(format!("ORIENTED_EDGE('',*,*,#{e},{})", flag(along))))
            .collect();
        let l = self.add(format!("EDGE_LOOP('',({}))", list(&oes)));
        let kind = if outer {
            "FACE_OUTER_BOUND"
        } else {
            "FACE_BOUND"
        };
        self.add(format!("{kind}('',#{l},.T.)"))
    }
    fn surface(&mut self, kind: &str, (o, z, x): (V, V, V), numbers: &str) -> u64 {
        let a = self.axis(o, z, x);
        self.add(format!("{kind}('',#{a}{numbers})"))
    }
    fn plane(&mut self, o: V, z: V) -> u64 {
        self.surface("PLANE", (o, z, square(z)), "")
    }
    fn face(&mut self, bounds: &[u64], surface: u64, same_sense: bool) -> u64 {
        let bounds = list(bounds);
        self.add(format!(
            "ADVANCED_FACE('',({bounds}),#{surface},{})",
            flag(same_sense)
        ))
    }
    /// A flat about `n` inside the ring `rim`, which runs counter-clockwise about `n` when
    /// `along`.
    fn disk(&mut self, o: V, n: V, rim: u64, along: bool) -> u64 {
        let bound = self.bound(&[(rim, along)], true);
        let plane = self.plane(o, n);
        self.face(&[bound], plane, true)
    }
    /// The file: millimetres, radians, an uncertainty of 1e-7 mm, one solid of `faces`.
    fn solid(mut self, faces: &[u64]) -> Exchange {
        let shell = self.add(format!("CLOSED_SHELL('',({}))", list(faces)));
        let solid = self.add(format!("MANIFOLD_SOLID_BREP('',#{shell})"));
        let mm = self.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
        let rad = self.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
        let within = self.add(format!(
            "UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-7),#{mm},'distance_accuracy_value','')"
        ));
        let context = self.add(format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{within}))\
             GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad}))REPRESENTATION_CONTEXT('',''))"
        ));
        self.add(format!(
            "ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),#{context})"
        ));
        let t = format!(
            "ISO-10303-21;\nHEADER;FILE_DESCRIPTION(('t'),'2;1');\
             FILE_NAME('t','',(''),(''),'','','');FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));ENDSEC;\n\
             DATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
            self.s
        );
        parse(&t)
            .unwrap_or_else(|e| panic!("{}\n{t}", e.one_line()))
            .exchange
    }
}

/// The file's one body, imported at the default options and found sound, or why it is not. The
/// body is checked for itself: what the reader notes of the way the file wrote it is no fault.
fn imported(ex: &Exchange) -> Result<Built, String> {
    let doc = Document::default();
    let (settings, stop) = (Settings::new(), Stop::new());
    let mut scratch = Scratch::default();
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let mut got = import(ex, &ReadOptions::default(), &mut cx).map_err(|e| e.to_string())?;
    if let [u] = got.unbuilt.as_slice() {
        return Err(format!(
            "#{} is not built: {} ({:?})",
            u.entity, u.why, u.why
        ));
    }
    let (Some(b), 0) = (got.built.pop(), got.built.len()) else {
        return Err("not one body".into());
    };
    let found = check(&b.body, &mut cx, Scope::Import).map_err(|e| e.to_string())?;
    if !found.is_clean() {
        return Err(format!("{found:?}"));
    }
    Ok(b)
}

/// The number of faces of the file's one solid and its volume, or what is wrong with it.
/// `volume` refuses a body that is inside out.
fn solid(ex: &Exchange) -> Result<(usize, f64), String> {
    let b = imported(ex)?;
    if b.body.regions().filter(|r| r.is_solid()).count() != 1 {
        return Err("no solid of one region".into());
    }
    let v = volume(
        &b.body,
        RelAccuracy::new(1e-9).unwrap(),
        &mut Scratch::default(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .map_err(|e| format!("no volume: {e:?} notes {:?}", b.notes))?;
    Ok((b.body.faces().len(), v.value))
}

/// Holds every case to its faces and volume, and names all that miss it.
#[track_caller]
fn hold(cases: Vec<(String, Exchange, usize, f64)>) {
    let missed: Vec<String> = cases
        .iter()
        .filter_map(|(what, ex, faces, want)| match solid(ex) {
            Ok((n, v)) if n == *faces && (v - want).abs() <= 1e-6 * want => None,
            Ok((n, v)) => Some(format!(
                "{what}: {n} faces, {v}; {faces} and {want} expected"
            )),
            Err(e) => Some(format!("{what}: {e}")),
        })
        .collect();
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// The B-spline surface through `rows` (angle first), a rational circle's nine points round z
/// by the control points of one Bézier piece up the wall, each its semi-axes, its height and its
/// weight; with `swapped` its parameters are exchanged, so its normal points in.
fn wall_net(w: &mut W, rows: &[[f64; 4]], swapped: bool) -> u64 {
    let around = [
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
    ];
    let weight = |(i, j): (usize, usize)| rows[j][3] * if i % 2 == 1 { FRAC_1_SQRT_2 } else { 1.0 };
    let net: Vec<Vec<u64>> = around
        .iter()
        .map(|(x, y)| {
            rows.iter()
                .map(|r| w.xyz("CARTESIAN_POINT", [r[0] * x, r[1] * y, r[2]]))
                .collect()
        })
        .collect();
    let (n, m) = if swapped {
        (rows.len(), 9)
    } else {
        (9, rows.len())
    };
    let at = |i: usize, j: usize| if swapped { (j, i) } else { (i, j) };
    let points: Vec<String> = (0..n)
        .map(|i| {
            let row: Vec<u64> = (0..m).map(|j| net[at(i, j).0][at(i, j).1]).collect();
            format!("({})", list(&row))
        })
        .collect();
    let weights: Vec<String> = (0..n)
        .map(|i| {
            let row: Vec<String> = (0..m).map(|j| format!("{:?}", weight(at(i, j)))).collect();
            format!("({})", row.join(","))
        })
        .collect();
    let up = rows.len();
    let (round, height) = (
        ("(3,2,2,2,3)", "(0.,1.,2.,3.,4.)"),
        (format!("({up},{up})"), "(0.,1.)"),
    );
    let (degrees, mults, knots) = if swapped {
        (
            format!("{},2", up - 1),
            format!("{},{}", height.0, round.0),
            format!("{},{}", height.1, round.1),
        )
    } else {
        (
            format!("2,{}", up - 1),
            format!("{},{}", round.0, height.0),
            format!("{},{}", round.1, height.1),
        )
    };
    w.add(format!(
        "(BOUNDED_SURFACE()B_SPLINE_SURFACE({degrees},({}),.UNSPECIFIED.,.F.,.F.,.F.)\
         B_SPLINE_SURFACE_WITH_KNOTS({mults},{knots},.UNSPECIFIED.)GEOMETRIC_REPRESENTATION_ITEM()\
         RATIONAL_B_SPLINE_SURFACE(({}))REPRESENTATION_ITEM('')SURFACE())",
        points.join(","),
        weights.join(",")
    ))
}

/// A solid between two flats at `z`, its wall one face on `wall` bounded by the two rims of
/// semi-axes `radii` (x, y), each running about +z where `runs` says so. The wall's own normal
/// points out where `out`.
fn walled(
    wall: impl Fn(&mut W) -> u64,
    out: bool,
    radii: [f64; 2],
    z: [f64; 2],
    runs: [bool; 2],
) -> Exchange {
    let mut w = W::default();
    let rims = z.map(|z| {
        let c = [0.0, 0.0, z];
        if radii[0] == radii[1] {
            return w.ring(c, Z, X, radii[0]);
        }
        let v = w.vertex([radii[0], 0.0, z]);
        let a = w.axis(c, Z, X);
        let k = w.add(format!("ELLIPSE('',#{a},{:?},{:?})", radii[0], radii[1]));
        w.edge(v, v, k)
    });
    let mut faces = vec![
        w.disk([0.0, 0.0, z[0]], neg(Z), rims[0], false),
        w.disk([0.0, 0.0, z[1]], Z, rims[1], true),
    ];
    let bounds = [0, 1].map(|i| w.bound(&[(rims[i], runs[i])], false));
    let surface = wall(&mut w);
    faces.push(w.face(&bounds, surface, out));
    w.solid(&faces)
}

/// The surface `parent` mirrored in the plane y = 0.
fn mirrored(w: &mut W, parent: u64) -> u64 {
    let axes = [X, neg(Y), Z].map(|d| w.xyz("DIRECTION", d));
    let o = w.xyz("CARTESIAN_POINT", O);
    let [x, y, z] = axes;
    let op = w.add(format!(
        "CARTESIAN_TRANSFORMATION_OPERATOR_3D('','',#{x},#{y},#{o},1.,#{z})"
    ));
    w.add(format!("SURFACE_REPLICA('',#{parent},#{op})"))
}

/// A wall between two rims that nowhere meet is the band between them, whichever way the file
/// winds each rim (the pin's #36157; #26380 for a cone): the right way round, both about +z and
/// both about -z. A mirrored replica's own normal points in, and it runs along its axis the other
/// way.
///
/// The barrel's profile is the parabola through the control points (3, 0), (4, 1), (3, 2), so
/// r = 3 + 2s with s = t(1 - t) and z = 2t: 2π(9 + 12/6 + 4/30) = 334π/15. The zone of the ball of
/// radius 5 between z = -3 and 3 is π(25·6 - 2·27/3) = 132π.
#[test]
fn a_wall_between_two_rims_is_the_band_however_they_wind() {
    let frame = (O, Z, X);
    let oval = [[3.0, 2.0, 0.0, 1.0], [3.0, 2.0, 2.0, 1.0]];
    let (low, middle) = ([0.0, 2.0], [-3.0, 3.0]);
    let walls: Vec<Wall> = vec![
        (
            "a round spline",
            Box::new(|w| wall_net(w, &[[3.0, 3.0, 0.0, 1.0], [3.0, 3.0, 2.0, 1.0]], false)),
            true,
            [3.0, 3.0],
            low,
            18.0 * PI,
        ),
        (
            "a cylinder",
            Box::new(move |w| w.surface("CYLINDRICAL_SURFACE", frame, ",3.")),
            true,
            [3.0, 3.0],
            low,
            18.0 * PI,
        ),
        (
            "an elliptic spline",
            Box::new(move |w| wall_net(w, &oval, false)),
            true,
            [3.0, 2.0],
            low,
            12.0 * PI,
        ),
        (
            "an elliptic spline closed round v",
            Box::new(move |w| wall_net(w, &oval, true)),
            false,
            [3.0, 2.0],
            low,
            12.0 * PI,
        ),
        (
            "a barrel",
            Box::new(|w| {
                wall_net(
                    w,
                    &[
                        [3.0, 3.0, 0.0, 1.0],
                        [4.0, 4.0, 1.0, 1.0],
                        [3.0, 3.0, 2.0, 1.0],
                    ],
                    false,
                )
            }),
            true,
            [3.0, 3.0],
            low,
            334.0 * PI / 15.0,
        ),
        (
            "a ball's zone",
            Box::new(move |w| w.surface("SPHERICAL_SURFACE", frame, ",5.")),
            true,
            [4.0, 4.0],
            middle,
            132.0 * PI,
        ),
        (
            "a mirrored cylinder",
            Box::new(move |w| {
                let wall = w.surface("CYLINDRICAL_SURFACE", frame, ",3.");
                mirrored(w, wall)
            }),
            false,
            [3.0, 3.0],
            low,
            18.0 * PI,
        ),
        (
            "a mirrored ball's zone",
            Box::new(move |w| {
                let wall = w.surface("SPHERICAL_SURFACE", frame, ",5.");
                mirrored(w, wall)
            }),
            false,
            [4.0, 4.0],
            middle,
            132.0 * PI,
        ),
    ];
    let mut cases = Vec::new();
    for (what, wall, out, radii, z, want) in &walls {
        // About the wall's own normal: its bottom rim about +z when that points out.
        for (how, runs) in [
            ("as it should be", [true, false]),
            ("both about +z", [true, true]),
            ("both about -z", [false, false]),
        ] {
            cases.push((
                format!("{what}, {how}"),
                walled(wall, *out, *radii, *z, runs),
                3,
                *want,
            ));
        }
    }
    hold(cases);
}

/// An ellipsoid as OpenCASCADE writes one, a single rational spline face closed on itself whose
/// two ends are drawn to a point, bounded by a `VERTEX_LOOP` at a pole or by nothing at all, is
/// the whole ellipsoid (the pin's #30664). A point off the poles bounds nothing the reader knows.
///
/// The half circle from pole to pole is one rational cubic: (0, -1), (2, -1), (2, 1), (0, 1) with
/// the weights 1, 1/3, 1/3, 1.
#[test]
fn an_ellipsoid_bounded_by_a_point_at_its_pole_is_whole() {
    let [a, b, c] = [100.0, 60.0, 80.0];
    let rows = [
        [0.0, 0.0, -c, 1.0],
        [2.0 * a, 2.0 * b, -c, 1.0 / 3.0],
        [2.0 * a, 2.0 * b, c, 1.0 / 3.0],
        [0.0, 0.0, c, 1.0],
    ];
    let ellipsoid = |at: &[V], swapped: bool| {
        let mut w = W::default();
        let bounds: Vec<u64> = at
            .iter()
            .map(|&p| {
                let v = w.vertex(p);
                let l = w.add(format!("VERTEX_LOOP('',#{v})"));
                w.add(format!("FACE_BOUND('',#{l},.T.)"))
            })
            .collect();
        let surface = wall_net(&mut w, &rows, swapped);
        let face = w.face(&bounds, surface, !swapped);
        w.solid(&[face])
    };
    let (south, north) = ([0.0, 0.0, -c], [0.0, 0.0, c]);
    let mut cases = Vec::new();
    for swapped in [false, true] {
        for at in [vec![south], vec![north], vec![south, north], vec![]] {
            cases.push((
                format!("{at:?}, swapped {swapped}"),
                ellipsoid(&at, swapped),
                1,
                4.0 / 3.0 * PI * a * b * c,
            ));
        }
        let off = solid(&ellipsoid(&[[a, 0.0, 0.0]], swapped));
        assert!(off.is_err(), "{off:?}");
    }
    hold(cases);
}

/// The same ellipsoid cut flat across its x axis, its seam written as a bound of its own beside
/// the rim of the cut: the face is the ellipsoid less the cap, whichever bound comes first and
/// whichever is marked as the outer one (the pin's `mark_seam_outer` on a spline).
#[test]
fn an_ellipsoid_cut_flat_with_its_seam_as_a_bound_of_its_own_keeps_the_rest() {
    let [a, b, c] = [100.0, 60.0, 80.0];
    let rows = [
        [0.0, 0.0, -c, 1.0],
        [2.0 * a, 2.0 * b, -c, 1.0 / 3.0],
        [2.0 * a, 2.0 * b, c, 1.0 / 3.0],
        [0.0, 0.0, c, 1.0],
    ];
    // The cut at x = -0.6 a takes a cap 0.4 of the semi-axis high; its rim is 0.8 of the section.
    let at = [-0.6 * a, 0.0, 0.0];
    let want = PI * a * b * c * (4.0 / 3.0 - 0.4 * 0.4 * 2.6 / 3.0);
    let mut cases = Vec::new();
    for swapped in [false, true] {
        for (seam_first, outer) in [(true, "the seam"), (false, "the rim"), (false, "neither")] {
            let mut w = W::default();
            let (south, north) = (w.vertex([0.0, 0.0, -c]), w.vertex([0.0, 0.0, c]));
            let frame = w.axis(O, neg(Y), X);
            let column = w.add(format!("ELLIPSE('',#{frame},{a:?},{c:?})"));
            let seam = w.edge(south, north, column);
            let start = w.vertex(on(at, 0.8 * c, Z));
            let frame = w.axis(at, neg(X), Z);
            let section = w.add(format!("ELLIPSE('',#{frame},{:?},{:?})", 0.8 * c, 0.8 * b));
            let rim = w.edge(start, start, section);
            let seam = w.bound(&[(seam, true), (seam, false)], outer == "the seam");
            let hole = w.bound(&[(rim, false)], outer == "the rim");
            let bounds = if seam_first {
                [seam, hole]
            } else {
                [hole, seam]
            };
            let surface = wall_net(&mut w, &rows, swapped);
            let rest = w.face(&bounds, surface, !swapped);
            let flat = w.disk(at, neg(X), rim, true);
            cases.push((
                format!("swapped {swapped}, seam first {seam_first}, {outer} the outer bound"),
                w.solid(&[rest, flat]),
                2,
                want,
            ));
        }
    }
    hold(cases);
}

/// A `RECTANGULAR_TRIMMED_SURFACE` whose senses differ has its basis's normal turned round (ISO
/// 10303-42), and so has an offset or a replica of it: the offset lies on the other side of the
/// basis, and a face that agrees with its surface faces the other way (the pin's
/// `issue_33643_rectangular_trimmed_surface_honours_senses`). A wall of radius 3 written on each
/// such surface, for all four pairs of senses, is the cylinder's, with no face turned over.
#[test]
fn an_offset_or_a_replica_of_a_trimmed_surface_has_its_turned_normal() {
    let offset = |w: &mut W, trimmed: u64| w.add(format!("OFFSET_SURFACE('',#{trimmed},1.,.F.)"));
    let replica = |w: &mut W, trimmed: u64| {
        let o = w.xyz("CARTESIAN_POINT", [0.0, 0.0, 1.0]);
        let op = w.add(format!(
            "CARTESIAN_TRANSFORMATION_OPERATOR_3D('',$,$,#{o},1.,$)"
        ));
        w.add(format!("SURFACE_REPLICA('',#{trimmed},#{op})"))
    };
    let mut missed = Vec::new();
    let carriers: [(&str, Over<'_>, f64); 5] = [
        ("a trimmed surface", &|_, trimmed| trimmed, 0.0),
        ("its offset", &offset, 1.0),
        ("its replica", &replica, 0.0),
        (
            "a replica of its offset",
            &|w, s| {
                let s = offset(w, s);
                replica(w, s)
            },
            1.0,
        ),
        (
            "a trim of its offset",
            &|w, s| {
                let s = offset(w, s);
                trim(w, s, [false, true])
            },
            1.0,
        ),
    ];
    for (what, over, distance) in carriers {
        for swept in [false, true] {
            for senses in [[true, true], [false, true], [true, false], [false, false]] {
                let trimmed_out = senses[0] == senses[1];
                let radius = if trimmed_out {
                    3.0 - distance
                } else {
                    3.0 + distance
                };
                let wall = |w: &mut W| {
                    let basis = if swept {
                        // A circle about z swept along it: its normal points out.
                        let circle = w.circle(neg(Z), Z, X, radius);
                        let d = w.xyz("DIRECTION", Z);
                        let along = w.add(format!("VECTOR('',#{d},1.)"));
                        w.add(format!(
                            "SURFACE_OF_LINEAR_EXTRUSION('',#{circle},#{along})"
                        ))
                    } else {
                        w.surface(
                            "CYLINDRICAL_SURFACE",
                            (neg(Z), Z, X),
                            &format!(",{radius:?}"),
                        )
                    };
                    let trimmed = trim(w, basis, senses);
                    over(w, trimmed)
                };
                let out = trimmed_out != what.starts_with("a trim of");
                let ex = walled(wall, out, [3.0, 3.0], [0.0, 2.0], [true, false]);
                let turned = imported(&ex).is_ok_and(|b| {
                    let turned = |n: &Note| matches!(n, Note::TurnedFace { .. });
                    b.notes.iter().any(turned)
                });
                match solid(&ex) {
                    Ok((3, v)) if (v - 18.0 * PI).abs() < 1e-6 && !turned => {}
                    got => missed.push(format!(
                        "{what}, swept {swept}, senses {senses:?}: {got:?}, turned {turned}"
                    )),
                }
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// `basis` trimmed to a whole turn and 4 mm of its height, run the way of `senses`.
fn trim(w: &mut W, basis: u64, senses: [bool; 2]) -> u64 {
    let [u, v] = senses.map(flag);
    w.add(format!(
        "RECTANGULAR_TRIMMED_SURFACE('',#{basis},0.,{TAU:?},0.,4.,{u},{v})"
    ))
}

/// A closed polygon of the vertices `ring`, as uses of the lines in `edges`.
fn polygon(
    w: &mut W,
    edges: &mut BTreeMap<(u64, u64), u64>,
    ring: &[(u64, V)],
) -> Vec<(u64, bool)> {
    (0..ring.len())
        .map(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            if let Some(&e) = edges.get(&(b.0, a.0)) {
                return (e, false);
            }
            (
                *edges.entry((a.0, b.0)).or_insert_with(|| w.line(a, b)),
                true,
            )
        })
        .collect()
}

/// The six faces of the block from the origin to `size`, its top with the further bounds `inner`.
fn block(w: &mut W, size: V, inner: &[u64]) -> Vec<u64> {
    let corner =
        |i: usize| -> V { std::array::from_fn(|k| if i >> k & 1 == 1 { size[k] } else { 0.0 }) };
    let vertices: Vec<(u64, V)> = (0..8).map(|i| (w.vertex(corner(i)), corner(i))).collect();
    let mut edges = BTreeMap::new();
    let mut faces = Vec::new();
    for a in 0..3 {
        let (b, c) = ((a + 1) % 3, (a + 2) % 3);
        for side in [0, 1 << a] {
            let mut ring = [side, side | 1 << b, side | 1 << b | 1 << c, side | 1 << c];
            if side == 0 {
                ring.reverse();
            }
            let uses = polygon(w, &mut edges, &ring.map(|i| vertices[i]));
            let mut bounds = vec![w.bound(&uses, true)];
            if a == 2 && side != 0 {
                bounds.extend(inner);
            }
            let n: V = std::array::from_fn(|k| match (k == a, side) {
                (false, _) => 0.0,
                (true, 0) => -1.0,
                (true, _) => 1.0,
            });
            let plane = w.plane(corner(side), n);
            faces.push(w.face(&bounds, plane, true));
        }
    }
    faces
}

/// A face's bound that walks lines branching from a point (a Y, a cross, a branch off a branch)
/// out and back encloses nothing: the block is the plain block (the pin's #37222).
#[test]
fn a_branched_slit_in_a_face_takes_nothing_from_it() {
    let at: [V; 6] = [
        [5.0, 5.0],
        [8.0, 5.0],
        [10.0, 7.0],
        [10.0, 3.0],
        [8.0, 9.0],
        [12.0, 9.0],
    ]
    .map(|[x, y]| [x, y, 10.0]);
    // Each branch by its two ends, then the walk: a branch by its place, out or back.
    type Slit = (
        &'static str,
        &'static [[usize; 2]],
        &'static [(usize, bool)],
    );
    let slits: [Slit; 4] = [
        ("one line", &[[0, 1]], &[(0, true), (0, false)]),
        (
            "a Y",
            &[[0, 1], [1, 2], [1, 3]],
            &[
                (0, true),
                (1, true),
                (1, false),
                (2, true),
                (2, false),
                (0, false),
            ],
        ),
        (
            "a cross",
            &[[0, 1], [1, 2], [1, 3], [1, 4]],
            &[
                (1, true),
                (1, false),
                (0, false),
                (0, true),
                (2, true),
                (2, false),
                (3, true),
                (3, false),
            ],
        ),
        (
            "a branch off a branch",
            &[[0, 1], [1, 2], [1, 3], [2, 5]],
            &[
                (0, true),
                (2, true),
                (2, false),
                (1, true),
                (3, true),
                (3, false),
                (1, false),
                (0, false),
            ],
        ),
    ];
    hold(
        slits
            .iter()
            .map(|(what, branches, walk)| {
                let mut w = W::default();
                let vertices = at.map(|p| (w.vertex(p), p));
                let edges: Vec<u64> = branches
                    .iter()
                    .map(|&[a, b]| w.line(vertices[a], vertices[b]))
                    .collect();
                let uses: Vec<(u64, bool)> = walk.iter().map(|&(k, out)| (edges[k], out)).collect();
                let slit = w.bound(&uses, false);
                let faces = block(&mut w, [20.0, 20.0, 10.0], &[slit]);
                (what.to_string(), w.solid(&faces), 6, 4000.0)
            })
            .collect(),
    );
}

/// A cavity of triangular section (4 wide, 6 deep, 10 long: 120 mm³) whose upper edge lies in the
/// block's top face, that line written as one, two or three pieces, each with an edge of its own
/// for either side of the cavity: the top's inner bound walks out on one side's edges and back on
/// the other's (the pin's #37222).
#[test]
fn a_cavity_touching_a_face_along_a_line_in_pieces_keeps_the_face() {
    let cuts: [&[f64]; 3] = [&[], &[9.0], &[7.0, 12.0]];
    hold(
        cuts.iter()
            .map(|cuts| {
                let mut w = W::default();
                let line: Vec<(u64, V)> = [&[5.0], *cuts, &[15.0]]
                    .concat()
                    .iter()
                    .map(|&x| (w.vertex([x, 10.0, 10.0]), [x, 10.0, 10.0]))
                    .collect();
                let [x, y] = [(); 2].map(|()| -> Vec<u64> {
                    line.windows(2).map(|e| w.line(e[0], e[1])).collect()
                });
                let along = |es: &[u64]| es.iter().map(|&e| (e, true)).collect::<Vec<_>>();
                let against = |es: &[u64]| es.iter().rev().map(|&e| (e, false)).collect::<Vec<_>>();
                let slit = w.bound(&[along(&y), against(&x)].concat(), false);
                let mut faces = block(&mut w, [20.0, 20.0, 10.0], &[slit]);
                let low = [
                    [5.0, 8.0, 4.0],
                    [15.0, 8.0, 4.0],
                    [5.0, 12.0, 4.0],
                    [15.0, 12.0, 4.0],
                ]
                .map(|p| (w.vertex(p), p));
                let (start, end) = (line[0], line[line.len() - 1]);
                let [a, b, c, d, a0, a1, b0, b1] = [
                    (low[0], low[1]),
                    (low[2], low[3]),
                    (low[0], low[2]),
                    (low[1], low[3]),
                    (start, low[0]),
                    (end, low[1]),
                    (start, low[2]),
                    (end, low[3]),
                ]
                .map(|(p, q)| w.line(p, q));
                // Each face's normal points out of the part, into the cavity.
                for (uses, o, n) in [
                    (
                        [along(&x), vec![(a1, true), (a, false), (a0, false)]].concat(),
                        low[0].1,
                        [0.0, 6.0, -2.0],
                    ),
                    (
                        [against(&y), vec![(b0, true), (b, true), (b1, false)]].concat(),
                        low[2].1,
                        [0.0, -6.0, -2.0],
                    ),
                    (
                        vec![(a, true), (d, true), (b, false), (c, false)],
                        low[0].1,
                        Z,
                    ),
                    (vec![(a0, true), (c, true), (b0, false)], low[0].1, X),
                    (vec![(b1, true), (d, false), (a1, false)], low[1].1, neg(X)),
                ] {
                    let bound = w.bound(&uses, true);
                    let plane = w.plane(o, unit(n));
                    faces.push(w.face(&[bound], plane, true));
                }
                (format!("cuts {cuts:?}"), w.solid(&faces), 11, 3880.0)
            })
            .collect(),
    );
}

/// A rod of radius 1 bent round 5 through three quarter turns, each a face on the one torus with
/// its seam, between two flat ends (the pin's #34575): (3/4) 2π 5 of π. The torus faces' loops are
/// written the right way round, or all three the wrong way round, where only the flats show it.
#[test]
fn a_bent_rod_whose_torus_faces_are_all_turned_is_the_rod() {
    let mut cases = Vec::new();
    for turned in [false, true] {
        let mut w = W::default();
        let out = |t: f64| [cos(t), sin(t), 0.0];
        let quarter = |k: usize| k as f64 * PI / 2.0;
        // A section at each quarter: a circle about the way the rod runs, from its outermost point.
        let vertices = [0, 1, 2, 3].map(|k| w.vertex(on(O, 6.0, out(quarter(k)))));
        let sections = [0, 1, 2, 3].map(|k| {
            let d = out(quarter(k));
            let k3 = w.circle(on(O, 5.0, d), cross(Z, d), d, 1.0);
            w.edge(vertices[k], vertices[k], k3)
        });
        let seams = [0, 1, 2].map(|k| {
            let circle = w.circle(O, Z, X, 6.0);
            w.edge(vertices[k], vertices[k + 1], circle)
        });
        let mut faces = Vec::new();
        for k in 0..3 {
            // Along the rod on the seam, back round the far section, against the seam and round
            // the near one.
            let mut uses = vec![
                (seams[k], true),
                (sections[k + 1], false),
                (seams[k], false),
                (sections[k], true),
            ];
            if turned {
                uses = uses.iter().rev().map(|&(e, along)| (e, !along)).collect();
            }
            let bound = w.bound(&uses, true);
            let torus = w.surface("TOROIDAL_SURFACE", (O, Z, X), ",5.,1.");
            faces.push(w.face(&[bound], torus, true));
        }
        for (k, along) in [(0, false), (3, true)] {
            let d = out(quarter(k));
            let way = cross(Z, d);
            let n = if along { way } else { neg(way) };
            faces.push(w.disk(on(O, 5.0, d), n, sections[k], along));
        }
        cases.push((
            format!("turned {turned}"),
            w.solid(&faces),
            5,
            0.75 * TAU * 5.0 * PI,
        ));
    }
    hold(cases);
}
