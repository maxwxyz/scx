// Written for solidcorex. Apache-2.0.
//! The crest of a filling whose rounds in front and behind meet in a ridge over the gap.
//!
//! The rounds of one ball in front and behind are mirror images in the plane through both axes,
//! whatever the two walls are, so they can only cross in that plane. Where the path turns tighter
//! over the saddle than the ball itself, each arc from the saddle down to the last one of the
//! ridge ([`Track::ridge`]) reaches through the plane in a stretch about its middle, and what the
//! round behind leaves of the one in front is the two ends of the arc, from the walls to the
//! plane. The *crest* is the filling's highest line there, from wall to wall: from the contact
//! with A along the arc over the saddle itself, which lies in the plane whole, to the *tip*; from
//! there along the ridge down to its lowest point, where the last arc just touches the plane, and
//! up to the other tip; and along the saddle's arc again to the contact with B. At a tip the ridge
//! has closed to no angle: the two rounds run on smooth into each other beside it.
//!
//! Everything here is in closed form but for the roots, one unknown each.

use scx_num::vector3d::Vec3;

use super::one;
use super::sheet::END;
use super::track::{Run, Track, lowest_of, root};

/// The shares of the ridge's reach along the path between which the wings may end
/// ([`super::ridge`]), and how many places between them are tried.
///
/// Nearer the saddle the ball turns tighter than its path and its round folds over itself: as far
/// as `1 / sqrt(3)` of the reach where the ridge is about to close, the ratio at any cusp of an
/// envelope, and less far under a longer ridge. The round's own net is proved free of a fold in
/// any case ([`super::sheet::sheet`]).
const JOIN: [f64; 2] = [0.65, 0.9];
const JOINS: usize = 25;

/// The share of the reach by which the wings' end is kept off the filling's other corners.
const CLEAR: f64 = 0.05;

/// How many places the crest is read at on each side.
const READ: usize = 64;

/// The rounds of one ball in front of the gap and behind it, that meet in a ridge.
#[derive(Debug, Clone, Copy)]
pub(super) struct Crest {
    pub(super) track: Track,
    /// The section, as `p` of [`Run::Over`], the ridge reaches down to.
    last: f64,
    /// The section the wings end on.
    pub(super) join: f64,
    /// How the crest ends over each wall.
    pub(super) ends: [Top; 2],
    /// The crest's lowest point: its place between the axes and its height.
    pub(super) lowest: [f64; 2],
}

/// How the crest ends over a wall.
#[derive(Debug, Clone, Copy)]
pub(super) enum Top {
    /// On the wall: the round runs on over it from in front to behind.
    Wall,
    /// On the filling's upper plane, at the section and the place on its arc `peak`; the round
    /// leaves the wall at the section `foot`.
    Plane { peak: [f64; 2], foot: f64 },
}

impl Top {
    /// The section the wings beside this wall start at, where they end at `join`; `None` where
    /// the crest ends below that one and they are not needed.
    pub(super) fn wing(&self, join: f64) -> Option<f64> {
        match self {
            Self::Wall => Some(0.0),
            Self::Plane { peak: [p, _], .. } => (*p < join).then_some(*p),
        }
    }
}

impl Crest {
    /// The crest of `track` between the heights `[low, high]`, `cut` where the ball over the
    /// saddle leaves a wall above the upper one. `None` where there is none, or none that is
    /// built: every edge of the filling is to be longer than `least`, and the crest is to pass
    /// the upper plane once towards each wall it ends below, and nowhere else.
    pub(super) fn read(
        track: Track,
        [low, high]: [f64; 2],
        cut: [bool; 2],
        least: f64,
    ) -> Option<Self> {
        let feet = END.map(|s| track.at_level(Run::Over, s, low));
        let [Some(a), Some(b)] = feet else {
            return None;
        };
        let last = track.ridge(a.max(b))?;
        let whole = Self {
            track,
            last,
            join: last,
            ends: [Top::Wall; 2],
            lowest: [f64::NAN; 2],
        };
        // the stretch behind the plane narrows from the saddle down, inside the walls' contacts
        let mut before = [1.0, -1.0];
        for k in 0..READ {
            let [a, b] = track.ridge_at(last * k as f64 / READ as f64)?;
            if !(a < before[0] && b > before[1]) {
                return None;
            }
            before = [a, b];
        }
        let tips = track.ridge_at(0.0)?;
        let height = |s: f64| whole.over(s).map(|p| p.z);
        let lowest = lowest_of(|s| height(s).unwrap_or(f64::INFINITY), -1.0, 1.0);
        let mut ends = whole.ends;
        for (i, (end, s)) in ends.iter_mut().zip(END).enumerate() {
            let mut above = false;
            for k in 0..=READ {
                let z = height(lowest + (s - lowest) * k as f64 / READ as f64)?;
                if (above && z <= high) || (!*one(&cut, i) && z > high) || (k == 0 && z > high) {
                    return None;
                }
                above = z > high;
            }
            if above {
                let peak = root(|s| Some(height(s)? - high), lowest, s)?;
                *end = Top::Plane {
                    peak: [track.crest(last, peak)?, peak],
                    foot: track.at_level(Run::Over, s, high)?,
                };
            }
        }
        let at = whole.over(lowest)?;
        let mut crest = Self {
            ends,
            lowest: [at.x, at.z],
            ..whole
        };
        crest.join = crest.clear_join();
        // each edge's length, and that the wings end above the lower plane and below the wall's
        // own tip
        for (i, (end, contact)) in ends.iter().zip(END).enumerate() {
            let Some(from) = end.wing(crest.join) else {
                continue;
            };
            let foot = track.foot_height(i, track.saddle() - 0.25 * from * from);
            let tip = *one(&tips, i);
            let from = match end {
                Top::Wall => contact,
                Top::Plane { peak: [_, s], .. } => *s,
            };
            let round = track.flanks.get(i)?.at(foot) > least;
            let apart = (crest.at(0.0, tip)? - crest.at(0.0, from)?).length() > least;
            let knee = crest.meets(crest.join, i)?;
            let over = (0..=READ).all(|k| {
                let s = knee + (contact - knee) * k as f64 / READ as f64;
                crest.at(crest.join, s).is_some_and(|p| p.z > low + least)
            });
            if !(round && apart && over) {
                return None;
            }
        }
        Some(crest)
    }

    /// The section to end the wings on: clear of those the filling's corners on the upper plane
    /// stand on, and else as near the middle of [`JOIN`] as may be.
    fn clear_join(&self) -> f64 {
        let [from, to] = JOIN;
        let mut best = (0.0, 0.5 * (from + to));
        for k in 0..=JOINS {
            // from the middle outwards, to either side in turn
            let off = 0.5 * (to - from) * k.div_ceil(2) as f64 / JOINS.div_ceil(2) as f64;
            let at = 0.5 * (from + to) + if k % 2 == 0 { off } else { -off };
            let marks = self.ends.iter().flat_map(|end| match end {
                Top::Wall => [f64::INFINITY; 2],
                Top::Plane { peak: [p, _], foot } => [*p, *foot],
            });
            let room = marks.fold(CLEAR, |room, p| room.min((p / self.last - at).abs()));
            if room > best.0 {
                best = (room, at);
            }
        }
        best.1 * self.last
    }

    /// Whether the filling ends on the upper plane at side `i`.
    pub(super) fn cut(&self, i: usize) -> bool {
        matches!(one(&self.ends, i), Top::Plane { .. })
    }

    /// The point at `s` of the arc at `p`.
    pub(super) fn at(&self, p: f64, s: f64) -> Option<Vec3> {
        Some(self.track.station(Run::Over, p)?.on_arc(s))
    }

    /// The crest's point where the arc at `p` meets the plane through both axes at `s`.
    pub(super) fn in_plane(&self, p: f64, s: f64) -> Option<Vec3> {
        let at = self.at(p, s)?;
        Some(Vec3::new(at.x, 0.0, at.z))
    }

    /// The crest's point at `s`.
    pub(super) fn over(&self, s: f64) -> Option<Vec3> {
        self.in_plane(self.track.crest(self.last, s)?, s)
    }

    /// The place on the arc at `p` where the ridge passes it on side `i`.
    pub(super) fn meets(&self, p: f64, i: usize) -> Option<f64> {
        Some(*one(&self.track.ridge_at(p)?, i))
    }
}
