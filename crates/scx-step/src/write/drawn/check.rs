// Written for solidcorex. Apache-2.0.
//! Whether a plane, a callout or a view can be written, decided before anything of it is.

use core::fmt;
use std::collections::BTreeSet;

use scx_num::error::ErrorKind;
use scx_num::vector3d::Point3;
use scx_p21::protocol::Ap242Edition;

use super::out::Context;
use super::{About, Callout, Drawn, LeaderTo, NAMED_VIEWS, PLACEHOLDERS, Placeholder, Plane, View};
use crate::callouts::{Drawing, Extent, Look, Role, Stroke};
use crate::pmi::On;
use crate::views::{Section, Setup};
use crate::write::error::PmiCause;
use crate::write::pmi::entities;

/// The fonts a `DRAUGHTING_PRE_DEFINED_CURVE_FONT` may name (its WR1).
const FONTS: [&str; 5] = [
    "continuous",
    "chain",
    "chain double dash",
    "dashed",
    "dotted",
];

/// Why a plane, a callout or a view is not written.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DrawnCause {
    /// It names a plane, a callout, a record or a leader line that is not in its list, or a
    /// plane that does not write.
    Missing,
    /// A number that is not finite, or a size, width or distance that is not positive.
    Number,
    /// The callout has neither a drawing nor a placeholder, or a drawing nothing in it.
    Empty,
    /// A line of fewer than two points, or an arc that is not one: a radius that is not
    /// positive, or a sweep outside a turn.
    Stroke,
    /// The strokes of a path do not start where the one before ends, or a boundary of a filled
    /// area does not end where it starts.
    Gap,
    /// A drawing with triangles that has an arc or is filled as well: a tessellated drawing has
    /// points only.
    Tessellated,
    /// A triangle with a corner that is no point of its drawing.
    Triangle,
    /// A colour component outside `[0, 1]`.
    Colour,
    /// A line font the file has no name for.
    Font {
        /// The font.
        name: String,
    },
    /// A placeholder for a record that is about none.
    NeedsRecord,
    /// A leader line of fewer than two points, or beside one that does not run to a face.
    Leader,
    /// The items it is about.
    Items(PmiCause),
    /// It came with a later edition of AP242 than the file is in.
    Edition {
        /// The first that has it.
        needs: Ap242Edition,
    },
    /// The view has no name, or another view's of the file.
    ViewName,
    /// Another view of the part is the default one already.
    TwoDefaults,
    /// The camera is not set up as the practice says: its projection point is not at the origin
    /// of its axes.
    Camera,
    /// A section of nothing.
    Section,
}

impl DrawnCause {
    /// The stable name of the cause.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Missing => "step_drawn_missing",
            Self::Number => "step_drawn_number",
            Self::Empty => "step_drawn_empty",
            Self::Stroke => "step_drawn_stroke",
            Self::Gap => "step_drawn_gap",
            Self::Tessellated => "step_drawn_tessellated",
            Self::Triangle => "step_drawn_triangle",
            Self::Colour => "step_drawn_colour",
            Self::Font { .. } => "step_drawn_font",
            Self::NeedsRecord => "step_drawn_needs_record",
            Self::Leader => "step_drawn_leader",
            Self::Items(_) => "step_drawn_items",
            Self::Edition { .. } => "step_drawn_edition",
            Self::ViewName => "step_drawn_view_name",
            Self::TwoDefaults => "step_drawn_two_defaults",
            Self::Camera => "step_drawn_camera",
            Self::Section => "step_drawn_section",
        }
    }

    /// The class of the cause (01 §5).
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        ErrorKind::Refused
    }
}

impl fmt::Display for DrawnCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "it names something that is not there",
            Self::Number => "a number is not finite, or a size not positive",
            Self::Empty => "it has nothing to show",
            Self::Stroke => "a line has fewer than two points, or an arc is none",
            Self::Gap => "a path has a gap",
            Self::Tessellated => "a drawing with triangles has an arc or is filled as well",
            Self::Triangle => "a triangle's corner is no point of the drawing",
            Self::Colour => "a colour component is not a number from 0 to 1",
            Self::Font { name } => return write!(f, "the file has no line font '{name}'"),
            Self::NeedsRecord => "a placeholder for a PMI record is about none",
            Self::Leader => "a leader line has fewer than two points, or no line to be beside",
            Self::Items(_) => "the items it is about do not write",
            Self::Edition { needs } => {
                return write!(f, "it needs edition {} of AP242", needs.number());
            }
            Self::ViewName => "the view has no name, or another view's",
            Self::TwoDefaults => "another view is the default one already",
            Self::Camera => "the camera's projection point is not at its origin",
            Self::Section => "the section is of nothing",
        })
    }
}

impl std::error::Error for DrawnCause {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Items(c) => Some(c),
            _ => None,
        }
    }
}

impl scx_brep::Located for DrawnCause {
    fn loci(&self) -> Vec<scx_brep::Locus> {
        match self {
            Self::Items(c) => c.loci(),
            _ => Vec::new(),
        }
    }
}

type Check = Result<(), DrawnCause>;

fn hold(ok: bool, cause: DrawnCause) -> Check {
    if ok { Ok(()) } else { Err(cause) }
}

fn positive(v: f64) -> Check {
    hold(v.is_finite() && v > 0.0, DrawnCause::Number)
}

fn finite(mut points: impl Iterator<Item = Point3>) -> Check {
    hold(points.all(Point3::is_finite), DrawnCause::Number)
}

pub(super) fn plane(p: &Plane) -> Check {
    finite([p.at.origin()].into_iter())?;
    p.size.iter().flatten().try_for_each(|s| positive(*s))
}

/// Whether `c` writes; `planes` says which planes do.
pub(super) fn callout(cx: &Context<'_>, of: &Drawn, c: &Callout, planes: &[bool]) -> Check {
    hold(
        planes.get(c.plane).copied().unwrap_or(false)
            && c.related.iter().all(|k| *k < of.callouts.len()),
        DrawnCause::Missing,
    )?;
    hold(
        !c.drawings.is_empty() || c.placeholder.is_some(),
        DrawnCause::Empty,
    )?;
    c.drawings.iter().try_for_each(|d| drawing(d, cx.zone))?;
    for a in &c.about {
        match a {
            About::Record(rec) => hold(cx.record(*rec).is_some(), DrawnCause::Missing)?,
            About::Items(items) => {
                hold(!items.is_empty(), DrawnCause::Items(PmiCause::NoItems))?;
                items.iter().try_for_each(|on| item(cx, *on))?;
            }
            About::Part => {}
        }
    }
    c.placeholder
        .as_ref()
        .map_or(Ok(()), |p| placeholder(cx, c, p))
}

fn item(cx: &Context<'_>, on: On) -> Check {
    entities(cx.at, on).map(|_| ()).map_err(DrawnCause::Items)
}

fn placeholder(cx: &Context<'_>, c: &Callout, p: &Placeholder) -> Check {
    hold(
        cx.edition >= PLACEHOLDERS,
        DrawnCause::Edition {
            needs: PLACEHOLDERS,
        },
    )?;
    let about_one = c.about.iter().any(|a| matches!(a, About::Record(_)));
    hold(p.role != Role::Gps || about_one, DrawnCause::NeedsRecord)?;
    positive(p.line_spacing)?;
    finite([p.at.origin()].into_iter())?;
    if let Some(Extent { at, size }) = &p.extent {
        finite([at.origin()].into_iter())?;
        size.iter().try_for_each(|s| positive(*s))?;
    }
    for (k, l) in p.leaders.iter().enumerate() {
        hold(l.points.len() >= 2, DrawnCause::Leader)?;
        finite(l.points.iter().map(|p| p.0))?;
        match l.to {
            LeaderTo::Annotation => {}
            LeaderTo::Face(on) => face(cx, on)?,
            LeaderTo::Beside(other, on) => {
                let runs = p.leaders.get(other).map(|l| l.to);
                hold(
                    other < k && matches!(runs, Some(LeaderTo::Face(_))),
                    DrawnCause::Leader,
                )?;
                face(cx, on)?;
            }
        }
    }
    Ok(())
}

fn face(cx: &Context<'_>, on: On) -> Check {
    hold(
        matches!(on.item, crate::pmi::Item::Face(_)),
        DrawnCause::Leader,
    )?;
    item(cx, on)
}

fn drawing(d: &Drawing, zone: f64) -> Check {
    let mesh = &d.triangles;
    hold(
        !d.paths.is_empty() || !mesh.triangles.is_empty(),
        DrawnCause::Empty,
    )?;
    look(&d.look)?;
    if !mesh.triangles.is_empty() {
        let arc = d
            .paths
            .iter()
            .flatten()
            .any(|s| matches!(s, Stroke::Arc(_)));
        hold(!arc && !d.filled, DrawnCause::Tessellated)?;
        finite(mesh.points.iter().copied())?;
        let n = mesh.points.len();
        hold(
            mesh.triangles.iter().flatten().all(|i| (*i as usize) < n),
            DrawnCause::Triangle,
        )?;
    }
    for path in &d.paths {
        let mut first: Option<Point3> = None;
        let mut last: Option<Point3> = None;
        for s in path {
            let [from, to] = ends(s)?;
            if let Some(l) = last {
                hold(l.distance(from) <= zone, DrawnCause::Gap)?;
            }
            first = first.or(Some(from));
            last = Some(to);
        }
        let (Some(first), Some(last)) = (first, last) else {
            return Err(DrawnCause::Empty);
        };
        hold(!d.filled || first.distance(last) <= zone, DrawnCause::Gap)?;
    }
    Ok(())
}

/// The ends of a stroke that is one.
fn ends(s: &Stroke) -> Result<[Point3; 2], DrawnCause> {
    match s {
        Stroke::Line(points) => {
            finite(points.iter().copied())?;
            match points.as_slice() {
                [first, .., last] => Ok([*first, *last]),
                _ => Err(DrawnCause::Stroke),
            }
        }
        Stroke::Arc(a) => {
            let ends = [a.point(0.0), a.point(1.0)];
            finite(ends.into_iter())?;
            hold(
                a.radius > 0.0 && a.sweep > 0.0 && a.sweep <= core::f64::consts::TAU,
                DrawnCause::Stroke,
            )?;
            Ok(ends)
        }
    }
}

fn look(l: &Look) -> Check {
    let unit = |c: &f64| (0.0..=1.0).contains(c);
    hold(l.colour.iter().flatten().all(unit), DrawnCause::Colour)?;
    l.width.map_or(Ok(()), positive)?;
    match &l.font {
        Some(name) if !FONTS.contains(&name.as_str()) => {
            Err(DrawnCause::Font { name: name.clone() })
        }
        _ => Ok(()),
    }
}

/// Whether `v` writes. `names` has the views of the file so far, `default` whether one of the
/// part is the default; both are told of `v` where it does.
pub(super) fn view(
    cx: &Context<'_>,
    of: &Drawn,
    v: &View,
    names: &mut BTreeSet<String>,
    default: &mut bool,
) -> Check {
    hold(
        v.callouts.iter().all(|k| *k < of.callouts.len()),
        DrawnCause::Missing,
    )?;
    if v.default {
        hold(
            cx.edition >= NAMED_VIEWS,
            DrawnCause::Edition { needs: NAMED_VIEWS },
        )?;
        hold(!*default, DrawnCause::TwoDefaults)?;
    }
    let c = &v.at;
    hold(
        c.setup == Setup::Practice && c.point == Point3::ORIGIN,
        DrawnCause::Camera,
    )?;
    finite([c.at.origin()].into_iter())?;
    positive(c.distance)?;
    c.window.size.iter().try_for_each(|s| positive(*s))?;
    let clips = c.front.iter().chain(&c.back);
    hold(
        c.window.corner.iter().chain(clips).all(|x| x.is_finite()),
        DrawnCause::Number,
    )?;
    v.section.as_ref().map_or(Ok(()), section)?;
    hold(
        !v.name.trim().is_empty() && !names.contains(&v.name),
        DrawnCause::ViewName,
    )?;
    names.insert(v.name.clone());
    *default |= v.default;
    Ok(())
}

fn section(s: &Section) -> Check {
    match s {
        Section::Plane(f) => finite([f.origin()].into_iter()),
        Section::Union(of) | Section::Intersection(of) => {
            hold(!of.is_empty(), DrawnCause::Section)?;
            of.iter().try_for_each(section)
        }
    }
}
