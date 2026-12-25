// Written for solidcorex. Apache-2.0.
//! Round trips of the balls of [`super`] where they are part of a larger body, moved, or read
//! another way: the side of the rims the ball is on, and all the file says of it, has to be what
//! it was. The volumes are closed forms.

use super::*;
use scx_brep::op::Proofs;
use scx_num::math::Affine;
use scx_num::units::Resolution;
use scx_p21::protocol::Ap242Edition;

const Z: V = [0.0, 0.0, 1.0];

fn under<R>(proofs: Proofs, f: impl FnOnce(&mut Cx<'_>) -> R) -> R {
    in_document(&doc(), proofs, f)
}

fn in_document<R>(doc: &Document, proofs: Proofs, f: impl FnOnce(&mut Cx<'_>) -> R) -> R {
    let stop = Stop::new();
    let settings = Settings::new().with_proofs(proofs);
    let mut scratch = Scratch::default();
    f(&mut Cx::new(doc, &settings, &mut scratch, &stop, &NoTrace))
}

fn moved(b: &Brep, by: &Affine) -> Brep {
    let mut d = b.edit();
    d.transform(by, &doc()).unwrap();
    d.finish(&doc()).map_err(|u| u.cause).unwrap().0
}

/// `text` with the inch for its unit of length, so that everything in it is 25.4 times as large.
fn in_inches(text: &str) -> String {
    let unit = text
        .lines()
        .find(|l| l.contains(".MILLI.,.METRE."))
        .unwrap();
    let (id, _) = unit.split_once('=').unwrap();
    let inch = format!(
        "{id}=(CONVERSION_BASED_UNIT('INCH',#9000001)LENGTH_UNIT()NAMED_UNIT(#9000002));\n\
         #9000001=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#9000003);\n\
         #9000002=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n\
         #9000003=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));"
    );
    text.replace(unit, &inch)
}

/// Reads `text` in both modes: one body, no finding, no note, this volume.
fn comes_back(text: &str, volume: f64, what: &str) {
    let ex = parse(text).unwrap().exchange;
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let imp = under(proofs, |cx| import(&ex, &ReadOptions::default(), cx)).unwrap();
        assert!(
            imp.unbuilt.is_empty() && imp.built.len() == 1,
            "{what} {proofs:?}: {:?}",
            imp.unbuilt
        );
        let built = &imp.built[0];
        assert!(built.findings.list.is_empty(), "{what}: {built:?}");
        let turned = |n: &&Note| !matches!(n, Note::PastRatio { .. });
        assert_eq!(built.notes.iter().find(turned), None, "{what} {proofs:?}");
        let v = measure(&built.body).0;
        assert!((v / volume - 1.0).abs() < 1e-7, "{what} {proofs:?}: {v}");
    }
}

/// Reads `text` in documents ten and a hundred times as coarse as the file: one body, no finding,
/// this volume. The reader may note what it takes for one point there.
fn comes_back_coarse(text: &str, volume: f64, what: &str) {
    let ex = parse(text).unwrap().exchange;
    for zone in [1e-4, 1e-3] {
        let doc = Document::with_resolution(Resolution::new(mm(zone)).unwrap());
        for proofs in [Proofs::Prove, Proofs::Sample] {
            let imp = in_document(&doc, proofs, |cx| import(&ex, &ReadOptions::default(), cx));
            let imp = imp.unwrap();
            assert!(imp.unbuilt.is_empty(), "{what}, {zone}: {:?}", imp.unbuilt);
            assert_eq!(imp.built.len(), 1, "{what}, {zone}");
            let built = &imp.built[0];
            assert!(built.findings.list.is_empty(), "{what}, {zone}: {built:?}");
            let v = measure(&built.body).0;
            assert!((v / volume - 1.0).abs() < 1e-6, "{what}, {zone}: {v}");
        }
    }
}

/// The cap `h` high of a ball of radius `r`.
fn cap(r: f64, h: f64) -> f64 {
    PI * h * h * (3.0 * r - h) / 3.0
}

fn op(a: &Brep, b: &Brep, how: BooleanOp) -> Brep {
    run(|cx| boolean(a, b, how, cx)).unwrap().body
}

/// The ball of a larger body, more than half of it and its seam under the rim: on a rod, as the
/// hollow of a block (the material outside it, the opening narrower than the ball), run into
/// another ball, and less one. Each with the sphere's axis square to the rim's and beside it, in
/// either mode, in the first and the fourth edition, in millimetres and in inches.
#[test]
fn a_ball_that_is_part_of_a_body_is_written_with_a_pole_and_comes_back_on_its_side() {
    let (r, whole) = (10.0, 4.0 / 3.0 * PI * 1000.0);
    let x = X;
    for z in [Z, unit([0.3, -0.5, 0.8])] {
        let one = ball(&frame([0.0; 3], z, x), r);
        let rod = Cut::Bore {
            way: x,
            r: 6.0,
            floor: 0.0,
        }
        .tool(r);
        let hollow = block([-30.0, -20.0, -20.0], [36.0, 40.0, 40.0]);
        // Radii 10 and 5, 9 apart: their circle is 78/9 from the first's centre and 1/3 from the
        // second's. That one's seam is under the rim too; one of its poles is in the first ball
        // when it is not upright.
        let other = ball(&frame([9.0, 0.0, 0.0], z, [-1.0, 0.0, 0.0]), 5.0);
        let (near, far) = (cap(r, r - 78.0 / 9.0), cap(5.0, 5.0 + 1.0 / 3.0));
        let small = 4.0 / 3.0 * PI * 125.0;
        let cases = [
            (
                "on a rod",
                op(&one, &rod, BooleanOp::Union),
                whole + PI * 36.0 * (20.0 - 8.0) - cap(r, 2.0),
                1,
            ),
            (
                "a hollow",
                op(&hollow, &one, BooleanOp::Subtract),
                36.0 * 1600.0 - (whole - cap(r, 4.0)),
                1,
            ),
            (
                "two balls",
                op(&one, &other, BooleanOp::Union),
                whole + small - (near + small - far),
                if z == Z { 2 } else { 1 },
            ),
            (
                "less a ball",
                op(&one, &other, BooleanOp::Subtract),
                whole - (near + small - far),
                1,
            ),
        ];
        for (name, body, volume, points) in cases {
            for edition in [Ap242Edition::First, Ap242Edition::Fourth] {
                let what = format!("{name}, axis {z:?}, {edition:?}");
                let opts = WriteOptions::default().in_edition(edition);
                let write = |proofs| {
                    let bodies = [Body::new("Ball", &body)];
                    let w = under(proofs, |cx| write_bodies("part", &bodies, &opts, cx));
                    w.unwrap().into_parts().0
                };
                let file = write(Proofs::Prove);
                assert_eq!(boundaries(&file.exchange)[0], points, "{what}");
                comes_back(&file.text, volume, &what);
                let inch = 25.4_f64 * 25.4 * 25.4;
                comes_back(&in_inches(&file.text), volume * inch, &what);
                comes_back(&write(Proofs::Sample).text, volume, &what);
            }
        }
    }
}

/// A ball with two holes across its seam, mirrored, scaled, turned and far from the origin.
#[test]
fn a_moved_ball_with_holes_comes_back_as_it_was() {
    // Their axes are 50 degrees apart: 4.2 at the floors, more than the two radii.
    let cuts = [Cut::bore(X, 2.0), Cut::bore(unit([1.0, 0.1, 1.2]), 2.0)];
    let (body, volume, _) = cut_ball(Z, X, 10.5, &cuts);
    close(measure(&body).0, volume, 1e-9);
    let c = Point3::new(1.0, 2.0, 3.0);
    let way = Vec3::new(1.0, 0.3, -0.4);
    let scaled = |k: f64| (Affine::uniform_scaling(c, k).unwrap(), k * k * k);
    for (by, k) in [
        (Affine::reflection(c, way).unwrap(), 1.0),
        (Affine::rotation(c, way, 0.777).unwrap(), 1.0),
        (Affine::translation(Vec3::new(1.234e5, -3.3e5, 7.7e4)), 1.0),
        scaled(0.1),
        scaled(1000.0),
    ] {
        let what = format!("{by:?}");
        let file = written(&moved(&body, &by), "Ball").into_parts().0;
        assert_eq!(boundaries(&file.exchange)[0], 1, "{what}");
        comes_back(&file.text, volume * k, &what);
    }
}

/// What the file says of the body and its faces is kept without the seam: the names, the body's
/// colour and a face's own, the layer, and the two places an assembly has it in.
#[test]
fn a_bored_ball_in_an_assembly_keeps_its_names_colours_and_places() {
    let (body, volume, _) = cut_ball(Z, X, 10.5, &[Cut::bore(X, 3.0)]);
    let colour = |r, g, b| Colour::opaque([r, g, b]).unwrap();
    let (red, blue) = (colour(1.0, 0.0, 0.0), colour(0.0, 0.0, 1.0));
    let sphere = body
        .faces()
        .find(|f| matches!(f.surface(), Surface::Sphere(_)))
        .unwrap()
        .id();
    let faces = [(sphere, blue.clone())];
    let mut ball = Body::new("Bored ball", &body);
    ball.colour = Some(&red);
    ball.faces = &faces;
    ball.layer = "Balls";
    let place = |placement| Child {
        part: 1,
        placement,
        name: "",
    };
    let parts = [
        Part {
            name: "Root",
            children: vec![place(at([0.0; 3])), place(frame([50.0, 0.0, 0.0], X, Z))],
            ..Part::default()
        },
        Part {
            name: "Ball",
            bodies: vec![ball],
            ..Part::default()
        },
    ];
    let named = FaceName {
        part: 1,
        body: 0,
        face: sphere,
        name: "round".into(),
    };
    let opts = WriteOptions::default().naming_faces([named]);
    let file = run(|cx| write(&parts, 0, &opts, cx))
        .unwrap()
        .into_parts()
        .0;
    assert_eq!(boundaries(&file.exchange)[0], 1);
    comes_back(&file.text, volume, "assembly");
    let (ex, imp) = read_back(&file.text);
    let built = &imp.built[0];
    assert_eq!(built.name, "Bored ball");
    assert_eq!(imp.read.products.placements_of(built.entity).count(), 2);
    let look = presentation(&ex);
    let face = ex
        .instances()
        .find(|(_, e)| e.name() == "ADVANCED_FACE" && e.params()[0].as_str() == Some("round"))
        .unwrap()
        .0;
    let solid = solid_named(&ex, "Bored ball");
    assert_eq!(look.styles[&solid].colour, [1.0, 0.0, 0.0]);
    assert_eq!(look.styles[&face].colour, [0.0, 0.0, 1.0]);
    assert_eq!(look.layers.len(), 1);
}

/// A pole's vertex just at the file's uncertainty, near the origin and far from it, in millimetres
/// and in inches: where the reader would no longer take its point for the pole, the writer has
/// written the pole itself already.
#[test]
fn a_pole_at_the_limit_of_the_files_uncertainty_is_built() {
    let zone = doc().resolution().zone().mm();
    let r = 10.0;
    // 63 degrees over, where a radius of 10 mm in inches rounds the other way.
    let over = unit([
        fmath::sin(1.1) * 0.6,
        fmath::sin(1.1) * 0.8,
        fmath::cos(1.1),
    ]);
    for (z, far) in [
        (Z, [0.0; 3]),
        (over, [0.0; 3]),
        (over, [1234.5, -987.6, 4567.8]),
        (over, [1e5 + 0.3, 2e5 + 0.7, -3e5 - 0.1]),
    ] {
        let x = square(z);
        let away = Affine::translation(Vec3::new(far[0], far[1], far[2]));
        let (whole, volume, _) = cut_ball(z, x, r, &[Cut::bore(x, 3.0)]);
        let whole = moved(&whole, &away);
        let top = away.apply(Point3::new(r * z[0], r * z[1], r * z[2]));
        let pole = whole
            .vertices()
            .find(|v| (v.point() - top).length() < 1e-6)
            .unwrap()
            .id();
        for (way, e) in [z, x, unit([0.3, 0.5, -0.7])]
            .into_iter()
            .flat_map(|w| [-2e-3, -1e-9, -1e-12, 0.0, 1e-12, 1e-6].map(|e| (w, e)))
        {
            let what = format!("axis {z:?} at {far:?}, off along {way:?}, {e}");
            let off = with_vertex_off(&whole, pole, way.map(|c| c * zone * (1.0 + e)));
            let file = written(&off, "Ball").into_parts().0;
            assert_eq!(boundaries(&file.exchange)[0], 1, "{what}");
            comes_back(&file.text, volume, &what);
            let inch = 25.4_f64 * 25.4 * 25.4;
            comes_back(&in_inches(&file.text), volume * inch, &what);
        }
    }
}

/// Three flats round the equator, the gaps between them closed until the writer keeps the seam:
/// the narrowest gaps it leaves the seam out for, to 1e-9 mm, and the widest it does not.
/// The reader builds both, also in a document a hundred times as coarse as the file, where the first
/// have just the room its seam needs; and so it does a ball whose rim passes 1e-4 mm from a pole.
#[test]
fn flats_as_close_as_the_writer_takes_them_are_built() {
    let (r, zone) = (10.0, doc().resolution().zone().mm());
    for far in [[0.0; 3], [1234.5, -987.6, 4567.8]] {
        let away = Affine::translation(Vec3::new(far[0], far[1], far[2]));
        let file = |gap: f64| {
            let half = PI / 3.0 - 0.5 * gap / r;
            let flats = [0.0, 1.0, 2.0].map(|i| {
                let turn = 0.4 + TAU * i / 3.0;
                Cut::Flat {
                    way: [fmath::cos(turn), fmath::sin(turn), 0.0],
                    at: r * fmath::cos(half),
                }
            });
            let (body, volume, _) = cut_ball(Z, X, r, &flats);
            let file = written(&moved(&body, &away), "Ball").into_parts().0;
            (boundaries(&file.exchange)[0], file.text, volume)
        };
        let (mut shut, mut open) = (100.0 * zone, 1000.0 * zone);
        assert_eq!((file(shut).0, file(open).0), (0, 1), "at {far:?}");
        while open - shut > 1e-4 * zone {
            let middle = 0.5 * (shut + open);
            if file(middle).0 == 1 {
                open = middle;
            } else {
                shut = middle;
            }
        }
        for gap in [shut, open] {
            let (_, text, volume) = file(gap);
            comes_back(&text, volume, &format!("gaps of {gap} at {far:?}"));
            comes_back_coarse(&text, volume, &format!("gaps of {gap} at {far:?}"));
        }
    }
    let tilt = 0.3 + 1e-4 / r;
    let flat = Cut::Flat {
        way: [fmath::sin(tilt), 0.0, fmath::cos(tilt)],
        at: r * fmath::cos(0.3),
    };
    for cuts in [vec![flat], vec![flat, Cut::bore(X, 2.0)]] {
        let (body, volume, _) = cut_ball(Z, X, r, &cuts);
        let text = written(&body, "Ball").into_parts().0.text;
        comes_back_coarse(&text, volume, "a rim beside a pole");
    }
}

/// Three caps close round the pole and one on the seam, their rims so near each other above that
/// readers of different tolerances cut them into different pieces: whichever form a ball is
/// written in, each reader from the file's uncertainty to a hundred times it builds it.
#[test]
fn caps_close_round_a_pole_come_back_at_every_tolerance() {
    let r = 10.0;
    let mut without = 0;
    for theta in [
        0.412_387_014_979_784_47,
        0.412_421_539_001_230_3,
        0.42,
        0.45,
        0.6,
    ] {
        let mut cuts = vec![Cut::Flat {
            way: X,
            at: r * fmath::cos(0.1),
        }];
        cuts.extend([1.0, 3.0, 5.0].map(|i| {
            let (phi, out) = (PI * i / 3.0, fmath::sin(theta));
            Cut::Flat {
                way: [
                    out * fmath::cos(phi),
                    out * fmath::sin(phi),
                    fmath::cos(theta),
                ],
                at: r * fmath::cos(0.3),
            }
        }));
        let (body, volume, _) = cut_ball(Z, X, r, &cuts);
        let file = written(&body, "Ball").into_parts().0;
        without += boundaries(&file.exchange)[0];
        let what = format!("caps {theta} from the pole");
        comes_back(&file.text, volume, &what);
        comes_back_coarse(&file.text, volume, &what);
    }
    assert!(without > 0, "each is written with its seam");
}
