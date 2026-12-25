// Written for solidcorex. Apache-2.0.
//! Splines of very little weight. The kernel evaluates a rational spline from the rounded
//! products `w P`; at a weight of 2^-1060 those keep a coordinate to 2^-14 mm, so its points may
//! be 3e-5 mm from the control points `P` it was given. With less it makes no body. The truths
//! here are the body's own: its vertices, and the flat square it is.

use scx_brep::EdgeShape;
use scx_curve::Curve;
use scx_nurbs::{KnotVector, NurbsCurve};
use scx_nurbs_surface::{Net, NurbsSurface};
use scx_p21::part42::geom;
use scx_p21::part42::read::Reader;
use scx_p21::units::Units;

use super::*;

/// The bits of a weight, and a height whose product with it rounds to 0. The last loses nothing,
/// but a reader has to do with its weight.
const LOST: [(u64, f64); 3] = [(1 << 14, 2e-5), (1 << 14, -3e-5), (1 << 14, 0.0)];

/// `body` written with each uncertainty the context can state.
fn both_ways(body: &Brep) -> [Written; 2] {
    let ways = [ContextUncertainty::Resolution, ContextUncertainty::Loosest];
    ways.map(|way| {
        let options = WriteOptions::default().stating(way);
        run(|cx| write_bodies("light", &[Body::new("light", body)], &options, cx)).unwrap()
    })
}

fn reader(ex: &Exchange) -> Reader<'_> {
    Reader::new(ex, Units { len: 1.0, ang: 1.0 })
}

fn far(a: V, b: V) -> f64 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// A block one edge of which is a spline: its curve in the file ends at the file's vertices, to
/// what the file states, and the block is read back.
#[test]
fn an_edge_of_little_weight_ends_at_its_vertices_in_the_file() {
    for (bits, height) in LOST {
        let body = block([0.0; 3], [5.0; 3]);
        let on = |p: Point3| p.y == 0.0 && p.z == 0.0;
        let mut edges = body.edges();
        let edge = edges.find(|e| on(e.start().point()) && on(e.end().point()));
        let edge = edge.unwrap();
        let EdgeShape::Curve { interval, .. } = edge.geometry().shape else {
            panic!("no curve")
        };
        let (a, b) = (interval.min(), interval.max());
        let net = [edge.start(), edge.end()].map(|v| [v.point().x, 0.0, height]);
        let knots = KnotVector::new(1, vec![a, a, b, b]).unwrap();
        let weights = vec![f64::from_bits(bits); 2];
        let spline = NurbsCurve::new(knots, net.to_vec(), Some(weights)).unwrap();
        let mut draft = body.edit();
        let curve = Curve::Nurbs(Arc::new(spline));
        draft.attach_curve(edge.id(), curve, interval).unwrap();
        let body = draft.finish(&doc()).unwrap().0;
        for w in both_ways(&body) {
            let id = w.edges[0][0].iter().find(|e| e.0 == edge.id()).unwrap().1;
            let says = w.uncertainty;
            assert!(w.accuracies.is_empty(), "{:?}", w.accuracies);
            let (ex, imp) = read_back(&w.into_parts().0.text);
            let e = get(&ex, id).params();
            let ends = [1, 2].map(|k| coords(&ex, rid(&get(&ex, rid(&e[k])).params()[1])));
            let curve = reader(&ex).curve(rid(&e[3])).unwrap();
            let geom::Curve::BSpline(c) = &*curve else {
                panic!("{curve:?}")
            };
            for (p, v) in c.points.iter().zip(ends) {
                let off = far(*p, v);
                assert!(off <= says, "{height}: {off} mm, {says} stated");
            }
            assert!(imp.unbuilt.is_empty(), "{:?}", imp.unbuilt);
            close(measure(&imp.built[0].body).0, 125.0, 1e-9);
        }
    }
}

/// A square sheet, one control point of which is off its plane by what the weight loses: the
/// file's surface is the flat one its edges, its vertices and its stated area are of.
#[test]
fn a_surface_of_little_weight_is_the_one_the_file_states_the_area_of() {
    for (bits, height) in LOST {
        let knots = || KnotVector::new(1, vec![0.0, 0.0, 1.0, 1.0]).unwrap();
        let net = [
            [0.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, height],
        ];
        let points = Net::new(2, 2, net.to_vec()).unwrap();
        let weights = Net::new(2, 2, vec![f64::from_bits(bits); 4]).unwrap();
        let s = NurbsSurface::new(knots(), knots(), points, Some(weights)).unwrap();
        let body = run(|cx| scx_make::nurbs_sheet(s, None, cx)).unwrap().body;
        assert!(body.vertices().all(|v| v.point().z == 0.0));
        for w in both_ways(&body) {
            let (face, says) = (w.faces[0][0][0].1, w.uncertainty);
            assert_eq!(w.validation.len(), 1);
            close(w.validation[0].area, 100.0, 1e-9);
            let (ex, imp) = read_back(&w.into_parts().0.text);
            let of = rid(&get(&ex, face).params()[2]);
            let surface = reader(&ex).surface(of).unwrap();
            let geom::Surface::BSpline(b) = &*surface else {
                panic!("{surface:?}")
            };
            let corners = b.points.iter().flatten().zip(net);
            for (p, [x, y, _]) in corners {
                let off = far(*p, [x, y, 0.0]);
                assert!(off <= says, "{height}: {off} mm, {says} stated");
            }
            assert!(imp.unbuilt.is_empty(), "{:?}", imp.unbuilt);
            let (_, area, _) = measure(&imp.built[0].body);
            close(area, 100.0, 1e-9);
        }
    }
}
