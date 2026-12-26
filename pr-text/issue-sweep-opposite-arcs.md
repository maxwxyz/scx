# scx-make: a sweep along two arcs of opposite bend with a small corner takes minutes and is then refused

## Problem

Two circular arcs that bend opposite ways and meet at a small corner, 0.01 rad for example, are an
ordinary path for `Path::new`, and the disc is far from the axis of either arc. `scx_make::sweep` works
on it for up to eight minutes and then refuses it as `corner_join`. At a corner of 0.1 rad the same
path is built in 7 s. With a line in place of the first arc it is built in under a second at 0.001 rad.

Corners of 1e-3 rad and less come from rounded numbers in files.

## Smallest example

A disc of radius 2, an arc of radius 8 and one of radius 10, each 1 rad long:

```rust
use scx_brep::Document;
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_make::{Path, PathFrame, Piece, Shape, sweep};
use scx_num::budget::Stop;
use scx_num::fmath::{cos, sin};
use scx_num::frame::{Frame, Sense};
use scx_num::vector2d::{Point2, UnitVec2};
use scx_num::vector3d::{Point3, Vec3};
use scx_planar::{Region, Segment};

#[test]
fn two_arcs_of_opposite_bend_at_a_small_corner() {
    let corner = 1e-2;
    let axis = |z| Vec3::new(0.0, 0.0, z).normalized().unwrap();
    // Round (0, -8) to the origin, there turned by `corner`, and on round the other side.
    let pieces = [
        Piece::Arc {
            centre: Point3::new(0.0, -8.0, 0.0),
            axis: axis(1.0),
            start: Point3::new(8.0 * sin(1.0), -8.0 + 8.0 * cos(1.0), 0.0),
            angle: 1.0,
        },
        Piece::Arc {
            centre: Point3::new(10.0 * sin(corner), 10.0 * cos(corner), 0.0),
            axis: axis(-1.0),
            start: Point3::ORIGIN,
            angle: 1.0,
        },
    ];
    let (doc, settings, stop) = (Document::default(), Settings::new(), Stop::new());
    let mut scratch = Scratch::default();
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let res = doc.resolution();
    let path = Path::new(&pieces, res).unwrap();
    let circle = Segment::Circle {
        centre: Point2::new(0.0, 0.0),
        radius: 2.0,
        seam: UnitVec2::X,
        sense: Sense::Forward,
    };
    let disc = Region::new(vec![circle], vec![], res).unwrap();
    let along = pieces[0].tangents().unwrap().0.as_vec();
    let start = Point3::new(8.0 * sin(1.0), -8.0 + 8.0 * cos(1.0), 0.0);
    let plane = Frame::new(start, along, Vec3::new(0.0, 0.0, 1.0)).unwrap();
    let frame = PathFrame::Shaped(Shape::PLAIN);
    let made = sweep(&disc, &plane, &path, &frame, &mut cx);
    assert!(made.is_ok(), "{}", made.unwrap_err());
}
```

It fails after 50 s with

```text
the runs of a sweep through a corner next to an arc piece were not cut and united: operand 0 f0
(torus) and operand 1 f5 (torus) were not intersected: a region of size 0.000009035781447064729 at
(0.0005146756459464275, 0.00017127127429583666, 1.999999992664665) is neither proved apart nor
loop-free
```

## Measured

On main `ab25196efe`, dev profile (optimised), one core of a cloud machine, no more than three such runs
at a time. A positive corner turns the way of the second arc, a negative one the way of the first.

| Corner (rad) | Section | Result | Time |
| --- | --- | --- | --- |
| 0.5 | disc r 2 | built | 1.8 s |
| 0.1 | disc r 2 | built | 6.7 s |
| 1e-2 | disc r 2 | `corner_join` | 50 s |
| 1e-3 | disc r 2 | `corner_join` | 92 s |
| 1e-4 | disc r 2 | `corner_join` | 479 s |
| 1e-5 | disc r 2 | built | 2.2 s |
| 5e-6 | disc r 2 | `corner_join` | 414 s |
| 1e-6 | disc r 2 | built | 5 ms |
| -1e-2 | disc r 2 | `corner_join` | 81 s |
| -1e-3 | disc r 2 | `corner_join` | 15 s |
| 1e-3 | disc r 2, both arcs R 10 | `corner_join` | 64 s |
| 1e-5 | ring r 2, hole r 1 | `corner_join` | 112 s |
| 1e-3 | disc r 2, line of 8 in place of the first arc | built | 0.44 s |
| 1e-3 | disc r 2, budget of 1,000,000 | `corner_join`, the budget ran out | 18 s |
| 1e-3 | disc r 2, stop flag set after 5 s | `stopped` | 5.0 s |

The bodies that were built had no finding in the import check and none in the full check, which left up
to two pairs undecided. The call can be stopped, and it ends by itself. The default budget has no limit,
so a caller that sets neither waits.

## Where the time goes

Stacks taken from two running calls (5e-6 with the disc, 1e-5 with the ring) were in the same place:

- `crates/scx-make/src/sweep/cornered.rs:3824`, `unite` (`:4179`): the two runs, cut at the mitre, are
  united by `scx_boolean::boolean_with`.
- `scx_boolean::faceface::pairs` asks for the intersection of the two tori.
- `crates/scx-ssi/src/general/loops.rs:1836`, `Survey::race`: it halves the pair and solves for critical
  points in turns, down to the resolution. `SURVEY_WORK` (`:2594`, 2^24 units) is what bounds it.

The places in the messages all lie within 0.006 mm of the mitre plane, at the radius of the disc or its
hole from the joint, so where both walls end. The walls meet there at no more than the angle of the
corner. That this near tangency is the cause is a reading of the messages, not proved.

## Expected

The united body, as with a line beside the arc, or a refusal within the time that larger corners take.

## Not affected

The import of `SWEPT_DISK_SOLID` (#730) does not come here: it straightens such a joint within the
file's uncertainty or refuses it by name.
