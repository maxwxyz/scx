# scx-blend: a curvature-continuous round of varying radius is refused when it is asked as a rolling ball

Tested at 49cd73da8c (main).

## What happens

A round with `Section::Smooth { order: G2, .. }` and a varying `EdgeLaw` is refused when the law's round is `LawRound::RollingBall`:

> a varying law's rolling-ball round (the envelope of the balls) takes a circle or chord section, but where it is the cone of a linear radius law between two planes

The kind is `Unsupported`. The same ask with `LawRound::CrossSection` builds.

I found this on the edge where two cylinders cross. It has nothing to do with cylinders: the edge of a block is refused in the same way.

This is a named limit, not a wrong body. The module comment of `crates/scx-surface/src/blend/law.rs` says so too.

## Measured

15 rounds on the edge where two cylinders cross: tees, bores, a tee that leans by 30 degrees, a tee with its axis moved aside, and halves of a tee and a bore, whose edge is open. Large radius 10 or 20, small radius 3 to 8. The radius of the round goes from one value to another and is level at both ends. On a closed edge it goes there and back. The constant rounds have the first value.

| Section | Radius | `LawRound` | Built | Refused |
|---|---|---|---|---|
| circle | constant | | 15 | 0 |
| circle | varying | `RollingBall` | 10 | 5 |
| circle | varying | `CrossSection` | 13 | 2 |
| G2 | constant | | 15 | 0 |
| G2 | varying | `RollingBall` | **0** | **15** |
| G2 | varying | `CrossSection` | 13 | 2 |

All 15 refusals in the G2 row with `RollingBall` are the one above.

Each case, for the varying radius:

| Case | Radii of the cylinders | Radius of the round | Circle, `RollingBall` | G2, `RollingBall` | G2, `CrossSection` |
|---|---|---|---|---|---|
| tee | 10, 5 | 1 to 2 | built | refused | built |
| tee | 10, 5 | 0.5 to 0.8 | built | refused | built |
| tee | 20, 6 | 1 to 3 | built | refused | built |
| tee | 10, 8 | 0.5 to 1 | built | refused | built |
| bore | 10, 5 | 0.5 to 1 | built | refused | built, check open |
| bore | 20, 6 | 1 to 2 | built | refused | built, check open |
| bore | 10, 3 | 0.3 to 0.6 | built | refused | built |
| leaning tee | 10, 5 | 0.5 to 1 | `FoldUndecided` | refused | built |
| leaning tee | 20, 6 | 1 to 2 | built | refused | built |
| tee aside | 10, 5 | 0.5 to 1 | `FoldUndecided` | refused | built |
| tee aside | 20, 6 | 1 to 2 | `FoldUndecided` | refused | built |
| half tee | 10, 5 | 1 to 2 | built | refused | built |
| half tee | 20, 6 | 1 to 3 | `OverflowsSideEdge` | refused | `OverflowsSideEdge` |
| half bore | 10, 5 | 0.5 to 1 | built | refused | built, check open |
| half bore | 20, 6 | 1 to 2 | `RunOut` | refused | `RunOut` |
| edge of a block | | 1 to 2 | built | refused | built |
| boss on a plate | 10 | 1 to 2 | built | refused | built |

The last two rows are for comparison and are not among the 15.

- In the second table "built" means that `scx_check::check` with `Scope::Full` has no findings and nothing undecided. "Check open" means no findings, but one or two questions undecided.
- Of the 15 constant G2 rounds the check is clean for 9 and leaves one question undecided for 4. For the 2 leaning tees I stopped it after 400 s. All constant circle rounds are clean.
- I measured the rails of four of the G2 rounds with `CrossSection` (tee and half tee 10, 5, half bore 10, 5 and the block). `scx_bodyq::continuity` proves G2 on each of them with a curvature tolerance of 1e-4 per mm. The largest curvature jump is 9.4e-6 per mm. With a circle section it is 1 to 2 per mm.
- The circle section with a varying `CrossSection` law is refused in two cases only, the ones with `OverflowsSideEdge` and `RunOut`. These two and `FoldUndecided` are questions of their own, and I did not look for their causes. One of them looks wrong to me: the half tee 20, 6 builds with a constant radius of 1 and of 3, but is refused from 1 to 1.1 with "a radius below 9.9999e-1 mm fits" (circle, `RollingBall`).

## Where

`crates/scx-surface/src/blend.rs:814` to `823`, in `Blend::new`: a varying law with `LawRound::RollingBall` is refused with `BlendError::RollingBallLaw` for every section that is not `Section::Circle` or `Section::Chord`, unless it is the exact cone.

`crates/scx-blend/tests/law.rs:458` to `462` holds the same refusal for a conic section.

## What a caller can do today

Ask with `LawRound::CrossSection`. The rails are the same curves. Between them the round is a different surface.

## Not tested

- Which surface the G2 round of a rolling ball should be. For a circle section it is the envelope of the balls. A G2 section is not a part of the ball, so this needs a definition first.
- Orders other than G2, other values of `Fullness`, laws of a chord width.
- Other commits than the one above.

## The smallest example

Save it as `crates/scx-blend/examples/g2_law.rs` and run `cargo run --release -p scx-blend --example g2_law`.

```rust
use std::sync::Arc;
use scx_blend::{BlendAsk, BlendOptions, EdgeLaw, Size, blend_with};
use scx_brep::Document;
use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_num::budget::Stop;
use scx_num::frame::Frame;
use scx_num::units::Length;
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::blend::{Fullness, LawRound, Measure, Section, SmoothOrder};
fn main() {
    let (doc, settings, mut scratch, stop) = (Document::default(), Settings::new(), Scratch::new(), Stop::new());
    let mut cx = Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace);
    let mm = Length::from_mm;
    let frame = Frame::new(Point3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let body = scx_make::block(&frame, [mm(20.0); 3], &mut cx).unwrap().body;
    let edge = body.edges().next().unwrap();
    let (id, from) = (edge.id(), edge.ends()[0]);
    let g2 = Section::Smooth { order: SmoothOrder::G2, fullness: Fullness::EqualArea };
    for round in [LawRound::RollingBall, LawRound::CrossSection] {
        // the radius runs from 1 to 2 mm, level at both ends
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let law = EdgeLaw::bspline(Measure::Radius, round, 3, &knots, &[1.0, 1.0, 2.0, 2.0].map(mm), from).unwrap();
        let ask = BlendAsk { edges: vec![id], size: Size::Law(Arc::new(law)), section: g2 };
        match blend_with(&body, &[ask], &BlendOptions::default(), &mut cx) {
            Ok(_) => println!("{round:?}: built"),
            Err(e) => println!("{round:?}: {:?}: {e}", e.kind()),
        }
    }
}
```

It prints:

```text
RollingBall: Unsupported: a chain of ask 0: a varying law's rolling-ball round (the envelope of the balls) takes a circle or chord section, but where it is the cone of a linear radius law between two planes
CrossSection: built
```

🤖 Generated with [Claude Code](https://claude.com/claude-code)
