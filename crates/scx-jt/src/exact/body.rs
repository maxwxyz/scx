// Written for solidcorex. Apache-2.0.
//! The bodies of an XT stream as a [`Model`] (§F.3.3 to §F.3.5).
//!
//! Every chain and ring in the stream is hostile: each face, loop, fin, shell and region is
//! taken once, and one met again refuses the stream.

use core::f64::consts::{PI, TAU};
use std::collections::BTreeSet;
use std::sync::Arc;

use scx_cadir_model::{
    Body, BodyKind, Boundary, Coedge, Curve, CurveCarrier, Edge, EdgeCarrier, Face, FaceLoops,
    Frame, LengthUnit, Loop, Model, NurbsCurve, NurbsSurface, Region, Sense, Shell, Surface,
    SurfaceCarrier, Vertex,
};
use scx_num::fmath;

use crate::error::{JtError, Limit, Unsupported};
use crate::exact::Exact;
use crate::exact::layout::kind;
use crate::exact::nodes::{Node, Nodes, to_pointer};
use crate::graph::Map;
use crate::unit::Unit;

type P = [f64; 3];

const CURVES: &[u16] = &[
    kind::LINE,
    kind::CIRCLE,
    kind::ELLIPSE,
    kind::INTERSECTION,
    kind::FOREIGN_CURVE,
    kind::TRIMMED,
    kind::B_CURVE,
    kind::SURFACE_CURVE,
    kind::POLYLINE,
];
const SURFACES: &[u16] = &[
    kind::PLANE,
    kind::CYLINDER,
    kind::CONE,
    kind::SPHERE,
    kind::TORUS,
    kind::BLEND,
    kind::BLEND_BOUND,
    kind::OFFSET,
    kind::SWEPT,
    kind::SPUN,
    kind::FOREIGN_SURFACE,
    kind::B_SURFACE,
    kind::MESH,
];
/// The number of the attribute that scales a part by a power of ten (§F.3.7.13).
const SCALE_FACTOR: i64 = 8051;
/// The most fins looked at around an edge.
const FINS: usize = 1000;
/// The pieces an edge is cut into to see which way round a face lies.
const PIECES: usize = 16;

fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `p + a x + b y`.
fn along(p: P, a: f64, x: P, b: f64, y: P) -> P {
    let at = |i: usize| -> Option<f64> { Some(p.get(i)? + a * x.get(i)? + b * y.get(i)?) };
    [0, 1, 2].map(|i| at(i).unwrap_or(f64::NAN))
}

/// The bodies of a stream of `size` bytes, its lengths in `unit`.
pub(super) fn model(nodes: &Nodes, size: usize, unit: Unit) -> Result<Exact, JtError> {
    for attribute in nodes.all(kind::ATTRIBUTE) {
        let of = nodes.need(attribute, "definition", &[kind::ATTRIBUTE_KIND])?;
        if of.whole("type_id")? != SCALE_FACTOR {
            continue;
        }
        for value in attribute.wholes("fields")? {
            let Some(value) = to_pointer(*value) else {
                continue;
            };
            let values = nodes.node(value, &[kind::INTEGERS])?;
            if values.wholes("values")?.iter().any(|&x| x != 0) {
                return Err(Unsupported::ScaleFactor.into());
            }
        }
    }
    let mut build = Build {
        nodes,
        model: Model {
            units: match unit {
                Unit::Millimetre => LengthUnit::Millimetre,
                Unit::Centimetre => LengthUnit::Centimetre,
                Unit::Metre => LengthUnit::Metre,
                Unit::Inch => LengthUnit::Inch,
                Unit::Foot => LengthUnit::Foot,
                other => LengthUnit::Other {
                    name: other.file_name().to_owned(),
                    millimetres: other.mm(),
                },
            },
            tolerance: None,
            description: Vec::new(),
            bodies: Vec::new(),
            regions: Vec::new(),
            shells: Vec::new(),
            faces: Vec::new(),
            loops: Vec::new(),
            coedges: Vec::new(),
            edges: Vec::new(),
            vertices: Vec::new(),
            curves: Vec::new(),
            surfaces: Vec::new(),
        },
        taken: BTreeSet::new(),
        edges: Map::default(),
        curves: Map::default(),
        points: Map::default(),
        // Every number of a spline stands in the stream; knots may be shared.
        numbers: size / 2 + 1000,
    };
    let mut face_groups = Vec::new();
    for body in build.bodies()? {
        let mut faces = build.body(body)?;
        faces.sort_unstable();
        face_groups.extend(faces.into_iter().map(|(_, index)| face_id(index)));
    }
    Ok(Exact {
        model: build.model,
        face_groups,
    })
}

fn face_id(index: u32) -> String {
    format!("face {index}")
}

/// An edge of the model, and what is known of it.
#[derive(Clone, Debug)]
struct Known {
    id: String,
    /// The model's edge runs against the stream's.
    turned: bool,
    /// Points along the model's edge, both ends included.
    points: Vec<P>,
}

/// A shell read: its place in the model, and the box around what is known of it.
struct ShellRead {
    id: String,
    low: P,
    high: P,
}

/// A bound made for a face without one, and the centre and reach of the whole surface.
type Whole = (Option<Boundary>, Option<(P, f64)>);

struct Build<'n> {
    nodes: &'n Nodes,
    model: Model,
    /// The regions, shells, faces, loops, fins and surfaces met.
    taken: BTreeSet<u32>,
    edges: Map<u32, Known>,
    /// The curves already in the model.
    curves: Map<u32, Arc<CurveCarrier>>,
    /// The vertices already in the model, by their points.
    points: Map<u32, P>,
    /// How many numbers of splines may still be copied.
    numbers: usize,
}

impl<'n> Build<'n> {
    fn take(&mut self, node: &Node) -> Result<(), JtError> {
        if self.taken.insert(node.index) {
            Ok(())
        } else {
            Err(node.fault())
        }
    }

    /// The bodies: the first node, or those it lists.
    fn bodies(&self) -> Result<Vec<&'n Node>, JtError> {
        let roots = &[kind::BODY, kind::POINTERS, kind::PARTS];
        let mut root = self
            .nodes
            .node(1, roots)
            .map_err(|_| Unsupported::BodyKind)?;
        if root.kind == kind::BODY {
            return Ok(vec![root]);
        }
        let mut out = Vec::new();
        for _ in 0..self.nodes.len() {
            for index in root.wholes("entries")? {
                if let Some(index) = to_pointer(*index) {
                    let body = self.nodes.node(index, &[kind::BODY]);
                    out.push(body.map_err(|_| Unsupported::BodyKind)?);
                }
            }
            if root.kind == kind::PARTS {
                break;
            }
            match self.nodes.follow(root, "next_block", &[kind::POINTERS])? {
                Some(next) => root = next,
                None => break,
            }
        }
        Ok(out)
    }

    /// One body; its faces by their identifiers and numbers.
    fn body(&mut self, body: &Node) -> Result<Vec<(i64, u32)>, JtError> {
        self.take(body)?;
        let solid = match body.whole("body_type")? {
            1 => true,
            3 => false,
            _ => return Err(Unsupported::BodyKind.into()),
        };
        if let Some(t) = body.real_or_none("res_linear")?.filter(|&t| t > 0.0) {
            let known = self.model.tolerance.unwrap_or(0.0);
            self.model.tolerance = Some(known.max(t));
        }
        let id = format!("body {}", body.index);
        let mut regions = Vec::new();
        let mut faces = Vec::new();
        let mut next = self.nodes.follow(body, "region", &[kind::REGION])?;
        while let Some(region) = next {
            self.take(region)?;
            next = self.nodes.follow(region, "next", &[kind::REGION])?;
            let full = region.whole("type")? == i64::from(b'S');
            let mut shells = Vec::new();
            let mut shell = self.nodes.follow(region, "shell", &[kind::SHELL])?;
            let region_id = format!("region {}", region.index);
            while let Some(s) = shell {
                self.take(s)?;
                shell = self.nodes.follow(s, "next", &[kind::SHELL])?;
                let edge = s.pointer("edge")?;
                if edge.or(s.pointer("vertex")?).is_some() {
                    return Err(Unsupported::BodyKind.into());
                }
                // Each face has one shell behind it: the one that lists it here.
                if let Some(read) = self.shell(s, &region_id, &mut faces)? {
                    shells.push(read);
                }
            }
            if shells.is_empty() {
                continue;
            }
            if full != solid {
                return Err(Unsupported::BodyKind.into());
            }
            if solid {
                outer_first(&mut shells)?;
            }
            self.model.regions.push(Region {
                id: region_id.clone(),
                body: id.clone(),
                shells: shells.into_iter().map(|s| s.id).collect(),
            });
            regions.push(region_id);
        }
        let kind = if solid {
            BodyKind::Solid
        } else {
            BodyKind::Sheet
        };
        self.model.bodies.push(Body {
            id,
            name: None,
            kind,
            regions,
            placement: None,
        });
        Ok(faces)
    }

    /// The faces a shell is behind; `None` for none.
    fn shell(
        &mut self,
        shell: &Node,
        region: &str,
        all: &mut Vec<(i64, u32)>,
    ) -> Result<Option<ShellRead>, JtError> {
        let id = format!("shell {}", shell.index);
        let mut faces = Vec::new();
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        let mut next = self.nodes.follow(shell, "face", &[kind::FACE])?;
        while let Some(face) = next {
            self.take(face)?;
            next = self.nodes.follow(face, "next", &[kind::FACE])?;
            for p in self.face(face, &id)? {
                for ((l, h), x) in low.iter_mut().zip(&mut high).zip(p) {
                    *l = l.min(x);
                    *h = h.max(x);
                }
            }
            all.push((face.whole("node_id")?, face.index));
            faces.push(face_id(face.index));
        }
        if faces.is_empty() {
            return Ok(None);
        }
        self.model.shells.push(Shell {
            id: id.clone(),
            region: region.to_owned(),
            faces,
            wire_edges: Vec::new(),
            free_vertices: Vec::new(),
        });
        Ok(Some(ShellRead { id, low, high }))
    }

    /// One face; some points of it.
    fn face(&mut self, face: &Node, shell: &str) -> Result<Vec<P>, JtError> {
        let id = face_id(face.index);
        let surface = self.nodes.need(face, "surface", SURFACES)?;
        let mut loops = Vec::new();
        let mut rings: Vec<Vec<P>> = Vec::new();
        let mut next = self.nodes.follow(face, "loop", &[kind::LOOP])?;
        while let Some(l) = next {
            self.take(l)?;
            next = self.nodes.follow(l, "next", &[kind::LOOP])?;
            let loop_id = format!("loop {}", l.index);
            let (boundary, points) = self.ring(l, &loop_id)?;
            self.model.loops.push(Loop {
                id: loop_id.clone(),
                face: id.clone(),
                boundary,
            });
            loops.push(loop_id);
            rings.push(points);
        }
        let with = face.is_with("sense")? == surface.is_with("sense")?;
        let out = if surface.kind == kind::CONE {
            // The description's cone has its natural normal towards the axis, the model's away
            // from it. The loops, which run with the face on their left, settle it either way.
            cone_faces_out(surface, &rings)?.unwrap_or(!with)
        } else {
            with
        };
        let mut points: Vec<P> = rings.into_iter().flatten().collect();
        if loops.is_empty() {
            let (boundary, reach) = match surface.kind {
                kind::SPHERE => self.pole(surface, &id)?,
                kind::TORUS if surface.real("major_radius")? > 0.0 => {
                    self.seams(surface, &id, out)?
                }
                _ => (None, None),
            };
            if let Some(boundary) = boundary {
                let loop_id = format!("loop of {id}");
                self.model.loops.push(Loop {
                    id: loop_id.clone(),
                    face: id.clone(),
                    boundary,
                });
                loops.push(loop_id);
            }
            if let Some((centre, reach)) = reach {
                points.push(centre.map(|x| x - reach));
                points.push(centre.map(|x| x + reach));
            }
        }
        let surface = self.surface(surface)?;
        self.model.faces.push(Face {
            id,
            shell: shell.to_owned(),
            surface,
            sense: sense(out),
            loops: FaceLoops::Unspecified(loops),
            tolerance: None,
        });
        Ok(points)
    }

    /// The bound of a whole ball, which the stream has none for: the vertex at its pole. With it
    /// the ball's centre and radius.
    fn pole(&mut self, ball: &Node, face: &str) -> Result<Whole, JtError> {
        let (centre, radius) = (ball.vector("centre")?, ball.real("radius")?);
        let point = along(centre, radius, ball.vector("axis")?, 0.0, [0.0; 3]);
        let vertex = self.new_vertex(format!("pole of {face}"), point);
        Ok((Some(Boundary::Vertex(vertex)), Some((centre, radius))))
    }

    /// The bound of a whole ring, which the stream has none for: its outer circle and a circle
    /// of its tube, each passed both ways. With it the ring's centre and reach.
    fn seams(&mut self, ring: &Node, face: &str, out: bool) -> Result<Whole, JtError> {
        let (centre, axis) = (ring.vector("centre")?, ring.vector("axis")?);
        let x = ring.vector("x_axis")?;
        let (major, minor) = (ring.real("major_radius")?, ring.real("minor_radius")?);
        let reach = major + minor;
        let point = along(centre, reach, x, 0.0, [0.0; 3]);
        let vertex = self.new_vertex(format!("seams' vertex of {face}"), point);
        // Around the axis; then around the tube, from the outside up along the axis.
        let circles = [
            ("outer circle", centre, axis, reach),
            (
                "tube circle",
                along(centre, major, x, 0.0, [0.0; 3]),
                cross(x, axis),
                minor,
            ),
        ];
        let edges = circles.map(|(name, origin, axis, radius)| {
            let id = format!("{name} of {face}");
            let curve = format!("curve of {id}");
            self.model.curves.push(Curve {
                id: curve.clone(),
                carrier: CurveCarrier::Circle {
                    frame: Frame { origin, axis, x },
                    radius,
                },
            });
            self.model.edges.push(Edge {
                id: id.clone(),
                carrier: EdgeCarrier::Curve(curve),
                start: vertex.clone(),
                end: vertex.clone(),
                tolerance: None,
            });
            id
        });
        let [outer, tube] = &edges;
        let mut uses = [(outer, true), (tube, true), (outer, false), (tube, false)];
        if !out {
            uses = [(tube, true), (outer, true), (tube, false), (outer, false)];
        }
        let coedges = uses.map(|(edge, with)| {
            let way = if with { "along" } else { "against" };
            let id = format!("{way} {edge}");
            self.model.coedges.push(Coedge {
                id: id.clone(),
                owner_loop: format!("loop of {face}"),
                edge: edge.clone(),
                sense: sense(with),
                pcurve: None,
            });
            id
        });
        let boundary = Boundary::Ring(coedges.to_vec());
        Ok((Some(boundary), Some((centre, reach))))
    }

    /// Add a vertex the stream does not have.
    fn new_vertex(&mut self, id: String, point: P) -> String {
        self.model.vertices.push(Vertex {
            id: id.clone(),
            point,
            tolerance: None,
        });
        id
    }

    /// One loop's fins in order, and points along them.
    fn ring(&mut self, l: &Node, id: &str) -> Result<(Boundary, Vec<P>), JtError> {
        let first = self.nodes.need(l, "fin", &[kind::FIN])?;
        let mut fin = first;
        let mut coedges = Vec::new();
        let mut points = Vec::new();
        loop {
            self.take(fin)?;
            let Some(edge) = self.nodes.follow(fin, "edge", &[kind::EDGE])? else {
                // A loop that is one vertex.
                let vertex = self.nodes.need(fin, "vertex", &[kind::VERTEX])?;
                if !coedges.is_empty() {
                    return Err(fin.fault());
                }
                let (vertex, p) = self.vertex(vertex)?;
                return Ok((Boundary::Vertex(vertex), vec![p]));
            };
            let edge = self.edge(edge)?;
            let with = fin.is_with("sense")? != edge.turned;
            if with {
                points.extend(&edge.points);
            } else {
                points.extend(edge.points.iter().rev());
            }
            let coedge = format!("fin {}", fin.index);
            let edge = edge.id.clone();
            self.model.coedges.push(Coedge {
                id: coedge.clone(),
                owner_loop: id.to_owned(),
                edge,
                sense: sense(with),
                pcurve: None,
            });
            coedges.push(coedge);
            fin = self.nodes.need(fin, "forward", &[kind::FIN])?;
            if fin.index == first.index {
                return Ok((Boundary::Ring(coedges), points));
            }
        }
    }

    fn vertex(&mut self, vertex: &Node) -> Result<(String, P), JtError> {
        let id = format!("vertex {}", vertex.index);
        if let Some(&p) = self.points.get(&vertex.index) {
            return Ok((id, p));
        }
        let point = self.nodes.need(vertex, "point", &[kind::POINT])?;
        let point = point.vector("pvec")?;
        self.points.insert(vertex.index, point);
        self.model.vertices.push(Vertex {
            id: id.clone(),
            point,
            tolerance: vertex.real_or_none("tolerance")?,
        });
        Ok((id, point))
    }

    /// The vertices an edge starts and ends at: its fins' forward vertices, the end from the
    /// one that runs with it (§F.3.5, "Dummy fins").
    fn ends(&self, edge: &Node) -> Result<[Option<&'n Node>; 2], JtError> {
        let mut found = [None; 2];
        let first = self.nodes.need(edge, "fin", &[kind::FIN])?;
        let mut fin = first;
        for _ in 0..FINS {
            let [start, end] = &mut found;
            let slot = if fin.is_with("sense")? { end } else { start };
            slot.get_or_insert(fin);
            if let [Some(start), Some(end)] = found {
                let vertex = |f: &Node| self.nodes.follow(f, "vertex", &[kind::VERTEX]);
                return Ok([vertex(start)?, vertex(end)?]);
            }
            fin = self.nodes.need(fin, "other", &[kind::FIN])?;
            if fin.index == first.index {
                break;
            }
        }
        Err(edge.fault())
    }

    fn edge(&mut self, edge: &Node) -> Result<&Known, JtError> {
        if !self.edges.contains_key(&edge.index) {
            let made = self.new_edge(edge)?;
            self.edges.insert(edge.index, made);
        }
        self.edges.get(&edge.index).ok_or_else(|| edge.fault())
    }

    fn new_edge(&mut self, edge: &Node) -> Result<Known, JtError> {
        let id = format!("edge {}", edge.index);
        let ends = self.ends(edge)?;
        let mut turned = false;
        let mut span = None;
        let mut curve = self.nodes.follow(edge, "curve", CURVES)?;
        if let Some(piece) = curve.filter(|c| c.kind == kind::TRIMMED) {
            // The piece runs with the edge, and its basis curve's sense says how the
            // parameters run.
            let (a, b) = (piece.real("parm_1")?, piece.real("parm_2")?);
            span = Some([a.min(b), a.max(b)]);
            curve = Some(self.nodes.need(piece, "basis_curve", CURVES)?);
        }
        let (curve_id, carrier) = if let Some(curve) = curve {
            turned = !curve.is_with("sense")?;
            self.curve(curve)?
        } else {
            // A tolerant edge has a curve on each of its faces instead.
            let id = format!("curve of {id}");
            let carrier = other_curve("tolerant edge");
            self.model.curves.push(Curve {
                id: id.clone(),
                carrier: carrier.clone(),
            });
            (id, Arc::new(carrier))
        };
        let (start, end) = match ends {
            [Some(a), Some(b)] => {
                let (a, b) = (self.vertex(a)?, self.vertex(b)?);
                if turned { (b, a) } else { (a, b) }
            }
            // A closed edge has no vertex; the model's gets one where its curve starts.
            [None, None] => {
                let from = span.or_else(|| domain(&carrier)).map(|[a, _]| a);
                let point = from.and_then(|t| point_at(&carrier, t)).unwrap_or([0.0; 3]);
                let vertex = self.new_vertex(format!("vertex of {id}"), point);
                ((vertex.clone(), point), (vertex, point))
            }
            _ => return Err(edge.fault()),
        };
        let points = samples(&carrier, span, start.1, end.1);
        self.model.edges.push(Edge {
            id: id.clone(),
            carrier: match span {
                Some(interval) => EdgeCarrier::Bounded {
                    curve: curve_id,
                    interval,
                },
                None => EdgeCarrier::Curve(curve_id),
            },
            start: start.0,
            end: end.0,
            tolerance: edge.real_or_none("tolerance")?,
        });
        Ok(Known { id, turned, points })
    }

    // ---- Geometry ----

    fn curve(&mut self, c: &Node) -> Result<(String, Arc<CurveCarrier>), JtError> {
        let id = format!("curve {}", c.index);
        if let Some(known) = self.curves.get(&c.index) {
            return Ok((id, Arc::clone(known)));
        }
        let frame = |axis: &str| -> Result<Frame, JtError> {
            Ok(Frame {
                origin: c.vector("centre")?,
                axis: c.vector(axis)?,
                x: c.vector("x_axis")?,
            })
        };
        let carrier = match c.kind {
            kind::LINE => CurveCarrier::Line {
                origin: c.vector("pvec")?,
                direction: c.vector("direction")?,
            },
            kind::CIRCLE => CurveCarrier::Circle {
                frame: frame("normal")?,
                radius: c.real("radius")?,
            },
            kind::ELLIPSE => CurveCarrier::Ellipse {
                frame: frame("normal")?,
                major: c.real("major_radius")?,
                minor: c.real("minor_radius")?,
            },
            kind::B_CURVE => CurveCarrier::Nurbs(self.spline_curve(c)?),
            kind::INTERSECTION => other_curve("intersection of two surfaces"),
            kind::SURFACE_CURVE => other_curve("curve on a surface"),
            kind::POLYLINE => other_curve("polyline"),
            kind::TRIMMED => other_curve("piece of a piece of a curve"),
            _ => other_curve("foreign curve"),
        };
        self.model.curves.push(Curve {
            id: id.clone(),
            carrier: carrier.clone(),
        });
        let carrier = Arc::new(carrier);
        self.curves.insert(c.index, Arc::clone(&carrier));
        Ok((id, carrier))
    }

    fn surface(&mut self, s: &Node) -> Result<String, JtError> {
        let id = format!("surface {}", s.index);
        if !self.taken.insert(s.index) {
            return Ok(id);
        }
        let frame = |origin: &str, axis: &str| -> Result<Frame, JtError> {
            Ok(Frame {
                origin: s.vector(origin)?,
                axis: s.vector(axis)?,
                x: s.vector("x_axis")?,
            })
        };
        let other = |name: &str| SurfaceCarrier::Other {
            kind: name.to_owned(),
        };
        let carrier = match s.kind {
            kind::PLANE => SurfaceCarrier::Plane {
                frame: frame("pvec", "normal")?,
            },
            kind::CYLINDER => SurfaceCarrier::Cylinder {
                frame: frame("pvec", "axis")?,
                radius: s.real("radius")?,
            },
            kind::CONE => {
                // The stream's axis points away from the half in use, the model's into it.
                let mut frame = frame("pvec", "axis")?;
                frame.axis = frame.axis.map(|x| -x);
                SurfaceCarrier::Cone {
                    frame,
                    radius: s.real("radius")?,
                    half_angle: fmath::atan2(s.real("sin_half_angle")?, s.real("cos_half_angle")?),
                }
            }
            kind::SPHERE => SurfaceCarrier::Sphere {
                frame: frame("centre", "axis")?,
                radius: s.real("radius")?,
            },
            // A ring whose tube centres' radius is negative is the inside of a ring that cuts
            // itself.
            kind::TORUS if s.real("major_radius")? <= 0.0 => other("lemon"),
            kind::TORUS => SurfaceCarrier::Torus {
                frame: frame("centre", "axis")?,
                major: s.real("major_radius")?,
                minor: s.real("minor_radius")?,
            },
            kind::B_SURFACE => SurfaceCarrier::Nurbs(self.spline_surface(s)?),
            kind::BLEND => other("rolling-ball blend"),
            kind::BLEND_BOUND => other("boundary of a blend"),
            kind::OFFSET => other("offset surface"),
            kind::SWEPT => other("swept surface"),
            kind::SPUN => other("spun surface"),
            kind::MESH => other("mesh"),
            _ => other("foreign surface"),
        };
        self.model.surfaces.push(Surface {
            id: id.clone(),
            carrier,
        });
        Ok(id)
    }

    /// `n` control points of `width` numbers each: the points, and the weights they are
    /// multiplied by where the spline is rational.
    fn control(
        &mut self,
        from: &Node,
        n: usize,
        rational: bool,
    ) -> Result<(Vec<P>, Option<Vec<f64>>), JtError> {
        let width = if rational { 4 } else { 3 };
        let all = self
            .nodes
            .need(from, "bspline_vertices", &[kind::VERTICES])?;
        let all = all.reals("vertices")?;
        let stated = usize::try_from(from.whole("vertex_dim")?).ok();
        if stated != Some(width) || n.checked_mul(width) != Some(all.len()) {
            return Err(from.fault());
        }
        self.spend(all.len())?;
        let mut points = Vec::with_capacity(n);
        let mut weights = Vec::new();
        for row in all.chunks_exact(width) {
            let &[x, y, z, ref w @ ..] = row else {
                return Err(from.fault());
            };
            let w = w.first().copied();
            let by = w.unwrap_or(1.0);
            let p = [x / by, y / by, z / by];
            if by <= 0.0 || !by.is_finite() || !p.iter().all(|x| x.is_finite()) {
                return Err(from.fault());
            }
            points.push(p);
            weights.extend(w);
        }
        Ok((points, rational.then_some(weights)))
    }

    fn spend(&mut self, n: usize) -> Result<(), JtError> {
        self.numbers = self.numbers.checked_sub(n).ok_or(Limit::Elements)?;
        Ok(())
    }

    /// A knot vector with each knot as often as it counts, for `n` control points.
    fn knots(
        &mut self,
        from: &Node,
        [set, times]: [&str; 2],
        n: usize,
        degree: u32,
    ) -> Result<Vec<f64>, JtError> {
        let set = self.nodes.need(from, set, &[kind::KNOTS])?.reals("knots")?;
        let times = self.nodes.need(from, times, &[kind::MULTIPLICITIES])?;
        let times = times.wholes("mult")?;
        let want = n + degree as usize + 1;
        self.spend(want)?;
        let mut out = Vec::new();
        for (&knot, &times) in set.iter().zip(times) {
            let times = usize::try_from(times).map_err(|_| from.fault())?;
            if times > want - out.len() || !knot.is_finite() {
                return Err(from.fault());
            }
            out.extend(core::iter::repeat_n(knot, times));
        }
        if set.len() != times.len() || out.len() != want || !out.is_sorted() {
            return Err(from.fault());
        }
        Ok(out)
    }

    fn spline_curve(&mut self, c: &Node) -> Result<NurbsCurve, JtError> {
        let s = self.nodes.need(c, "nurbs", &[kind::NURBS_CURVE])?;
        let degree = degree(s, "degree")?;
        let n = count(s, "n_vertices", degree)?;
        let (points, weights) = self.control(s, n, s.whole("rational")? != 0)?;
        Ok(NurbsCurve {
            degree,
            knots: self.knots(s, ["knots", "knot_mult"], n, degree)?,
            points,
            weights,
            periodic: s.whole("periodic")? != 0,
        })
    }

    fn spline_surface(&mut self, b: &Node) -> Result<NurbsSurface, JtError> {
        let s = self.nodes.need(b, "nurbs", &[kind::NURBS_SURFACE])?;
        let (u_degree, v_degree) = (degree(s, "u_degree")?, degree(s, "v_degree")?);
        let nu = count(s, "n_u_vertices", u_degree)?;
        let nv = count(s, "n_v_vertices", v_degree)?;
        let n = nu.checked_mul(nv).ok_or_else(|| s.fault())?;
        let (points, weights) = self.control(s, n, s.whole("rational")? != 0)?;
        // The reference does not say which index runs first; v is taken to.
        let rows = |xs: Vec<f64>| xs.chunks(nv).map(<[f64]>::to_vec).collect();
        Ok(NurbsSurface {
            u_degree,
            v_degree,
            u_knots: self.knots(s, ["u_knots", "u_knot_mult"], nu, u_degree)?,
            v_knots: self.knots(s, ["v_knots", "v_knot_mult"], nv, v_degree)?,
            points: points.chunks(nv).map(<[P]>::to_vec).collect(),
            weights: weights.map(rows),
            u_periodic: s.whole("u_periodic")? != 0,
            v_periodic: s.whole("v_periodic")? != 0,
        })
    }
}

const fn sense(with: bool) -> Sense {
    if with {
        Sense::Forward
    } else {
        Sense::Reversed
    }
}

fn other_curve(name: &str) -> CurveCarrier {
    CurveCarrier::Other {
        kind: name.to_owned(),
    }
}

fn degree(s: &Node, name: &str) -> Result<u32, JtError> {
    u32::try_from(s.whole(name)?)
        .ok()
        .filter(|d| (1..=64).contains(d))
        .ok_or_else(|| s.fault())
}

/// A count of control points, more than the degree.
fn count(s: &Node, name: &str, degree: u32) -> Result<usize, JtError> {
    usize::try_from(s.whole(name)?)
        .ok()
        .filter(|&n| n > degree as usize)
        .ok_or_else(|| s.fault())
}

/// Put the shell that holds the others first: the reference has them in no order.
fn outer_first(shells: &mut [ShellRead]) -> Result<(), JtError> {
    let holds = |a: &ShellRead, b: &ShellRead| {
        let below = a.low.iter().zip(&b.low).all(|(x, y)| x <= y);
        below && a.high.iter().zip(&b.high).all(|(x, y)| x >= y)
    };
    let outer = (0..shells.len())
        .find(|&i| {
            shells
                .get(i)
                .is_some_and(|a| shells.iter().all(|b| holds(a, b)))
        })
        .ok_or(Unsupported::Shells)?;
    shells.swap(0, outer);
    Ok(())
}

/// Whether a cone's face has its normal away from the axis, by its loops; `None` where they do
/// not say.
///
/// With `t` the angle about the axis and `h` the height along it from the tip, `(t, h)` runs
/// counter-clockwise seen from outside, and a loop has its face on its left. So the loops' area
/// `-∮ h dt` is positive for a normal that points outwards. Taken from the tip, the sum holds
/// too for loops that go round the axis, two of them or one below the tip.
fn cone_faces_out(cone: &Node, loops: &[Vec<P>]) -> Result<Option<bool>, JtError> {
    let (origin, axis) = (cone.vector("pvec")?, cone.vector("axis")?);
    let x = cone.vector("x_axis")?;
    let y = cross(axis, x);
    let slope = cone.real("sin_half_angle")? / cone.real("cos_half_angle")?;
    let tip = cone.real("radius")? / slope;
    let place = |p: P| {
        let d = less(p, origin);
        let (a, b) = (dot(d, x), dot(d, y));
        // The angle means nothing at the tip, where the height is nothing too.
        let angle = (a != 0.0 || b != 0.0).then(|| fmath::atan2(b, a));
        (angle, dot(d, axis) - tip)
    };
    let (mut area, mut size) = (0.0, 0.0_f64);
    for points in loops {
        let places: Vec<_> = points.iter().map(|&p| place(p)).collect();
        for (&(a, h), &(b, k)) in places.iter().zip(places.iter().cycle().skip(1)) {
            if let (Some(a), Some(b)) = (a, b) {
                let mut turn = b - a;
                if turn > PI {
                    turn -= TAU;
                } else if turn < -PI {
                    turn += TAU;
                }
                area -= turn * (h + k) / 2.0;
                size = size.max(h.abs());
            }
        }
    }
    Ok((area.abs() > 1e-6 * size).then_some(area > 0.0))
}

// ---- Points on curves ----

/// The parameters of a whole closed curve or spline.
fn domain(c: &CurveCarrier) -> Option<[f64; 2]> {
    match c {
        CurveCarrier::Circle { .. } | CurveCarrier::Ellipse { .. } => Some([0.0, TAU]),
        CurveCarrier::Nurbs(n) => {
            let degree = n.degree as usize;
            Some([*n.knots.get(degree)?, *n.knots.get(n.points.len())?])
        }
        _ => None,
    }
}

fn point_at(c: &CurveCarrier, t: f64) -> Option<P> {
    let round = |f: &Frame, a: f64, b: f64| {
        let (sin, cos) = fmath::sin_cos(t);
        along(f.origin, a * cos, f.x, b * sin, cross(f.axis, f.x))
    };
    match c {
        CurveCarrier::Line { origin, direction } => {
            Some(along(*origin, t, *direction, 0.0, [0.0; 3]))
        }
        CurveCarrier::Circle { frame, radius } => Some(round(frame, *radius, *radius)),
        CurveCarrier::Ellipse {
            frame,
            major,
            minor,
        } => Some(round(frame, *major, *minor)),
        CurveCarrier::Nurbs(n) => spline_point(n, t),
        _ => None,
    }
}

/// A point of a spline, by de Boor's steps.
fn spline_point(n: &NurbsCurve, t: f64) -> Option<P> {
    let degree = n.degree as usize;
    let last = n.points.len().checked_sub(1)?;
    let above = n.knots.partition_point(|&k| k <= t);
    let span = above.checked_sub(1)?.clamp(degree, last);
    let from = span - degree;
    let mut row: Vec<[f64; 4]> = Vec::with_capacity(degree + 1);
    for i in from..=span {
        let &[x, y, z] = n.points.get(i)?;
        let w = match &n.weights {
            Some(w) => *w.get(i)?,
            None => 1.0,
        };
        row.push([x * w, y * w, z * w, w]);
    }
    for step in 1..=degree {
        for i in (step..=degree).rev() {
            let low = *n.knots.get(from + i)?;
            let high = *n.knots.get(from + i + degree + 1 - step)?;
            let a = if high > low {
                (t - low) / (high - low)
            } else {
                0.0
            };
            let before = *row.get(i - 1)?;
            for (x, b) in row.get_mut(i)?.iter_mut().zip(before) {
                *x = a * *x + (1.0 - a) * b;
            }
        }
    }
    let &[x, y, z, w] = row.last()?;
    Some([x / w, y / w, z / w])
}

/// Points along an edge from its start to its end. Only the ends where the curve is not known
/// between them.
fn samples(c: &CurveCarrier, span: Option<[f64; 2]>, start: P, end: P) -> Vec<P> {
    let angle = |f: &Frame, a: f64, b: f64, p: P| {
        let d = less(p, f.origin);
        fmath::atan2(dot(d, cross(f.axis, f.x)) / b, dot(d, f.x) / a)
    };
    let turn = |f: &Frame, a: f64, b: f64| {
        let (from, to) = (angle(f, a, b, start), angle(f, a, b, end));
        // Round once for an edge that ends where it starts.
        [from, if to <= from { to + TAU } else { to }]
    };
    let span = span.or_else(|| match c {
        CurveCarrier::Circle { frame, radius } => Some(turn(frame, *radius, *radius)),
        CurveCarrier::Ellipse {
            frame,
            major,
            minor,
        } => Some(turn(frame, *major, *minor)),
        c => domain(c),
    });
    let mut out = vec![start];
    if let Some([from, to]) = span {
        let step = (to - from) / PIECES as f64;
        let inside = (1..PIECES).filter_map(|i| point_at(c, from + step * i as f64));
        out.extend(inside.filter(|p| p.iter().all(|x| x.is_finite())));
    }
    out.push(end);
    out
}
