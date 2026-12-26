// Written for solidcorex. Apache-2.0.
//! The section of two straight walls square to their axes: two circles, and the balls that
//! touch both from outside. Everything here is a closed form in the plane whose origin is the
//! first circle's centre and whose x axis runs to the second's.

use scx_num::vector2d::{Point2, Vec2};

/// Two circles that stand apart, seen along their axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pair {
    /// The circles' radii.
    pub(super) radii: [f64; 2],
    /// The distance between their centres.
    pub(super) apart: f64,
}

/// A ball that touches both circles from outside, on one side of the line through their
/// centres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ball {
    /// Its radius.
    pub(super) radius: f64,
    /// Its centre.
    pub(super) centre: Point2,
    /// Where it touches the first and the second circle.
    pub(super) feet: [Point2; 2],
}

impl Pair {
    /// The distance between the circles, negative where they cross.
    pub(super) fn gap(&self) -> f64 {
        self.apart - self.radii[0] - self.radii[1]
    }

    /// Whether one circle holds the other, so no ball touches both from outside.
    pub(super) fn nested(&self) -> bool {
        self.apart <= (self.radii[0] - self.radii[1]).abs()
    }

    /// The distance along the centres' line of the centre of a ball of radius `r`, as
    /// `at + rate r`.
    fn along(&self) -> [f64; 2] {
        let [a, b] = self.radii;
        [
            ((a - b) * (a + b) / self.apart + self.apart) / 2.0,
            (a - b) / self.apart,
        ]
    }

    /// The ball of radius `r` at positive y, or at negative y where `behind`; `None` where it
    /// does not reach from one circle to the other.
    pub(super) fn ball(&self, r: f64, behind: bool) -> Option<Ball> {
        let [a, b] = self.radii;
        let [at, rate] = self.along();
        let x = at + rate * r;
        let y2 = (a + r - x) * (a + r + x);
        if !(y2.is_finite() && y2 > 0.0) {
            return None;
        }
        let y = if behind { -y2.sqrt() } else { y2.sqrt() };
        Some(Ball {
            radius: r,
            centre: Point2::new(x, y),
            feet: [
                Point2::new(x * (a / (a + r)), y * (a / (a + r))),
                Point2::new(
                    self.apart + (x - self.apart) * (b / (b + r)),
                    y * (b / (b + r)),
                ),
            ],
        })
    }

    /// The radius two equal balls, one on each side, must exceed for material to stay between
    /// their rounds: the one at which both touch the centres' line, so each other.
    ///
    /// With the centre at `(x0 + k r, y)`, `y = r` gives
    /// `k^2 r^2 - 2 (R - k x0) r + (x0^2 - R^2) = 0`; its smaller root is the touch between
    /// the circles, the larger one, where there is one, beyond the smaller circle.
    pub(super) fn bridging(&self) -> f64 {
        let a = self.radii[0];
        let [at, rate] = self.along();
        let half = a - rate * at;
        let free = (at - a) * (at + a);
        let root = (half * half - rate * rate * free).max(0.0).sqrt();
        free / (half + root)
    }
}

impl Ball {
    /// How far the ball's arc bows between its feet.
    pub(super) fn bow(&self) -> f64 {
        let [a, b] = self.feet;
        let half = (b - a).length() / 2.0;
        half * half
            / (self.radius
                + ((self.radius - half) * (self.radius + half))
                    .max(0.0)
                    .sqrt())
    }

    /// Whether the direction `to` from the centre is one the ball's arc between its feet
    /// covers (the shorter arc, which faces the gap).
    pub(super) fn faces(&self, to: Vec2) -> bool {
        let [a, b] = self.feet.map(|f| f - self.centre);
        let turn = a.cross(b);
        turn != 0.0 && a.cross(to) / turn >= 0.0 && to.cross(b) / turn >= 0.0
    }
}

/// The least distance between the arcs of `front` and `back` where they face each other:
/// negative where they cross, infinite where no line through both centres meets both arcs.
///
/// Neither ball enters a circle, so the arcs cross exactly where the balls overlap between the
/// circles. Two large balls beside unequal circles overlap again beyond the smaller circle, off
/// both arcs; that is no crossing.
pub(super) fn waist(front: &Ball, back: &Ball) -> f64 {
    let d = back.centre - front.centre;
    let far = d.length();
    let width = far - front.radius - back.radius;
    if width >= 0.0 {
        return if front.faces(d) && back.faces(-d) {
            width
        } else {
            f64::INFINITY
        };
    }
    // the circles' crossings, along and across the line of centres
    let along = (far + (front.radius - back.radius) * (front.radius + back.radius) / far) / 2.0;
    let across2 = (front.radius - along) * (front.radius + along);
    let crosses = [1.0, -1.0].into_iter().any(|side| {
        let q = d * (along / far) + Vec2::new(-d.y, d.x) * (side * across2.max(0.0).sqrt() / far);
        front.faces(q) && back.faces(q - d)
    });
    if crosses { width } else { f64::INFINITY }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The issue's figures: `y0 = sqrt((R + r)^2 - c^2)` and `(c^2 - R^2) / (2 R)`.
    #[test]
    fn equal_circles_have_the_known_centre_and_least_radius() {
        let p = Pair {
            radii: [15.0, 15.0],
            apart: 40.0,
        };
        let b = p.ball(10.0, false).unwrap();
        assert!((b.centre.x - 20.0).abs() < 1e-14 && (b.centre.y - 15.0).abs() < 1e-14);
        assert!((p.bridging() - 175.0 / 30.0).abs() < 1e-14);
        assert!(p.ball(5.0, false).is_none(), "touches at the line itself");
        assert!(p.ball(4.0, true).is_none());
    }

    /// The feet lie on their circles, a radius from the centre, and the least bridging radius
    /// is where the waist closes, at unequal radii too.
    #[test]
    fn the_waist_closes_at_the_bridging_radius() {
        for (a, b, apart) in [
            (15.0, 15.0, 40.0),
            (15.0, 10.0, 35.0),
            (3.0, 40.0, 50.0),
            (2.0, 1.0, 13.0),
        ] {
            let p = Pair {
                radii: [a, b],
                apart,
            };
            let least = p.bridging();
            assert!(least > p.gap() / 2.0, "{a} {b}: {least}");
            for (r, open) in [(least * (1.0 - 1e-9), false), (least * (1.0 + 1e-9), true)] {
                let (f, k) = (p.ball(r, false).unwrap(), p.ball(r, true).unwrap());
                assert_eq!(waist(&f, &k) > 0.0, open, "{a} {b} {r}");
                for ball in [f, k] {
                    for (foot, (centre, radius)) in ball
                        .feet
                        .iter()
                        .zip([(Point2::new(0.0, 0.0), a), (Point2::new(apart, 0.0), b)])
                    {
                        assert!(((*foot - centre).length() - radius).abs() < 1e-12);
                        assert!(((*foot - ball.centre).length() - r).abs() < 1e-12);
                    }
                }
            }
        }
    }

    /// Large balls beside unequal circles overlap beyond the smaller one, not between them.
    #[test]
    fn large_balls_that_meet_beyond_a_circle_do_not_cross() {
        let p = Pair {
            radii: [15.0, 10.0],
            apart: 35.0,
        };
        for r in [100.0, 1e3, 1e5] {
            let (f, b) = (p.ball(r, false).unwrap(), p.ball(r, true).unwrap());
            assert!(waist(&f, &b) > 0.0, "{r}");
        }
    }

    /// A front round below the bridging radius builds beside a back one far enough away.
    #[test]
    fn unequal_balls_are_judged_together() {
        let p = Pair {
            radii: [15.0, 15.0],
            apart: 40.0,
        };
        let (f, b) = (p.ball(5.5, false).unwrap(), p.ball(10.0, true).unwrap());
        assert!(waist(&f, &b) > 0.0);
        assert!(waist(&f, &p.ball(5.5, true).unwrap()) < 0.0);
    }
}
