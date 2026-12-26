// Written for solidcorex. Apache-2.0.
//! The second round of edge cases: `cargo run --release -- <table>` prints one table, with the
//! expected value of each row worked out here and never by scx. The tables: `cone-cut`,
//! `small-loop`, `tight-curve`, `steep-top`, `long-screw`, `run-out`, `high-dome`.

mod shapes;

use scx_brep::Brep;
use scx_local::{DomeShape, Motion, Profile, dome, draft_faces, move_faces};
use scx_num::frame::Sense;
use scx_num::vector2d::Vec2;
use scx_num::vector3d::UnitVec3;
use scx_offset::{Join, offset_faces};
use scx_planar::Segment;
use scx_surface::Plane;

use shapes::{
    PI, R, block, common, cone, cubic, cut, cylinder, extruded, frame, full, integral, kept, line,
    mesh, mm, p2, p3, screw, short, top_at, under, upright, v3, volume_of, with,
};

/// One row: what is built, the volume it should have (`None`: a refusal is right), and what
/// scx makes of it.
fn row(what: &str, expected: Option<f64>, body: &R, chord: f64) {
    let want = expected.map_or("a refusal".into(), |v| format!("{v:.9}"));
    let b = match body {
        Err(e) => return println!("| {what} | {want} | refused: {} | | | |", short(e, 230)),
        Ok(b) => b,
    };
    let volume = match volume_of(b) {
        Ok(v) => match expected {
            Some(w) if (v - w).abs() <= 1e-8 * w => "right".into(),
            _ => format!("{v:.9}"),
        },
        Err(e) => short(&e, 90),
    };
    let drawn = match mesh(b, chord) {
        Ok(n) => format!("{n} triangles"),
        Err(e) => short(&e, 90),
    };
    println!(
        "| {what} | {want} | {volume} | {} | {} | {drawn} |",
        full(b),
        kept(b)
    );
}

fn head(first: &str) {
    println!("| {first} | expected | volume | full check | contract | mesh |");
    println!("|---|---|---|---|---|---|");
}

/// The area of the part of a disc of radius `r` whose x is over `d`.
fn segment(r: f64, d: f64) -> f64 {
    if d >= r {
        0.0
    } else if d <= -r {
        PI * r * r
    } else {
        r * r * (d / r).acos() - d * (r * r - d * d).sqrt()
    }
}

/// A stump (foot and top radius, height), its seam at `seam` degrees, cut along the plane
/// `z = c + k x` and checked against its volume by slices: the part under it, or over it.
fn cut_stump(r: [f64; 2], h: f64, [c, k]: [f64; 2], over: bool, seam: f64) -> Brep {
    let f = upright(seam);
    let whole = if r[0] == r[1] {
        cylinder(&f, r[0], h)
    } else {
        cone(&f, r, h)
    };
    let b = whole
        .and_then(|b| {
            let below = under(c, k)?;
            if over {
                cut(&b, &below)
            } else {
                common(&b, &below)
            }
        })
        .expect("a cut stump");
    let v = cut_volume(r, h, [c, k], over);
    let got = volume_of(&b).expect("a volume");
    assert!(
        (got - v).abs() < 1e-6,
        "{r:?} {c} {k} {over} {seam}: {got} for {v}"
    );
    b
}

fn cut_volume(r: [f64; 2], h: f64, [c, k]: [f64; 2], over: bool) -> f64 {
    let at = |z: f64| segment(r[0] + (r[1] - r[0]) * z / h, (z - c) / k);
    let below = integral(&at, 0.0, h, 1e-10);
    let whole = PI * h / 3.0 * (r[0] * r[0] + r[0] * r[1] + r[1] * r[1]);
    if over { whole - below } else { below }
}

/// Cone stumps cut along a slanting plane: the seams without a display mesh, chord by chord.
fn cone_cut() {
    const CHORDS: [f64; 6] = [0.05, 0.02, 0.01, 0.005, 0.002, 0.001];
    println!("| stump, kept | volume | seams of 24 without a mesh at chord {CHORDS:?} |");
    println!("|---|---|---|");
    for (r, h, plane) in [
        ([5.0, 1.0], 8.0, [4.0, 0.5]),
        ([5.0, 2.0], 8.0, [3.0, 0.5]),
        ([5.0, 2.0], 8.0, [4.0, 0.5]),
        ([10.0, 5.0], 20.0, [8.0, 0.5]),
        ([10.0, 7.0], 20.0, [8.0, 0.5]),
        ([5.0, 4.0], 8.0, [4.0, 0.5]),
        ([5.0, 5.0], 8.0, [4.0, 0.5]),
    ] {
        for over in [false, true] {
            let (mut bad, mut first) = ([0; CHORDS.len()], None);
            for seam in (0..360).step_by(15).map(f64::from) {
                let b = cut_stump(r, h, plane, over, seam);
                for (n, chord) in bad.iter_mut().zip(CHORDS) {
                    if let Err(e) = mesh(&b, chord) {
                        *n += 1;
                        let said = || {
                            let e = short(&e, 60);
                            format!("seam {seam}°, chord {chord}: {e}, check {}", full(&b))
                        };
                        first.get_or_insert_with(said);
                    }
                }
            }
            let ([c, k], v) = (plane, cut_volume(r, h, plane, over));
            println!(
                "| R{} to R{}, {h} high, {} z = {c} + {k} x | {v:.6} | {bad:?} {} |",
                r[0],
                r[1],
                if over { "over" } else { "under" },
                first.unwrap_or_default()
            );
        }
    }
    println!(
        "\nplanes z = c + k x, c 2 to 6, k 0.1, 0.25, 0.5, 0.75, 1, twelve seams, both parts\n"
    );
    println!("| stump | bodies | without a mesh at chord 0.05, 0.01, 0.002 |");
    println!("|---|---|---|");
    for top in [0.5, 1.0, 2.0, 3.0, 4.0, 5.0] {
        let (mut bodies, mut bad) = (0, [0; 3]);
        for (c, k) in [2.0, 3.0, 4.0, 5.0, 6.0]
            .into_iter()
            .flat_map(|c| [0.1, 0.25, 0.5, 0.75, 1.0].map(|k| (c, k)))
        {
            for seam in (0..360).step_by(30).map(f64::from) {
                for over in [false, true] {
                    let b = cut_stump([5.0, top], 8.0, [c, k], over, seam);
                    bodies += 1;
                    for (n, chord) in bad.iter_mut().zip([0.05, 0.01, 0.002]) {
                        *n += usize::from(mesh(&b, chord).is_err());
                    }
                }
            }
        }
        println!("| R5 to R{top}, 8 high | {bodies} | {bad:?} |");
    }
}

/// A line closed by a cubic that crosses itself at its top, extruded by 5.
fn small_loop() {
    head("handles, size, the loop's height and width");
    for (scale, sizes) in [
        (1.0, &[1.0, 0.2, 0.1, 0.05, 0.02, 0.01, 0.001][..]),
        (0.1, &[1.0, 0.5, 0.2, 0.1, 0.05]),
        (10.0, &[0.1, 0.05, 0.02, 0.01, 0.005]),
        (100.0, &[0.05, 0.01, 0.005, 0.001]),
    ] {
        for &e in sizes {
            // about its middle the curve is x = (40 + 6 e) s^3 - 1.5 e s, y = 7.5 - 30 s^2
            let s2: f64 = 1.5 * e / (40.0 + 6.0 * e);
            let (tall, wide) = (30.0 * s2 * scale, 2.0 * (s2 / 3.0).sqrt() * e * scale);
            let c = [[10.0, 0.0], [-e, 10.0], [10.0 + e, 10.0], [0.0, 0.0]];
            let c = c.map(|p| p.map(|x| x * scale));
            let body = extruded(vec![line(c[3], c[0]), cubic(c)], 5.0);
            let what = format!(
                "({}, 10), ({}, 10), times {scale}: {tall:.4} x {wide:.5}",
                10.0 + e,
                -e
            );
            row(&what, None, &body, 0.01);
        }
    }
}

/// Curves far tighter than the body is large, and far wider than the resolution.
fn tight_curve() {
    head("shape, its smallest radius of curvature");
    for (a, b) in [
        (100.0, 1.2),
        (100.0, 1.05),
        (100.0, 0.95),
        (100.0, 0.5),
        (100.0, 0.1),
        (10.0, 0.11),
        (10.0, 0.09),
        (1000.0, 11.0),
        (1000.0, 9.0),
    ] {
        let half = |from: f64| Segment::Ellipse {
            start: p2([from, 0.0]),
            end: p2([-from, 0.0]),
            centre: p2([0.0, 0.0]),
            major: Vec2::new(a, 0.0),
            ratio: b / a,
            sense: Sense::Forward,
        };
        let what = format!("ellipse {a} x {b}, 5 high: {:.5}", b * b / a);
        let v = 5.0 * PI * a * b;
        row(
            &what,
            Some(v),
            &extruded(vec![half(a), half(-a)], 5.0),
            0.01,
        );
    }
    for (r, h) in [
        (5.0, 0.06),
        (5.0, 0.04),
        (50.0, 0.6),
        (50.0, 0.4),
        (50.0, 0.1),
    ] {
        let what = format!(
            "rod R{r}, 10 high, elliptical dome {h} high: {:.5}",
            h * h / r
        );
        let v = PI * r * r * (10.0 + 2.0 / 3.0 * h);
        row(&what, Some(v), &domed(r, h, Profile::Elliptical), 0.01);
    }
}

fn domed(r: f64, h: f64, profile: Profile) -> R {
    let b = cylinder(&upright(0.0), r, 10.0)?;
    let top = top_at(&b, [0.0, 0.0, 10.0]);
    with(|cx| dome(&b, top, mm(h), DomeShape::Outward(profile), cx)).map(|d| d.body)
}

/// A rod with a spherical dome far higher than its radius.
fn high_dome() {
    head("rod R5, 10 high, spherical dome");
    for h in [5.0, 20.0, 40.0, 45.0, 50.0, 100.0] {
        let v = PI * 250.0 + PI * h * (75.0 + h * h) / 6.0;
        row(
            &format!("{h} high"),
            Some(v),
            &domed(5.0, h, Profile::Spherical),
            0.01,
        );
    }
}

/// The top of a block of 10, turned about its edge at x = 0 until it falls to the opposite foot
/// and past it.
fn steep_top() {
    head("the top falls by, asked as");
    let cube = block([0.0; 3], [10.0; 3]).expect("a block");
    let top = top_at(&cube, [0.0, 0.0, 10.0]);
    // the block under a line that falls by `t` for each mm along x
    let left = |t: f64| 10.0 * if t <= 1.0 { 100.0 - 50.0 * t } else { 50.0 / t };
    for deg in [30.0_f64, 44.99, 45.0, 45.01, 60.0] {
        let t = if deg == 45.0 {
            1.0
        } else {
            deg.to_radians().tan()
        };
        let by = Motion::Rotate {
            point: p3([0.0, 0.0, 10.0]),
            axis: UnitVec3::Y,
            angle: deg.to_radians(),
        };
        let b = with(|cx| move_faces(&cube, &[top], by, cx)).map(|d| d.body);
        row(
            &format!("{deg}°, `move_faces` (turn)"),
            Some(left(t)),
            &b,
            0.01,
        );
        let held = Plane::new(frame([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
        let (pull, angle) = (UnitVec3::X, deg.to_radians());
        let b = with(|cx| draft_faces(&cube, &[top], &held, pull, angle, cx)).map(|d| d.body);
        row(&format!("{deg}°, `draft_faces`"), Some(left(t)), &b, 0.01);
    }
    // the same end reached by lowering a top that slants already: from 10 to 5 over the block
    let slant = common(&cube, &under(10.0, -0.5).expect("a half space")).expect("a wedge");
    let top = top_at(&slant, [0.0, 0.0, 10.0]);
    for down in [4.99_f64, 5.0, 6.0] {
        let h = 10.0 - down;
        let v = 10.0 * if h >= 5.0 { 10.0 * h - 25.0 } else { h * h };
        let by = Motion::Translate(v3([0.0, 0.0, -down]));
        let b = with(|cx| move_faces(&slant, &[top], by, cx)).map(|d| d.body);
        row(
            &format!("lowered by {down}, `move_faces`"),
            Some(v),
            &b,
            0.01,
        );
        let by = mm(-down / 1.25_f64.sqrt());
        let b = with(|cx| offset_faces(&slant, &[(top, by)], Join::Extend, cx)).map(|d| d.body);
        row(
            &format!("lowered by {down}, `offset_faces`"),
            Some(v),
            &b,
            0.01,
        );
    }
}

/// A square of 1 carried round an axis many times, and a thread cut with it.
fn long_screw() {
    head("turns, rise a turn");
    let square = |z: f64| [[5.0, z], [6.0, z], [6.0, z + 1.0], [5.0, z + 1.0]];
    for pitch in [1.5, 2.0, 5.0] {
        for turns in [3.0, 15.0, 15.9, 16.0, 16.1, 20.0, 40.0] {
            // the square's first moment about the axis is 5.5
            let v = 2.0 * PI * 5.5 * turns;
            let b = screw(&square(0.0), pitch, turns, &[]);
            row(&format!("{turns}, {pitch}"), Some(v), &b, 0.05);
        }
    }
    // grooves in a bar R6: the profile inside the bar has the area and the first moment given
    let flat = [[5.0, 0.9], [6.5, 0.2], [6.5, 1.8], [5.0, 1.1]];
    let sharp = [[5.0, 1.0], [6.5, 0.2], [6.5, 1.8]];
    for (name, groove, moment) in [
        ("square groove", &square(1.0)[..], 5.5),
        ("V groove with a flat root", &flat, groove_moment(0.2)),
        ("V groove with a sharp root", &sharp, groove_moment(0.0)),
    ] {
        for turns in [15.0, 20.0, 40.0] {
            let h = 2.0 * turns + 4.0;
            let v = PI * 36.0 * h - 2.0 * PI * moment * turns;
            let b = screw(groove, 2.0, turns, &[])
                .and_then(|s| cut(&cylinder(&upright(0.0), 6.0, h)?, &s));
            let what = format!("bar R6 less a {name}, {turns}, 2");
            row(&what, Some(v), &b, 0.05);
        }
    }
}

/// The first moment about the axis of a V groove 1.6 wide at R6.5, `root` wide at R5, up to R6.
fn groove_moment(root: f64) -> f64 {
    let width = |r: f64| root + (1.6 - root) * (r - 5.0) / 1.5;
    integral(&|r| r * width(r), 5.0, 6.0, 1e-13)
}

/// A square groove cut into a bar R6, 12 high.
fn run_out() {
    head("groove");
    let at = |z: f64| [[5.0, z], [7.0, z], [7.0, z + 1.0], [5.0, z + 1.0]];
    let bar = |seam: f64| cylinder(&upright(seam), 6.0, 12.0).expect("a bar");
    let whole = PI * 36.0 * 12.0;
    // a groove as deep as 5 + h takes half of 36 - (5 + h)² for each radian
    let depth = |h: f64| (0.5 * (36.0 - (5.0 + h).powi(2))).max(0.0);
    let b = screw(&at(2.0), 2.0, 3.0, &[]).and_then(|s| cut(&bar(0.0), &s));
    let v = whole - 2.0 * PI * 3.0 * depth(0.0);
    row("both ends in the bar, 3 turns", Some(v), &b, 0.02);
    for (to, how) in [
        (1.2, "leaves the bar"),
        (1.0, "ends at its wall"),
        (0.9, "stays in it"),
    ] {
        let law = [(2.0, 0.0), (2.5, to)];
        let b = screw(&at(2.0), 2.0, 2.5, &law).and_then(|s| cut(&bar(0.0), &s));
        let run = integral(&|t| depth(to * t / 0.5), 0.0, 0.5, 1e-11);
        let v = whole - 2.0 * PI * (2.0 * depth(0.0) + run);
        row(
            &format!("2.5 turns, over the last half {to} outward: it {how}"),
            Some(v),
            &b,
            0.02,
        );
    }
    for seam in [0.0, 37.0] {
        let b = screw(&at(-3.0), 2.0, 9.0, &[]).and_then(|s| cut(&bar(seam), &s));
        // half of each rise is groove
        let v = whole - 0.5 * 12.0 * 2.0 * PI * depth(0.0);
        row(
            &format!("through both ends, the bar's seam at {seam}°"),
            Some(v),
            &b,
            0.02,
        );
    }
}

fn main() {
    let tables: [(&str, fn()); 7] = [
        ("cone-cut", cone_cut),
        ("small-loop", small_loop),
        ("tight-curve", tight_curve),
        ("steep-top", steep_top),
        ("long-screw", long_screw),
        ("run-out", run_out),
        ("high-dome", high_dome),
    ];
    let asked: Vec<String> = std::env::args().skip(1).collect();
    for (name, print) in tables {
        if asked.is_empty() || asked.iter().any(|a| a == name) {
            println!("\n{name}\n");
            print();
        }
    }
}
