// Written for solidcorex. Apache-2.0.
//! The entities of a part's drawn PMI, each piece written after [`super::check`] allows it.

use std::collections::{BTreeMap, BTreeSet};

use scx_num::frame::Frame;
use scx_num::vector3d::Point3;
use scx_p21::Writer;
use scx_p21::exchange::{Instance, Param, Record as P21Record};
use scx_p21::part42::geom::{Curve, Placement, Trim, TrimPreference};
use scx_p21::protocol::Ap242Edition;

use super::{
    About, Callout, Drawn, DrawnCause, Leader, LeaderTo, NAMED_VIEWS, Piece, Placeholder, Plane,
    View, check,
};
use crate::callouts::{Arc, Drawing, Extent, Look, Role, Shows, Stroke, Symbol};
use crate::pmi::Record;
use crate::views::counts::{self, Count};
use crate::views::{Projection, Section};
use crate::write::pmi::{Anchors, entities, write_usages};
use crate::write::{WriteError, axis_item, geometry, p42, r, refs, s};

type R<T> = Result<T, WriteError>;

/// What the drawn PMI of a part points at.
pub(in crate::write) struct Context<'a> {
    pub at: &'a Anchors<'a>,
    /// The entities of the part's PMI records.
    pub records: &'a [(Record, RecordOut)],
    /// The part's representations to show, each with the axes all of them share.
    pub shown: Vec<u64>,
    pub origin: u64,
    pub edition: Ap242Edition,
    /// How near two ends are one, mm.
    pub zone: f64,
    /// The name of the part's global model, no other's of the file.
    pub global: String,
    /// Whether to state the numbers of annotations and views.
    pub counts: bool,
    /// Whether a piece that does not write is left out; if not, the file is refused.
    pub leave_out: bool,
}

/// The entity a PMI record is written as. A datum is a feature and, established by it, the
/// `DATUM`; a placeholder is for the second (`md_pmi_name_and_type_correlation`), a drawing is
/// linked to the first (RP 4.1 §7.3).
#[derive(Clone, Copy, Debug)]
pub(in crate::write) struct RecordOut {
    pub drawn: u64,
    pub placed: u64,
}

impl Context<'_> {
    pub(super) fn record(&self, record: Record) -> Option<RecordOut> {
        self.records.iter().find(|x| x.0 == record).map(|x| x.1)
    }
}

/// Writes `drawn`; `names` has the names of the views of the file so far. What was left out is
/// given back.
pub(in crate::write) fn write(
    w: &mut Writer,
    cx: &Context<'_>,
    drawn: &Drawn,
    names: &mut BTreeSet<String>,
) -> R<Vec<(Piece, DrawnCause)>> {
    let mut left_out = Vec::new();
    // Whether each piece writes, all decided before the first is written.
    let mut allowed = |piece: Piece, said: Result<(), DrawnCause>| match said {
        Ok(()) => Ok(true),
        Err(cause) if cx.leave_out => {
            left_out.push((piece, cause));
            Ok(false)
        }
        Err(cause) => Err(WriteError::Drawn {
            part: cx.at.part,
            piece,
            cause,
        }),
    };
    let mut planes = Vec::with_capacity(drawn.planes.len());
    for (k, p) in drawn.planes.iter().enumerate() {
        planes.push(allowed(Piece::Plane(k), check::plane(p))?);
    }
    let mut callouts = Vec::with_capacity(drawn.callouts.len());
    for (k, c) in drawn.callouts.iter().enumerate() {
        let said = check::callout(cx, drawn, c, &planes);
        callouts.push(allowed(Piece::Callout(k), said)?);
    }
    let mut views = Vec::with_capacity(drawn.views.len());
    let mut default = false;
    for (k, v) in drawn.views.iter().enumerate() {
        let said = check::view(cx, drawn, v, names, &mut default);
        views.push(allowed(Piece::View(k), said)?);
    }
    let mut out = Out { w, cx };
    out.part(drawn, &planes, &callouts, &views)?;
    Ok(left_out)
}

struct Out<'w, 'a> {
    w: &'w mut Writer,
    cx: &'a Context<'a>,
}

/// A callout that is written.
struct CalloutOut<'d> {
    entity: u64,
    placeholder: Option<u64>,
    of: &'d Callout,
}

const fn real(v: f64) -> Param {
    Param::Real(v)
}

fn flag(b: bool) -> Param {
    Param::Enum(if b { "T" } else { "F" }.to_owned())
}

fn count(n: usize) -> Param {
    Param::Real(f64::from(u32::try_from(n).unwrap_or(u32::MAX)))
}

fn one_based(k: usize) -> Param {
    Param::Int(i64::try_from(k).unwrap_or(i64::MAX - 1) + 1)
}

fn placement(f: &Frame) -> Placement {
    Placement {
        origin: geometry::pt(f.origin()),
        axis: Some(geometry::arr(*f.z())),
        ref_direction: Some(geometry::arr(*f.x())),
    }
}

impl Out<'_, '_> {
    fn add(&mut self, name: &str, params: Vec<Param>) -> R<u64> {
        Ok(self.w.add_distinct(Instance::simple(name, params))?)
    }

    fn part(&mut self, d: &Drawn, planes: &[bool], callouts: &[bool], views: &[bool]) -> R<()> {
        let mut done: BTreeMap<usize, CalloutOut<'_>> = BTreeMap::new();
        let mut tessellated = Vec::new();
        for (k, c) in kept(&d.callouts, callouts) {
            done.insert(k, self.callout(c, &mut tessellated)?);
        }
        let mut items = Vec::new();
        for (k, p) in kept(&d.planes, planes) {
            let on = done.values().filter(|c| c.of.plane == k);
            let on: Vec<u64> = on.map(|c| c.entity).collect();
            items.push(self.plane(p, &on)?);
        }
        if items.is_empty() && !views.contains(&true) {
            return Ok(());
        }
        items.extend(self.shape()?);
        let global = self.add(
            "DRAUGHTING_MODEL",
            vec![s(&self.cx.global), refs(&items), r(self.cx.at.ctx)],
        )?;
        for c in done.values() {
            self.links(c, global)?;
        }
        let mut related = BTreeSet::new();
        for (k, c) in &done {
            for other in &c.of.related {
                let Some(o) = done.get(other).filter(|_| other != k) else {
                    continue;
                };
                if related.insert(((*k).min(*other), (*k).max(*other))) {
                    self.add(
                        "DRAUGHTING_CALLOUT_RELATIONSHIP",
                        vec![s(""), s(""), r(c.entity), r(o.entity)],
                    )?;
                }
            }
        }
        // The coordinates of tessellated items are plain numbers: this gives them their unit
        // (§8.2).
        if !tessellated.is_empty() {
            self.add(
                "TESSELLATED_SHAPE_REPRESENTATION",
                vec![s(""), refs(&tessellated), r(self.cx.at.ctx)],
            )?;
        }
        let mut n = 0;
        for (_, v) in kept(&d.views, views) {
            self.view(v, &done, global)?;
            n += 1;
        }
        if self.cx.counts {
            let of = done.values();
            let of = of.map(|c| (c.of.name.as_str(), c.placeholder.is_some()));
            let annotations = usize::try_from(counts::annotations(of)).unwrap_or(usize::MAX);
            let figures = [
                self.figure(Count::Annotations, annotations)?,
                self.figure(Count::Views, n)?,
            ];
            self.property(self.cx.at.pds, &figures)?;
        }
        Ok(())
    }

    /// The part's representations, each as a `MAPPED_ITEM` where it is. Not styled: the null
    /// style the practice asks for (§9.4.2.1) fails WR2 of `DRAUGHTING_MODEL`.
    fn shape(&mut self) -> R<Vec<u64>> {
        let origin = self.cx.origin;
        let mut out = Vec::new();
        for rep in self.cx.shown.clone() {
            let map = self.add("REPRESENTATION_MAP", vec![r(origin), r(rep)])?;
            out.push(self.add("MAPPED_ITEM", vec![s(""), r(map), r(origin)])?);
        }
        Ok(out)
    }

    fn plane(&mut self, p: &Plane, on: &[u64]) -> R<u64> {
        let at = axis_item(self.w, "", &p.at)?;
        // WR3 asks for a curve style on a box and a fill area style on a plane, not the null
        // style of the practice's example.
        let colour = self.w.add(Instance::simple(
            "DRAUGHTING_PRE_DEFINED_COLOUR",
            vec![s("white")],
        ))?;
        let (item, style) = if let Some([x, y]) = p.size {
            let item = self.add("PLANAR_BOX", vec![s(""), real(x), real(y), r(at)])?;
            let style = self.w.add(Instance::simple(
                "CURVE_STYLE",
                vec![s(""), Param::Unset, Param::Unset, r(colour)],
            ))?;
            (item, style)
        } else {
            let item = self.add("PLANE", vec![s(""), r(at)])?;
            let fill = self.w.add(Instance::simple(
                "FILL_AREA_STYLE_COLOUR",
                vec![s(""), r(colour)],
            ))?;
            let style = self.w.add(Instance::simple(
                "FILL_AREA_STYLE",
                vec![s(""), refs(&[fill])],
            ))?;
            (item, style)
        };
        let style = self.assigned(&[style])?;
        let on = if on.is_empty() {
            Param::Unset
        } else {
            refs(on)
        };
        self.add(
            "ANNOTATION_PLANE",
            vec![s(&p.name), refs(&[style]), r(item), on],
        )
    }

    fn assigned(&mut self, styles: &[u64]) -> R<u64> {
        Ok(self.w.add(Instance::simple(
            "PRESENTATION_STYLE_ASSIGNMENT",
            vec![refs(styles)],
        ))?)
    }

    /// The style of a drawing: its lines', and where it has areas and a colour, theirs.
    fn look(&mut self, l: &Look, filled: bool, triangles: bool) -> R<u64> {
        // WR1: a curve style has a font, a width or a colour.
        let font = match (&l.font, l.width, l.colour) {
            (Some(name), ..) => Some(name.as_str()),
            (None, None, None) => Some("continuous"),
            _ => None,
        };
        let font = match font {
            Some(name) => r(self.w.add(Instance::simple(
                "DRAUGHTING_PRE_DEFINED_CURVE_FONT",
                vec![s(name)],
            ))?),
            None => Param::Unset,
        };
        let colour = match l.colour {
            Some([red, green, blue]) => Some(self.w.add(Instance::simple(
                "COLOUR_RGB",
                vec![s(""), real(red), real(green), real(blue)],
            ))?),
            None => None,
        };
        let width = l.width.map_or(Param::Unset, |v| {
            Param::typed("POSITIVE_LENGTH_MEASURE", real(v))
        });
        let mut styles = vec![self.w.add(Instance::simple(
            "CURVE_STYLE",
            vec![s(""), font, width, colour.map_or(Param::Unset, r)],
        ))?];
        if let Some(colour) = colour.filter(|_| filled || triangles) {
            let fill = self.w.add(Instance::simple(
                "FILL_AREA_STYLE_COLOUR",
                vec![s(""), r(colour)],
            ))?;
            let mut style = self.w.add(Instance::simple(
                "FILL_AREA_STYLE",
                vec![s(""), refs(&[fill])],
            ))?;
            if triangles {
                for (name, params) in [
                    ("SURFACE_STYLE_FILL_AREA", vec![]),
                    ("SURFACE_SIDE_STYLE", vec![s("")]),
                ] {
                    let of = if params.is_empty() {
                        r(style)
                    } else {
                        refs(&[style])
                    };
                    let params = params.into_iter().chain([of]).collect();
                    style = self.w.add(Instance::simple(name, params))?;
                }
                style = self.w.add(Instance::simple(
                    "SURFACE_STYLE_USAGE",
                    vec![Param::Enum("BOTH".into()), r(style)],
                ))?;
            }
            styles.push(style);
        }
        self.assigned(&styles)
    }

    fn callout<'d>(&mut self, c: &'d Callout, tessellated: &mut Vec<u64>) -> R<CalloutOut<'d>> {
        let mut contents = Vec::new();
        for d in &c.drawings {
            contents.push(self.drawing(&c.name, d, tessellated)?);
        }
        let placeholder = match &c.placeholder {
            Some(p) => Some(self.placeholder(&c.name, p)?),
            None => None,
        };
        contents.extend(placeholder);
        Ok(CalloutOut {
            entity: self.add("DRAUGHTING_CALLOUT", vec![s(&c.name), refs(&contents)])?,
            placeholder,
            of: c,
        })
    }

    fn drawing(&mut self, name: &str, d: &Drawing, tessellated: &mut Vec<u64>) -> R<u64> {
        let triangles = !d.triangles.triangles.is_empty();
        let style = self.look(&d.look, d.filled, triangles)?;
        if triangles {
            let set = self.tessellation(d)?;
            tessellated.push(set);
            return self.add(
                "TESSELLATED_ANNOTATION_OCCURRENCE",
                vec![s(name), refs(&[style]), r(set)],
            );
        }
        let mut curves = Vec::with_capacity(d.paths.len());
        for p in &d.paths {
            curves.push(self.path(p)?);
        }
        let mut params = vec![s(name), refs(&[style])];
        let (set, occurrence) = if d.filled {
            ("ANNOTATION_FILL_AREA", "ANNOTATION_FILL_AREA_OCCURRENCE")
        } else {
            ("GEOMETRIC_CURVE_SET", "ANNOTATION_CURVE_OCCURRENCE")
        };
        params.push(r(self.add(set, vec![s(&d.presents), refs(&curves)])?));
        if d.filled {
            // Where the filling starts (§8.1.2): any point, a boundary's first here.
            let at = d.paths.first().and_then(|p| p.first()).map(start);
            let at = p42::point(self.w, geometry::pt(at.unwrap_or(Point3::ORIGIN)))?;
            params.push(r(at));
        }
        self.add(occurrence, params)
    }

    /// One path: its one stroke's curve, or a composite curve.
    fn path(&mut self, path: &[Stroke]) -> R<u64> {
        let mut curves = Vec::with_capacity(path.len());
        for stroke in path {
            curves.push(p42::curve(self.w, &curve(stroke))?);
        }
        if let [one] = curves[..] {
            return Ok(one);
        }
        let closed = match (path.first(), path.last()) {
            (Some(a), Some(b)) => start(a).distance(end(b)) <= self.cx.zone,
            _ => false,
        };
        let last = curves.len() - 1;
        let mut segments = Vec::with_capacity(curves.len());
        for (k, c) in curves.into_iter().enumerate() {
            let open = k == last && !closed;
            let transition = if open { "DISCONTINUOUS" } else { "CONTINUOUS" };
            segments.push(self.add(
                "COMPOSITE_CURVE_SEGMENT",
                vec![Param::Enum(transition.into()), flag(true), r(c)],
            )?);
        }
        self.add("COMPOSITE_CURVE", vec![s(""), refs(&segments), flag(false)])
    }

    /// The lines and triangles of a drawing as a `TESSELLATED_GEOMETRIC_SET`. The triangles are
    /// fans of one each in a `COMPLEX_TRIANGULATED_SURFACE_SET`, which older readers know
    /// (§8.2).
    fn tessellation(&mut self, d: &Drawing) -> R<u64> {
        let mut children = Vec::new();
        if !d.paths.is_empty() {
            let mut points = Vec::new();
            let mut strips = Vec::new();
            for path in &d.paths {
                let mut strip = Vec::new();
                for stroke in path {
                    let Stroke::Line(line) = stroke else { continue };
                    // The end of a stroke is the start of the next.
                    for p in line.iter().skip(usize::from(!strip.is_empty())) {
                        strip.push(one_based(points.len()));
                        points.push(*p);
                    }
                }
                strips.push(Param::List(strip));
            }
            let list = self.coordinates(&points)?;
            children.push(self.add(
                "TESSELLATED_CURVE_SET",
                vec![s(&d.presents), r(list), Param::List(strips)],
            )?);
        }
        let mesh = &d.triangles;
        let list = self.coordinates(&mesh.points)?;
        let fans = mesh
            .triangles
            .iter()
            .map(|t| Param::List(t.iter().map(|i| one_based(*i as usize)).collect()));
        children.push(self.add(
            "COMPLEX_TRIANGULATED_SURFACE_SET",
            vec![
                s(&d.presents),
                r(list),
                Param::Int(i64::try_from(mesh.points.len()).unwrap_or(i64::MAX)),
                Param::List(vec![]),
                Param::List(vec![]),
                Param::List(vec![]),
                Param::List(fans.collect()),
            ],
        )?);
        self.add(
            "TESSELLATED_GEOMETRIC_SET",
            vec![s(&d.presents), refs(&children)],
        )
    }

    fn coordinates(&mut self, points: &[Point3]) -> R<u64> {
        let list = points
            .iter()
            .map(|p| Param::List(p.to_array().map(real).to_vec()));
        self.add(
            "COORDINATES_LIST",
            vec![
                s(""),
                Param::Int(i64::try_from(points.len()).unwrap_or(i64::MAX)),
                Param::List(list.collect()),
            ],
        )
    }

    fn boxed(&mut self, e: &Extent) -> R<u64> {
        let at = axis_item(self.w, "", &e.at)?;
        let [x, y] = e.size;
        self.add("PLANAR_BOX", vec![s(""), real(x), real(y), r(at)])
    }

    fn placeholder(&mut self, name: &str, p: &Placeholder) -> R<u64> {
        let mut elements = vec![axis_item(self.w, "", &p.at)?];
        if let Some(e) = &p.extent {
            elements.push(self.boxed(e)?);
        }
        let set = self.add("GEOMETRIC_SET", vec![s(&p.presents), refs(&elements)])?;
        let style = self.look(&Look::default(), false, false)?;
        let role = match p.role {
            Role::Gps => "GPS_DATA",
            Role::Text => "ANNOTATION_TEXT",
        };
        let mut params = vec![
            s(name),
            refs(&[style]),
            r(set),
            Param::Enum(role.into()),
            real(p.line_spacing),
        ];
        if p.leaders.is_empty() {
            return self.add("ANNOTATION_PLACEHOLDER_OCCURRENCE", params);
        }
        let mut leaders: Vec<u64> = Vec::with_capacity(p.leaders.len());
        for l in &p.leaders {
            let beside = match l.to {
                LeaderTo::Beside(k, _) => leaders.get(k).copied(),
                _ => None,
            };
            leaders.push(self.leader(l, beside)?);
        }
        params.push(refs(&leaders));
        self.add("ANNOTATION_PLACEHOLDER_OCCURRENCE_WITH_LEADER_LINE", params)
    }

    fn leader(&mut self, l: &Leader, beside: Option<u64>) -> R<u64> {
        let face = match l.to {
            LeaderTo::Annotation => None,
            LeaderTo::Face(on) | LeaderTo::Beside(_, on) => entities(self.cx.at, on)
                .ok()
                .and_then(|e| e.first().map(|e| e.1)),
        };
        let mut points = Vec::with_capacity(l.points.len());
        for (k, (at, symbol)) in l.points.iter().enumerate() {
            let mut params = vec![
                s(""),
                Param::List(at.to_array().map(real).to_vec()),
                Param::Enum(Symbol::word(*symbol).to_owned()),
            ];
            let on = face.filter(|_| k + 1 == l.points.len());
            params.extend(on.map(r));
            let name = if on.is_some() {
                "APLL_POINT_WITH_SURFACE"
            } else {
                "APLL_POINT"
            };
            points.push(self.add(name, params)?);
        }
        let mut params = vec![s(""), refs(&points)];
        params.extend(beside.map(r));
        self.add(
            match l.to {
                LeaderTo::Face(_) => "ANNOTATION_TO_MODEL_LEADER_LINE",
                LeaderTo::Annotation => "ANNOTATION_TO_ANNOTATION_LEADER_LINE",
                LeaderTo::Beside(..) => "AUXILIARY_LEADER_LINE",
            },
            params,
        )
    }

    /// The links of a callout, each definition once (§7.3); the first record's through the
    /// placeholder, which the schema allows one such link.
    fn links(&mut self, c: &CalloutOut<'_>, global: u64) -> R<()> {
        const RECORD: &str = "PMI representation to presentation link";
        let mut placeholder = c.placeholder;
        let mut seen = BTreeSet::new();
        for a in &c.of.about {
            let (name, definition, placed) = match a {
                About::Record(rec) => {
                    let Some(out) = self.cx.record(*rec) else {
                        continue;
                    };
                    match placeholder.take() {
                        Some(p) => (RECORD, out.placed, Some(p)),
                        None => (RECORD, out.drawn, None),
                    }
                }
                About::Items(items) => {
                    let mut named = Vec::new();
                    for on in items {
                        named.extend(entities(self.cx.at, *on).unwrap_or_default());
                    }
                    let aspect = self.add(
                        "SHAPE_ASPECT",
                        vec![s(""), Param::Unset, r(self.cx.at.pds), flag(true)],
                    )?;
                    write_usages(self.w, aspect, named)?;
                    ("", aspect, None)
                }
                About::Part => ("", self.cx.at.pds, None),
            };
            if !seen.insert(definition) {
                continue;
            }
            let mut params = vec![s(name), s(""), r(definition), r(global), r(c.entity)];
            params.extend(placed.map(r));
            self.add(
                if placed.is_some() {
                    "DRAUGHTING_MODEL_ITEM_ASSOCIATION_WITH_PLACEHOLDER"
                } else {
                    "DRAUGHTING_MODEL_ITEM_ASSOCIATION"
                },
                params,
            )?;
        }
        Ok(())
    }

    fn view(&mut self, v: &View, done: &BTreeMap<usize, CalloutOut<'_>>, global: u64) -> R<()> {
        let camera = self.camera(v)?;
        let mut items = vec![camera];
        items.extend(self.shape()?);
        let shown: BTreeSet<usize> = v.callouts.iter().copied().collect();
        let shown: Vec<&CalloutOut<'_>> = shown.iter().filter_map(|k| done.get(k)).collect();
        items.extend(shown.iter().map(|c| c.entity));
        let model = self.w.add_distinct(Instance::complex(vec![
            P21Record::new("CHARACTERIZED_OBJECT", vec![Param::Derived, Param::Derived]),
            P21Record::new("CHARACTERIZED_REPRESENTATION", vec![]),
            P21Record::new("DRAUGHTING_MODEL", vec![]),
            P21Record::new(
                "REPRESENTATION",
                vec![s(&v.name), refs(&items), r(self.cx.at.ctx)],
            ),
        ]))?;
        self.add(
            "MECHANICAL_DESIGN_AND_DRAUGHTING_RELATIONSHIP",
            vec![s(""), s(""), r(model), r(global)],
        )?;
        let named = if self.cx.edition < NAMED_VIEWS {
            None
        } else if v.default {
            // As a shape aspect too: its name, no description, the part, `product_definitional`
            // derived.
            Some(self.add(
                "DEFAULT_MODEL_GEOMETRIC_VIEW",
                vec![
                    s(&v.name),
                    Param::Unset,
                    r(camera),
                    r(model),
                    s(&v.name),
                    Param::Unset,
                    r(self.cx.at.pds),
                    Param::Derived,
                ],
            )?)
        } else {
            Some(self.add(
                "MODEL_GEOMETRIC_VIEW",
                vec![s(&v.name), Param::Unset, r(camera), r(model)],
            )?)
        };
        if !self.cx.counts {
            return Ok(());
        }
        let of = |kind| shown.iter().filter(|c| shows(c.of) == kind).count();
        let figures = [
            (Count::Annotations, shown.len()),
            (Count::Tolerances, of(Shows::Tolerance)),
            (Count::Dimensions, of(Shows::Dimension)),
            (Count::Datums, of(Shows::Datum)),
            (Count::Others, of(Shows::Other)),
        ];
        let mut stated = Vec::with_capacity(figures.len());
        for (what, n) in figures {
            stated.push(self.figure(what, n)?);
        }
        self.property(model, &stated)?;
        if let (Some(named), Some(scale)) = (named, v.at.scale()) {
            let scale = self.add(
                "REAL_REPRESENTATION_ITEM",
                vec![s("saved view scale"), real(scale)],
            )?;
            self.property(named, &[scale])?;
        }
        Ok(())
    }

    fn camera(&mut self, v: &View) -> R<u64> {
        let c = &v.at;
        let eye = p42::point(self.w, [0.0; 3])?;
        let [x, y] = c.window.corner;
        // The window is not turned (§9.4.2.6), and as far as the view plane (WR2).
        let corner = p42::point(self.w, [x, y, c.distance])?;
        let corner = self.add(
            "AXIS2_PLACEMENT_3D",
            vec![s(""), r(corner), Param::Unset, Param::Unset],
        )?;
        let [width, height] = c.window.size;
        let window = self.add(
            "PLANAR_BOX",
            vec![s(""), real(width), real(height), r(corner)],
        )?;
        let projection = match c.projection {
            Projection::Parallel => "PARALLEL",
            Projection::Central => "CENTRAL",
        };
        let volume = self.add(
            "VIEW_VOLUME",
            vec![
                Param::Enum(projection.into()),
                r(eye),
                real(c.distance),
                real(c.front.unwrap_or(0.0)),
                flag(c.front.is_some()),
                real(c.back.unwrap_or(0.0)),
                flag(c.back.is_some()),
                flag(c.sides),
                r(window),
            ],
        )?;
        let at = axis_item(self.w, "", &c.at)?;
        let mut params = vec![s(&v.name), r(at), r(volume)];
        let Some(section) = &v.section else {
            return self.add("CAMERA_MODEL_D3", params);
        };
        // The camera's own elements are an intersection.
        let parts = match flat(section) {
            Section::Intersection(of) => self.sections(&of)?,
            one => vec![self.section(&one)?],
        };
        params.push(refs(&parts));
        self.add("CAMERA_MODEL_D3_MULTI_CLIPPING", params)
    }

    fn sections(&mut self, of: &[Section]) -> R<Vec<u64>> {
        of.iter().map(|s| self.section(s)).collect()
    }

    /// One element of a section that is [`flat`].
    fn section(&mut self, of: &Section) -> R<u64> {
        let (name, of) = match of {
            Section::Plane(f) => {
                let at = p42::placement(self.w, &placement(f))?;
                return self.add("PLANE", vec![s(""), r(at)]);
            }
            Section::Union(of) => ("CAMERA_MODEL_D3_MULTI_CLIPPING_UNION", of),
            Section::Intersection(of) => ("CAMERA_MODEL_D3_MULTI_CLIPPING_INTERSECTION", of),
        };
        let of = self.sections(of)?;
        self.add(name, vec![s(""), refs(&of)])
    }

    fn figure(&mut self, of: Count, n: usize) -> R<u64> {
        // The practice writes an integer item's value as a real (§10.1).
        self.add("INTEGER_REPRESENTATION_ITEM", vec![s(of.name()), count(n)])
    }

    /// A `pmi validation property` of `of` with the figures `items`.
    fn property(&mut self, of: u64, items: &[u64]) -> R<()> {
        let property = self.add(
            "PROPERTY_DEFINITION",
            vec![s("pmi validation property"), s(""), r(of)],
        )?;
        let rep = self.add(
            "REPRESENTATION",
            vec![s(""), refs(items), r(self.cx.at.ctx)],
        )?;
        self.add(
            "PROPERTY_DEFINITION_REPRESENTATION",
            vec![r(property), r(rep)],
        )?;
        Ok(())
    }
}

fn kept<'a, T>(all: &'a [T], keep: &'a [bool]) -> impl Iterator<Item = (usize, &'a T)> {
    all.iter()
        .enumerate()
        .zip(keep)
        .filter(|(_, keep)| **keep)
        .map(|(x, _)| x)
}

/// What a callout shows, as [`crate::callouts::Callout::shows`] reads it.
fn shows(c: &Callout) -> Shows {
    let drawn = c.drawings.iter().map(|d| &d.presents);
    drawn
        .chain(c.placeholder.iter().map(|p| &p.presents))
        .find(|p| !p.is_empty())
        .map_or(Shows::Other, |p| Shows::of(p))
}

/// `of` with no union in a union, no intersection in an intersection and none of one element: the
/// file's have two or more, of the other kind or planes.
fn flat(of: &Section) -> Section {
    let (list, union) = match of {
        Section::Plane(f) => return Section::Plane(*f),
        Section::Union(l) => (l, true),
        Section::Intersection(l) => (l, false),
    };
    let mut out = Vec::new();
    for s in list {
        match flat(s) {
            Section::Union(l) if union => out.extend(l),
            Section::Intersection(l) if !union => out.extend(l),
            s => out.push(s),
        }
    }
    match (out.len(), out.pop()) {
        (1, Some(one)) => one,
        (_, last) => {
            out.extend(last);
            if union {
                Section::Union(out)
            } else {
                Section::Intersection(out)
            }
        }
    }
}

fn start(s: &Stroke) -> Point3 {
    match s {
        Stroke::Line(l) => l.first().copied().unwrap_or(Point3::ORIGIN),
        Stroke::Arc(a) => a.point(0.0),
    }
}

fn end(s: &Stroke) -> Point3 {
    match s {
        Stroke::Line(l) => l.last().copied().unwrap_or(Point3::ORIGIN),
        Stroke::Arc(a) => a.point(1.0),
    }
}

/// A stroke as its curve; an arc that is no whole circle is trimmed at its two angles.
fn curve(stroke: &Stroke) -> Curve {
    match stroke {
        Stroke::Line(points) => Curve::Polyline(points.iter().map(|p| p.to_array()).collect()),
        Stroke::Arc(a) => {
            let Arc {
                at,
                radius,
                start,
                sweep,
            } = *a;
            let circle = Curve::Circle {
                position: placement(&at),
                radius,
            };
            if start == 0.0 && sweep >= core::f64::consts::TAU {
                return circle;
            }
            let trim = |angle: f64, t: f64| {
                vec![Trim::Point(a.point(t).to_array()), Trim::Parameter(angle)]
            };
            Curve::Trimmed {
                basis: circle.into(),
                trim_1: trim(start, 0.0),
                trim_2: trim(start + sweep, 1.0),
                sense: true,
                preference: TrimPreference::Parameter,
            }
        }
    }
}
