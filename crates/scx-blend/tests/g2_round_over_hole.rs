// Written for solidcorex. Apache-2.0.
//! A G2 round over a hole (row `PF5365`, Brett's `the_toilet` case, a SolidCraft user design):
//! a block `[0, 50] x [0, 50] x [0, 10]` with a through hole r 5 about the vertical axis at
//! `(10, 25)`, then its top edge at `x = 0` rounded r 10 with a G2 (curvature) section. The
//! round runs from its foot on the face `x = 0` at `z = 0` to its rail on the top at `x = 10`,
//! so the hole cuts it: the hole's top rim is two arcs on the top plane (`x >= 10`) and one
//! edge on the round, from the rail's point `(10, 20, 10)` to `(10, 30, 10)`, as the pin (one
//! edge, 16.040) and scx's circular round give.
//!
//! The smallest solid that shows the user design's failure, built here from plain values. The
//! G2 section meets the top plane to the third order at the rail, so the hole's top circle
//! stays within the tolerance of the round for millimetres off the rail, and its touch was read
//! where that run's search stopped (6e-3 and 7.6e-3 off the rail under Sample, 1e-3 under
//! Prove): the rim on the round was cut there, sliver edges beside the main one, and an equal
//! chamfer on the rim refused past 2.3. The touch is now placed on the side of the face's
//! extent its run reaches (`scx-surface`'s `nurbs_hits::side_touch`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use scx_blend::{BlendAsk, BlendOptions, Chamfer, Size, blend_with};
use scx_boolean::{BooleanOp, boolean};
use scx_brep::op::{Cx, NoTrace, PlainCx, Scratch, Settings, WarningKind};
use scx_brep::{Brep, Document, EdgeId, EdgeShape};
use scx_check::{Class, Scope};
use scx_make::{block, cylinder};
use scx_mass::{RelAccuracy, volume};
use scx_num::budget::{Budget, Stop};
use scx_num::cert::Proofs;
use scx_num::fmath::{atan2, cos, hypot, sin};
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_nurbs::Approach;
use scx_surface::blend::{Fullness, Section, SmoothOrder};

const G2: Section = Section::Smooth {
    order: SmoothOrder::G2,
    fullness: Fullness::EqualArea,
};

fn mm(x: f64) -> Length {
    Length::from_mm(x)
}

fn up(o: Point3) -> Frame {
    Frame::new(o, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0)).unwrap()
}

fn vol(b: &Brep) -> f64 {
    volume(
        b,
        RelAccuracy::new(1e-12).unwrap(),
        &mut Scratch::new(),
        &mut Budget::unlimited(),
        &Stop::new(),
    )
    .unwrap()
    .value
}

/// The edges every sample of which `on` holds for.
fn edges(body: &Brep, on: impl Fn(Point3) -> bool) -> Vec<EdgeId> {
    body.edges()
        .filter(|e| {
            let EdgeShape::Curve { curve, interval } = e.shape() else {
                return false;
            };
            (0..=4)
                .map(|k| interval.min() + (interval.max() - interval.min()) * f64::from(k) / 4.0)
                .all(|t| on(curve.point(t)))
        })
        .map(scx_brep::Edge::id)
        .collect()
}

/// On the hole's wall, above its bottom.
fn on_hole(q: Point3) -> bool {
    (((q.x - 10.0) * (q.x - 10.0) + (q.y - 25.0) * (q.y - 25.0)).sqrt() - 5.0).abs() < 1e-7
        && q.z > 1.0
}

/// The block with its hole, its top edge at `x = 0` rounded r 10 in `section`.
fn rounded(section: Section, proofs: Proofs) -> Brep {
    let doc = Document::default();
    let b = block(
        &up(Point3::ORIGIN),
        [mm(50.0), mm(50.0), mm(10.0)],
        &mut PlainCx::new().cx(&doc),
    )
    .unwrap()
    .body;
    let hole = cylinder(
        &up(Point3::new(10.0, 25.0, -1.0)),
        mm(5.0),
        mm(12.0),
        &mut PlainCx::new().cx(&doc),
    )
    .unwrap()
    .body;
    let settings = Settings::new().with_proofs(proofs);
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let holed = boolean(&b, &hole, BooleanOp::Subtract, &mut cx)
        .unwrap()
        .body;
    let top_edge = edges(&holed, |q| q.x.abs() < 1e-9 && (q.z - 10.0).abs() < 1e-9);
    assert_eq!(top_edge.len(), 1);
    blend_with(
        &holed,
        &[BlendAsk {
            edges: top_edge,
            size: Size::Radius(mm(10.0)),
            section,
        }],
        &BlendOptions::default(),
        &mut cx,
    )
    .unwrap()
    .done
    .body
}

/// The body's Full check is clean and its class a solid.
fn clean(body: &Brep) {
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let report = scx_check::check(body, &mut cx, Scope::Full).unwrap();
    assert_eq!(report.class, Class::Solid, "{report:?}");
    assert!(report.list.is_empty(), "{:?}", report.list);
}

/// The hole's rim on the G2 round is one edge from rail point to rail point, under both proofs
/// modes: the rim is three edges, the one off the top plane ending within rounding of
/// `(10, 20, 10)` and `(10, 30, 10)`, where the circle crosses the rail. The volume is the
/// pin's, 23152.050927 (row PF5365).
#[test]
fn a_holes_rim_on_a_g2_round_ends_on_the_rails_points() {
    for proofs in [Proofs::Prove, Proofs::Sample] {
        let body = rounded(G2, proofs);
        let rim = edges(&body, on_hole);
        assert_eq!(rim.len(), 3, "{proofs:?}");
        let on_round: Vec<[Point3; 2]> = rim
            .iter()
            .filter_map(|&e| {
                let EdgeShape::Curve { curve, interval } = body.edge(e)?.shape() else {
                    return None;
                };
                (curve.point(interval.mid()).x < 10.0 - 1e-3)
                    .then(|| [curve.point(interval.min()), curve.point(interval.max())])
            })
            .collect();
        assert_eq!(on_round.len(), 1, "{proofs:?}");
        let [a, b] = on_round[0];
        let (lo, hi) = if a.y < b.y { (a, b) } else { (b, a) };
        assert!(
            (lo - Point3::new(10.0, 20.0, 10.0)).length() < 1e-12,
            "{proofs:?} {lo:?}"
        );
        assert!(
            (hi - Point3::new(10.0, 30.0, 10.0)).length() < 1e-12,
            "{proofs:?} {hi:?}"
        );
        clean(&body);
        let v = vol(&body);
        // the round's net is within the resolution 1e-5 of its definition over its area
        // (under 800), so the volume within 8e-3; both modes read within 2e-5 of the pin's
        assert!((v - 23_152.050_927).abs() < 1e-4, "{proofs:?} {v}");
    }
}

/// The rim's equal chamfer after the G2 round builds as after the circular round (row PF5365:
/// it refused past 2.3 while the rim on the round was cut in three): Full clean, with only
/// sampled warnings, at 5 and 7. From 7.5 the chamfer's face creases (8: folds) at a knot, its
/// leg on the hole's wall kinked there, where the circular round's stays clean to 8.6: a
/// separate cause, its own row; it builds to 8.6 and refuses at 8.7 as the circular round's.
#[test]
fn a_g2_rounds_hole_rim_chamfers_as_the_circular_rounds() {
    let body = rounded(G2, Proofs::Prove);
    for d in [5.0, 7.0] {
        let rim = edges(&body, on_hole);
        assert_eq!(rim.len(), 3);
        let doc = Document::default();
        let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
        let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
        let done = blend_with(
            &body,
            &[BlendAsk {
                edges: rim,
                size: Size::Chamfer(Chamfer::Equal(mm(d))),
                section: Section::Chord,
            }],
            &BlendOptions::default(),
            &mut cx,
        )
        .unwrap_or_else(|e| panic!("{d}: {e:?}"))
        .done;
        assert!(
            done.report
                .warnings
                .iter()
                .all(|w| matches!(w.kind, WarningKind::Sampled { .. })),
            "{d}: {:?}",
            done.report.warnings
        );
        clean(&done.body);
    }
}

/// The G2 round's section as `z(x)` with `dz/dx`, read from the round's net (a translation
/// along `y`): the iso curve across it, solved for `x` by bisection on its parameter.
struct Profile(scx_nurbs::NurbsCurve<3>);

impl Profile {
    fn of(body: &Brep) -> Self {
        use scx_nurbs_surface::ParamAxis;
        let s = body
            .faces()
            .find_map(|f| match f.surface() {
                scx_surface::Surface::Nurbs(s) => Some(s.as_ref().clone()),
                scx_surface::Surface::Procedural(p) => Some(p.net().clone()),
                _ => None,
            })
            .unwrap();
        let dom = s.domain();
        let (um, vm) = (
            0.5 * (dom.x_min() + dom.x_max()),
            0.5 * (dom.y_min() + dom.y_max()),
        );
        let at = |u, v| s.point([u, v], [Approach::Above; 2]).unwrap();
        // the axis along y is the one whose ends differ in y
        let along_u = (at(dom.x_min(), vm)[1] - at(dom.x_max(), vm)[1]).abs() > 1.0;
        Self(if along_u {
            s.iso(ParamAxis::U, um).unwrap()
        } else {
            s.iso(ParamAxis::V, vm).unwrap()
        })
    }

    fn at(&self, x: f64) -> (f64, f64) {
        let d = self.0.domain();
        let xs = |t: f64| self.0.point(t, Approach::Above).unwrap()[0];
        let (mut lo, mut hi) = (d.min(), d.max());
        let up = xs(hi) > xs(lo);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if (xs(mid) < x) == up {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (p, [d1]) = self.0.jet::<1>(0.5 * (lo + hi), Approach::Above).unwrap();
        (p[2], d1[2] / d1[0])
    }

    /// The rim angle (degrees about the hole's axis) of the station whose normal plane holds
    /// `q`: the root of `(q - C(p)) . C'(p)` near `q`'s own angle, by bisection.
    fn station(&self, q: [f64; 3]) -> f64 {
        let phi = |p: f64| {
            let (s, c) = (sin(p), cos(p));
            let (z, dz) = self.at(10.0 + 5.0 * c);
            let cp = [10.0 + 5.0 * c, 25.0 + 5.0 * s, z];
            let t = [-5.0 * s, 5.0 * c, -5.0 * s * dz];
            (0..3).map(|i| (q[i] - cp[i]) * t[i]).sum::<f64>()
        };
        let p0 = atan2(q[1] - 25.0, q[0] - 10.0);
        let (mut lo, mut hi) = (p0 - 0.5, p0 + 0.5);
        let neg = phi(lo) < 0.0;
        assert!(neg != (phi(hi) < 0.0), "no station about {q:?}");
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if (phi(mid) < 0.0) == neg {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (0.5 * (lo + hi)).to_degrees()
    }
}

/// The equal chamfer `d` of the rim after the G2 round, its chord nets (degree 1 in `v`).
fn chamfer_nets(body: &Brep, d: f64) -> Vec<scx_nurbs_surface::NurbsSurface<3>> {
    use scx_nurbs_surface::ParamAxis;
    let rim = edges(body, on_hole);
    let doc = Document::default();
    let (settings, mut scratch, stop) = (Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let done = blend_with(
        body,
        &[BlendAsk {
            edges: rim,
            size: Size::Chamfer(Chamfer::Equal(mm(d))),
            section: Section::Chord,
        }],
        &BlendOptions::default(),
        &mut cx,
    )
    .unwrap()
    .done;
    done.body
        .faces()
        .filter_map(|f| match f.surface() {
            scx_surface::Surface::Nurbs(s) => Some(s.as_ref().clone()),
            scx_surface::Surface::Procedural(p) => Some(p.net().clone()),
            _ => None,
        })
        .filter(|s| s.degree(ParamAxis::V) == 1)
        .collect()
}

/// The chamfer's sheet folds past d 7.5 (row PF5490): its double curve, certified by
/// `scx_nurbs_surface::ruled::double_curve` on the D59 chord net (exactly ruled: degree 1 in
/// `v`, every weight 1), matches t2's seeds (review 1218w, from the supplied profile tables,
/// quoted to 1e-2 degrees and 1e-5 in the fraction): at d 8 the pinches (106.91°, 0.99952) and
/// (114.59°, 0.99108) and the triple point (104.76656°, 109.97083°, 119.07919°), fractions
/// (0.997746, 0.997690, 0.997498); at d 8.6 the triple point (101.30421°, 112.40507°,
/// 121.20250°). Angles are the rim's about the hole's axis, fractions from the top foot (0)
/// to the wall foot (1). The body is symmetric across the plane `y = 25`, so each pinch and
/// triple point also comes at the opposite angle.
#[test]
fn the_g2_rim_chamfers_double_curve_matches_the_seeds() {
    use scx_num::interval::Ivl;
    use scx_nurbs_surface::ParamAxis;
    use scx_nurbs_surface::ruled::{ArcEnd, Event, double_curve};
    let body = rounded(G2, Proofs::Prove);
    let profile = Profile::of(&body);
    let seeds = [
        (
            8.0,
            vec![(106.91, 0.99952), (114.59, 0.99108)],
            (
                [104.76656, 109.97083, 119.07919],
                Some([0.997746, 0.997690, 0.997498]),
            ),
        ),
        (8.6, vec![], ([101.30421, 112.40507, 121.20250], None)),
    ];
    for (d, pinch_seeds, triple_seed) in seeds {
        let mut pinches = Vec::new();
        let mut triples = Vec::new();
        // the joint (rail-meets) events over the distance's nets, each with its exit
        let mut joints = 0usize;
        let nets = chamfer_nets(&body, d);
        for s in nets {
            assert!(
                s.weights()
                    .is_none_or(|w| w.points().iter().all(|&x| x == 1.0))
            );
            let dc = double_curve(&s, &mut Budget::new(20_000_000), &Stop::new()).unwrap();
            assert!(dc.is_complete(), "{d}: {:?}", dc.unresolved);
            let dom = s.domain();
            let (v0, v1) = (dom.y_min(), dom.y_max());
            let (r0, r1) = (
                s.iso(ParamAxis::V, v0).unwrap(),
                s.iso(ParamAxis::V, v1).unwrap(),
            );
            let um = 0.5 * (dom.x_min() + dom.x_max());
            let q = r0.point(um, Approach::Above).unwrap();
            let wall_first = (hypot(q[0] - 10.0, q[1] - 25.0) - 5.0).abs() < 1e-6;
            let top = if wall_first { &r1 } else { &r0 };
            let angle = |u: f64| profile.station(top.point(u, Approach::Above).unwrap());
            let frac = |l: f64| if wall_first { 1.0 - l } else { l };
            println!(
                "d {d}: {} arcs, {} events, {} triples",
                dc.arcs.len(),
                dc.events.len(),
                dc.triples.len()
            );
            for e in &dc.events {
                match e {
                    Event::Pinch { u, l, .. } => {
                        println!("  pinch {:.5} l {:.6}", angle(u.mid()), frac(l.mid()));
                        pinches.push((angle(u.mid()), frac(l.mid())));
                    }
                    Event::RailMeets { at, meets } => println!(
                        "  rail meets {:.5} {:.5} {:?}",
                        angle(at.u.mid()),
                        angle(at.w.mid()),
                        meets.iter().map(|m| m.bound).collect::<Vec<_>>()
                    ),
                    Event::StationEnd { at } => {
                        println!(
                            "  station end {:.5} {:.5}",
                            angle(at.u.mid()),
                            angle(at.w.mid())
                        );
                    }
                }
            }
            // each joint event ends one arc, holds two distinct bounds with their meets
            // strictly inside its box, and has one physical exit on the finite sheet
            let mut used = vec![0usize; dc.events.len()];
            for arc in &dc.arcs {
                for end in arc.ends.iter().flatten() {
                    if let ArcEnd::Event(i) = end {
                        used[*i] += 1;
                    }
                }
            }
            for (i, e) in dc.events.iter().enumerate() {
                let Event::RailMeets { at, meets } = e else {
                    continue;
                };
                assert_eq!(used[i], 1, "{d}: event {i} {e:?}");
                assert_eq!(meets.len(), 2, "{d}: {e:?}");
                assert_ne!(meets[0].bound, meets[1].bound, "{d}: {e:?}");
                for m in meets {
                    let strict = |a: Ivl, b: Ivl| b.lo < a.lo && a.hi < b.hi;
                    assert!(strict(m.at.u, at.u) && strict(m.at.w, at.w), "{d}: {e:?}");
                }
                let exit = e
                    .exit()
                    .unwrap_or_else(|| panic!("{d}: no certified exit {e:?}"));
                joints += 1;
                // row PF5619 controls: the exit does not hang on the order of the hits (the
                // same meet with the hits reversed), and a hit whose other fraction straddles
                // a bound is no certified exit (the event stays boxed)
                let mut reversed = meets.clone();
                reversed.reverse();
                let flipped = Event::RailMeets {
                    at: *at,
                    meets: reversed,
                };
                assert_eq!(flipped.exit(), Some(exit), "{d}: {e:?}");
                for straddle in [Ivl::new(-0.5, 0.5), Ivl::new(0.5, 1.5)] {
                    let mut meets = meets.clone();
                    for m in &mut meets {
                        if *m == *exit {
                            m.fraction = straddle;
                        }
                    }
                    let straddling = Event::RailMeets { at: *at, meets };
                    assert_eq!(straddling.exit(), None, "{d}: {straddle:?} {e:?}");
                }
            }
            for t in &dc.triples {
                let mut a: Vec<(f64, f64)> =
                    t.u.iter()
                        .zip(&t.l)
                        .map(|(u, l)| (angle(u.mid()), frac(l.mid())))
                        .collect();
                a.sort_by(|x, y| x.0.total_cmp(&y.0));
                println!("  triple {a:?} normals {:?}", t.normals);
                triples.push(a);
            }
        }
        // the body is symmetric about the plane through the hole's axis across the round,
        // so every event comes twice, at angles of opposite sign
        for (p, l) in pinch_seeds {
            for side in [-1.0, 1.0] {
                assert!(
                    pinches
                        .iter()
                        .any(|(q, m)| (q - side * p).abs() < 0.05 && (m - l).abs() < 1e-3),
                    "{d}: pinch ({}, {l}) not in {pinches:?}",
                    side * p
                );
            }
        }
        // row PF5619: the joint checks above ran, four times (two on each symmetric half)
        assert_eq!(joints, 4, "{d}: joint events");
        assert_eq!(triples.len(), 2, "{d}: {triples:?}");
        // one triple on each signed half of the symmetric body
        for side in [-1.0, 1.0] {
            assert_eq!(
                triples
                    .iter()
                    .filter(|t| t.iter().all(|(a, _)| a * side > 0.0))
                    .count(),
                1,
                "{d}: {triples:?}"
            );
        }
        for t in &triples {
            let mut t: Vec<(f64, f64)> = t.iter().map(|(a, l)| (a.abs(), *l)).collect();
            t.sort_by(|x, y| x.0.total_cmp(&y.0));
            for (q, p) in t.iter().zip(triple_seed.0) {
                assert!((q.0 - p).abs() < 0.05, "{d}: {t:?} vs {triple_seed:?}");
            }
            for (q, l) in t.iter().zip(triple_seed.1.into_iter().flatten()) {
                assert!((q.1 - l).abs() < 1e-5, "{d}: {t:?} vs {triple_seed:?}");
            }
        }
    }
}
