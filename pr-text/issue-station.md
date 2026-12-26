# scx-surface: a blend station stops Newton one step early and is 3e-3 mm off

Tested at 87c6d7d799. `crates/scx-surface` and `crates/scx-algo` are there as in 6aadfdadfe.

## What happens

`Blend::station_in` can return feet and a centre about 3e-3 mm off the exact ones, although the exact ones are found two Newton steps later. It happens where the rails that Newton starts from are a little off, here by 1/400 of a turn about a cone.

**The answer is not wrong, it is needlessly coarse.** `Station::bound` says how far off it is (3.109e-3 mm), and `Station::proved` holds the exact parameters. But the station's own `uv` lies outside its `proved` box, and what is built on the station inherits the error. A net through such stations cannot be certified: in the case where I found this, 1915 of 2567 spans stayed `Unproven` (`Undecided::Floor`) and `BlendNet::bound` was `None`.

## Smallest example

Two cones of radius 10 at z = 0, axes 40 apart, that lose 0.1 and 0.5 of radius per height. A ball of 50 touches both with its centre at z = 0. The rails start at the exact heights. Their `u` is the angle about the axis divided by a turn, where the cone's `u` is the parameter of its rational arcs, so it is 2.1e-3 and 2.3e-3 turns off.

| Rails at | | Expected | Measured |
|---|---|---|---|
| the exact `u` | feet off | below 1e-9 mm | 3.972e-15 and 8.702e-15 mm |
| | `bound` | below 1e-9 mm | 1.822e-11 mm |
| angle / turn | feet off | below 1e-9 mm | **2.767e-3 and 3.081e-3 mm** |
| | `bound` | below 1e-9 mm | **3.109e-3 mm** |
| | `v` on side 0 | -4.975185951 | -4.972446668, with `proved` = [-4.975197800, -4.975174113] |

The exact feet come from the closed form: the centre is where two circles about the axes meet, and a foot lies one radius along the cone's normal.

The start is not especially bad. Of 9164 pairs of cones with round numbers and rails set in this way, 273 gave feet more than 1e-9 mm off.

## Where

`crates/scx-surface/src/blend/station.rs:2582`, in `proved_from`: `root_near(blend, t, start, (c, d), Settle::Step, work)`.

`Settle::Step` stops where a step is not shorter than the one before (`crates/scx-algo/src/krawczyk.rs`, `newton_back`: `size >= last`). The steps here, as the largest component, with the largest component of the residual before each:

| Step | Length | Residual |
|---|---|---|
| 1 | 2.7393e-3 | 1.6370e0 |
| 2 | 2.7393e-3 | 1.7165e-3 |
| 3 | 5.6515e-9 | 2.5270e-8 |
| 4 | 1.2357e-14 | 2.3093e-14 |

The start has the heights right and the angles wrong. The first step corrects the angles and moves the heights off by 2.7393e-3, an error of second order. The second step moves them back by the same length. The rule sees a step that is not shorter and returns the point before it, with 1.7e-3 of residual left. The unknowns have different units (turns and mm), so the first step of the angles, about 2e-3 turns or 0.8 mm at the distance of the centre, does not show in the length.

The doc comment of `Settle::Step` names this weakness for a second step that is longer than the first.

## What helps

With `Settle::Residual` on that line the same example takes steps 3 and 4 and ends at 9.730e-15 and 8.702e-15 mm, with a `bound` of 1.808e-11 mm. I tried only this example. I did not run any tests with it and did not measure what the extra steps cost. `feet_until` is called with `Settle::Step` too (lines 2372 and 2383). I did not test those.

#667 is not affected: it now gives rails at the exact `u`.

## The example as a program

Save it as `crates/scx-surface/examples/station.rs` and run `cargo run -p scx-surface --example station`.

```rust
//! A station whose Newton iteration stops one step early.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use scx_curve::{Curve, Curve2, Line, Line2};
use scx_num::frame::{Frame, Sense};
use scx_num::units::Length;
use scx_num::vector2d::{Point2, Vec2};
use scx_num::vector3d::{Point3, Vec3};
use scx_surface::blend::{Blend, Section, Side, Size, StationCache, Support};
use scx_surface::{Cone, Surface};

fn main() {
    // two cones of radius 10 at z = 0, axes 40 apart, that lose 0.1 and 0.5 per height, and a
    // ball of 50 that touches both with its centre at z = 0
    let (apart, ball, fall) = (40.0_f64, 50.0_f64, [0.1_f64, 0.5]);
    let secant = fall.map(|t| (1.0 + t * t).sqrt());
    let [a, b] = secant.map(|s| 10.0 + ball * s); // the centre's distances from the axes
    let x = (apart * apart + a * a - b * b) / (2.0 * apart);
    let y = (a * a - x * x).sqrt();
    // the way the centre goes there
    let dx = (-fall[0] * a + fall[1] * b) / apart;
    let dy = (-fall[0] * a - x * dx) / y;
    let spine = Line::new(Point3::new(x, y, 0.0), Vec3::new(dx, dy, 1.0)).unwrap();

    let sides = [(0.0, a, 0), (apart, b, 1)];
    let height = [0, 1].map(|i| -ball * fall[i] / secant[i]);
    let feet = sides.map(|(axis, reach, i)| {
        let k = ball / secant[i] / reach;
        Point3::new(x + k * (axis - x), y - k * y, height[i])
    });
    for (what, exact) in [("the exact parameters", true), ("angle / turn", false)] {
        let supports = sides.map(|(axis, _, i)| {
            let up = Vec3::new(0.0, 0.0, 1.0);
            let frame = Frame::new(Point3::new(axis, 0.0, 0.0), up, Vec3::new(1.0, 0.0, 0.0));
            let radius = Length::from_mm(10.0);
            let cone = Cone::new(frame.unwrap(), radius, -fall[i].atan(), Sense::Forward).unwrap();
            let u = if exact {
                Cone::arcs().of_direction(x - axis, y)
            } else {
                y.atan2(x - axis) / core::f64::consts::TAU
            };
            let rail = Line2::new(Point2::new(u, height[i]), Vec2::new(0.0, 1.0)).unwrap();
            println!("  side {i} starts at u = {u:.9}, v = {:.9}", height[i]);
            Support::new(Arc::new(Surface::Cone(cone)), Side::Front, Curve2::Line(rail))
        });
        let size = Size::Constant(Length::from_mm(ball));
        let blend = Blend::new(supports, Curve::Line(spine), size, Section::Circle).unwrap();
        let s = blend.station_in(0.0, &mut StationCache::new()).unwrap();
        let off = [0, 1].map(|i| (s.feet()[i] - feet[i]).length());
        println!("{what}: feet off {:.3e} and {:.3e}, bound {:.3e}", off[0], off[1], s.bound());
        println!("  v on side 0: {:.9}, proved in {:?}", s.uv()[0].y, s.proved()[1]);
    }
}
```

🤖 Generated with [Claude Code](https://claude.com/claude-code)
