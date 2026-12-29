// Written for solidcorex. Apache-2.0.
//! A pump housing hollowed inward where the round at the foot of its pipe just reaches the rounds of
//! the disc's rims (issue 907).
//!
//! The disc has radius 50 and height 40, both rims rounded 6. The pipe, radius 12, runs from its axis
//! at (35, 0, 20) along +y to y = 90, and the edge where it meets the disc is rounded. Above and
//! below the pipe the disc's side is straight for 2 mm, so a foot round of 2 touches both rims, each
//! at one point. There it cuts the side in two faces.
//!
//! **Volumes.** By quadrature, without the kernel. The wall is the solid less the one inside it: the
//! same housing with radius `50 - w`, ends at `w` and `40 - w`, rims `6 - w`, pipe `12 - w` and foot
//! round `f + w`. Each is
//! - the disc: `pi R^2` over its straight side and the rims' quarter circles turned about the axis;
//! - the pipe outside the disc: `90 - sqrt(R^2 - x^2)` over the pipe's section;
//! - the round: the ball's centre runs where the offsets by `f` of disc and pipe meet, a curve in
//!   closed form over the angle round the pipe. In the plane square to it the round fills what lies
//!   between the ball's arc and the first of disc and pipe along each ray from the centre; a slice
//!   at distance `r` from the centre weighs `r (1 - k r)`, `k` the curve's curvature toward the ray.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use scx_brep::op::{Cx, NoTrace, Scratch, Settings};
use scx_brep::{Brep, Document};
use scx_num::budget::Stop;
use scx_nurbs::Approach;
