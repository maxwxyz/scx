// Written for solidcorex. Apache-2.0.
//! Inradius, regions apart, and areas and centres far from the origin (PF5068, research 107
//! slice S1): SolidCraft's `cad_geom::profile` tests at 22d4cd3e4c, as geometry checks on the
//! checked regions.

use core::f64::consts::PI;

use scx_num::cert::{Basis, Owed};
use scx_num::units::{Length, Resolution};
use scx_num::vector2d::{Point2, Vec2};
use scx_planar::{Loop2, Region, Region2, Seg2, Segment, Sense, regions_apart};

fn res() -> Resolution {
    Resolution::new(Length::from_mm(1e-6)).unwrap_or(Resolution::DEFAULT)
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn square(x: f64, y: f64, size: f64) -> Loop2 {
    Loop2::polygon(&[
        p(x, y),
        p(x + size, y),
        p(x + size, y + size),
        p(x, y + size),
    ])
}

fn region(outer: Loop2, holes: Vec<Loop2>) -> Region {
    Region::from_loose(&Region2::new(outer, holes), res())
        .unwrap_or_else(|e| unreachable!("a valid region: {e}"))
}

fn solid(l: Loop2) -> Region {
    region(l, Vec::new())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3 * b.max(1.0)
}

/// The pin's `inradius_of_rectangles_circles_and_rings`: a 10 by 4 rectangle 2, a disc its
/// radius, a ring 10 to 6 its half width 2 and its hole alone 6; each answer sampled.
#[test]
fn inradius_of_rectangles_circles_and_rings() {
    let rect = solid(Loop2::polygon(&[
        p(0.0, 0.0),
        p(10.0, 0.0),
        p(10.0, 4.0),
        p(0.0, 4.0),
    ]));
    let r = rect.inradius(1e-3).expect("an inradius");
    assert!(close(r.radius, 2.0), "{}", r.radius);
    assert_eq!(
        r.basis,
        Basis::Sampled {
            owed: Owed::InradiusGrid
        }
    );
    let l = rect.outer().inradius(1e-3).expect("an inradius");
    assert!(close(l.radius, 2.0), "{}", l.radius);
    let disc = solid(Loop2::circle(p(3.0, -2.0), 5.0));
    let r = disc.inradius(1e-4).expect("an inradius").radius;
    assert!(close(r, 5.0), "{r}");
    let ring = region(
        Loop2::circle(Point2::ORIGIN, 10.0),
        vec![Loop2::circle(Point2::ORIGIN, 6.0).reversed()],
    );
    let r = ring.inradius(1e-4).expect("an inradius").radius;
    assert!(close(r, 2.0), "{r}");
    let hole = ring
        .holes()
        .first()
        .expect("a hole")
        .inradius(1e-4)
        .expect("an inradius");
    assert!(close(hole.radius, 6.0), "{}", hole.radius);
    assert!(rect.inradius(0.0).is_none());
}

/// The pin's `regions_are_apart_only_when_nothing_meets_or_holds_another`, whole.
#[test]
fn regions_are_apart_only_when_nothing_meets_or_holds_another() {
    let gap = 1e-3;
    let sq = |x, y, s| solid(square(x, y, s));
    assert!(regions_apart(&[sq(0.0, 0.0, 5.0), sq(6.0, 0.0, 5.0)], gap));
    // Touching along a side, or at a corner, or closer than the gap: not apart.
    assert!(!regions_apart(&[sq(0.0, 0.0, 5.0), sq(5.0, 0.0, 5.0)], gap));
    assert!(!regions_apart(&[sq(0.0, 0.0, 5.0), sq(5.0, 5.0, 5.0)], gap));
    assert!(!regions_apart(
        &[sq(0.0, 0.0, 5.0), sq(5.0005, 0.0, 5.0)],
        gap
    ));
    // Overlapping, or one inside another: not apart.
    assert!(!regions_apart(&[sq(0.0, 0.0, 5.0), sq(3.0, 3.0, 5.0)], gap));
    assert!(!regions_apart(
        &[sq(0.0, 0.0, 10.0), sq(2.0, 2.0, 2.0)],
        gap
    ));
    // Inside another's hole, clear of its edge: apart (a letter in the middle of an O).
    let ring = || {
        region(
            square(0.0, 0.0, 10.0),
            vec![square(2.0, 2.0, 6.0).reversed()],
        )
    };
    assert!(regions_apart(&[ring(), sq(4.0, 4.0, 2.0)], gap));
    // Filling the hole: its edge is the hole's.
    assert!(!regions_apart(&[ring(), sq(2.0, 2.0, 6.0)], gap));
    // Curved boundaries: two circles a little apart, then touching.
    let disc = |x| solid(Loop2::circle(p(x, 0.0), 1.0));
    assert!(regions_apart(&[disc(0.0), disc(2.01)], gap));
    assert!(!regions_apart(&[disc(0.0), disc(2.0)], gap));
    // Nothing to compare, and nonsense gaps.
    assert!(regions_apart(&[], gap) && regions_apart(&[sq(0.0, 0.0, 1.0)], gap));
    assert!(!regions_apart(
        &[sq(0.0, 0.0, 1.0), sq(5.0, 0.0, 1.0)],
        f64::NAN
    ));
}

/// The margin is how far each polyline is proved to stray, at least the pin's quarter gap.
/// Two discs of radius 1 000 at a gap of 1e-9 stray up to their floor, 1e-3 each: 1 apart they
/// are apart, 0.0015 apart they are not proved apart (the pin's 5e-10 margin says apart:
/// docs PF5068 decision). A cubic arch past the 4096-step cap at a quarter of a 1e-6 gap is
/// bounded at the capped count and is apart from a square 10 away.
#[test]
fn regions_apart_take_the_polylines_proved_margin() {
    let disc = |x| solid(Loop2::circle(p(x, 0.0), 1000.0));
    assert!(regions_apart(&[disc(0.0), disc(2001.0)], 1e-9));
    assert!(!regions_apart(&[disc(0.0), disc(2000.0015)], 1e-9));
    let arch = solid(Loop2 {
        segs: vec![
            Seg2::Cubic {
                p0: p(0.0, 0.0),
                p1: p(2.0, 20.0),
                p2: p(8.0, 20.0),
                p3: p(10.0, 0.0),
            },
            Seg2::Line {
                a: p(10.0, 0.0),
                b: p(0.0, 0.0),
            },
        ],
    });
    assert!(regions_apart(&[arch, solid(square(20.0, 0.0, 5.0))], 1e-6));
}

/// The pin's `areas_and_centres_far_from_the_origin` (#29898): a profile far from the origin
/// has the area and centre it has at the origin.
#[test]
fn areas_and_centres_far_from_the_origin() {
    for far in [0.0, 1e3, 1e5, 1e7] {
        let o = p(far, 0.7 * far);
        let outer = solid(square(o.x, o.y, 10.0));
        let plate = region(
            square(o.x, o.y, 10.0),
            vec![square(o.x + 2.0, o.y + 2.0, 2.0).reversed()],
        );
        let ring = solid(Loop2::circle(o + Vec2::new(5.0, 5.0), 5.0));
        let tiny = solid(square(o.x, o.y, 0.01));
        assert!(
            (outer.area() - 100.0).abs() < 1e-6,
            "{far}: {}",
            outer.area()
        );
        assert!((tiny.area() - 1e-4).abs() < 1e-8, "{far}: {}", tiny.area());
        assert!(
            (ring.area() - 25.0 * PI).abs() < 1e-6,
            "{far}: {}",
            ring.area()
        );
        assert!(
            (plate.area() - 96.0).abs() < 1e-6,
            "{far}: {}",
            plate.area()
        );
        let at = |r: &Region| r.centroid().expect("a centre") - o;
        assert!((at(&outer) - Vec2::new(5.0, 5.0)).length() < 1e-6, "{far}");
        assert!((at(&ring) - Vec2::new(5.0, 5.0)).length() < 1e-6, "{far}");
        // (100 * 5 - 4 * 3) / 96 on each axis.
        let want = 488.0 / 96.0;
        assert!(
            (at(&plate) - Vec2::new(want, want)).length() < 1e-6,
            "{far}"
        );
    }
}

/// t2 1218zzDF (1): an ellipse arc's stored end off its ellipse. The ellipse `x^2 + 4 y^2 = 1`
/// in two halves, one end `B` at `-1 + 4e-7` (within the 1e-6 resolution of the ellipse's
/// `-1`), against a unit square whose right side is at `-1 + 1e-7`: the ellipse passes
/// through `(-1 + 8e-8, 1e-4)`, inside the square, so they overlap. The polyline keeps the
/// stored end and its least `x` is `-0.99999970...`; the stray counts how far the end lies
/// from the ellipse, so they are not apart. A millimetre clear they are.
#[test]
fn an_end_off_its_ellipse_counts_in_the_stray() {
    let (a, b) = (p(1.0, 0.0), p(-1.0 + 4e-7, 0.0));
    let half = |s, e| {
        Segment::ellipse(
            p(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            0.5,
            [s, e],
            Sense::Forward,
        )
    };
    let ellipse = Region::new(vec![half(a, b), half(b, a)], Vec::new(), res())
        .unwrap_or_else(|e| unreachable!("a valid region: {e}"));
    let near = solid(square(-2.0 + 1e-7, -0.5, 1.0));
    assert!(!regions_apart(&[ellipse.clone(), near.clone()], 1e-9));
    assert!(!regions_apart(&[near, ellipse.clone()], 1e-9));
    assert!(regions_apart(
        &[ellipse, solid(square(-2.001, -0.5, 1.0))],
        1e-9
    ));
}

/// The same for an arc whose ends lie at unequal radii (0.01 and 0.01 + 8e-7, within the
/// resolution): its circle is known only between them, so a square 6e-7 above the smaller
/// radius may meet it and is not apart; 1e-3 above, it is.
#[test]
fn an_arc_with_ends_at_unequal_radii_counts_both() {
    let (a, b) = (p(0.01, 0.0), p(-0.01 - 8e-7, 0.0));
    let half_disc = Region::new(
        vec![
            Segment::arc(p(0.0, 0.0), a, b, Sense::Forward),
            Segment::line(b, a),
        ],
        Vec::new(),
        res(),
    )
    .unwrap_or_else(|e| unreachable!("a valid region: {e}"));
    let lid = |y| solid(square(-0.02, y, 0.04));
    assert!(!regions_apart(&[half_disc.clone(), lid(0.010_000_6)], 1e-9));
    assert!(regions_apart(&[half_disc, lid(0.011)], 1e-9));
}

/// t2 1218zzDF (2): a triangle `2^23` across and a unit square whose lower right corner,
/// `(2^-32, 2^-32 + 2^-34)`, is `2^-34 / sqrt 2` from the triangle's diagonal, less than the
/// gap `2^-33`. The point's projection onto the diagonal loses those coordinates in floats;
/// the distance is bounded below in intervals and, not resolved, counts as meeting, in both
/// orders. The same shapes with the triangle 8 across are decided alike.
#[test]
fn a_corner_nearer_a_long_edge_than_the_gap_is_not_apart() {
    let x = 1.0 / 4_294_967_296.0; // 2^-32
    let y = x + 1.0 / 17_179_869_184.0; // 2^-34
    let gap = 1.0 / 8_589_934_592.0; // 2^-33
    let tri = |h: f64| solid(Loop2::polygon(&[p(-h, -h), p(h, -h), p(h, h)]));
    let corner = || solid(square(x - 1.0, y, 1.0));
    for h in [4_194_304.0, 4.0] {
        assert!(!regions_apart(&[tri(h), corner()], gap), "{h}");
        assert!(!regions_apart(&[corner(), tri(h)], gap), "{h}");
    }
    // Clear of the diagonal by a thousand gaps: apart.
    let clear = solid(square(
        x - 1.0,
        x + 1e3 * gap * core::f64::consts::SQRT_2,
        1.0,
    ));
    assert!(regions_apart(&[tri(4.0), clear], gap));
}
