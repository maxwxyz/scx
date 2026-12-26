// Written for solidcorex. Apache-2.0.
//! The face index against the full scan far from the origin, and what a face's box must hold.
use super::*;

fn blocks(at: f64) -> Result<BrepSolid, Error> {
    let doc = Document::default();
    let mut plain = PlainCx::with_budget(50_000_000);
    let mut cx = plain.cx(&doc);
    let mut body: Option<Brep> = None;
    for i in 0..4 {
        let corner = Point3::new(at + 8. * f64::from(i), at, -at);
        let frame = Frame::from_axes(corner, Axis::X, Axis::Z).map_err(|_| Error::Invalid)?;
        let block = scx_make::block(&frame, [Length::from_mm(2.); 3], &mut cx)
            .map_err(|_| Error::Invalid)?
            .body;
        body = Some(match body {
            None => block,
            Some(b) => {
                scx_boolean::boolean(&b, &block, scx_boolean::BooleanOp::Union, &mut cx)
                    .map_err(|_| Error::Defect)?
                    .body
            }
        });
    }
    BrepSolid::metered_only(body.ok_or(Error::Defect)?)
}

/// Bodies at the origin and at 1e5 mm, asked from close by (equal distances among them), from
/// 1e5 mm and from 2^40 mm away, where one step of a distance is wider than the box's margin.
#[test]
fn a_far_query_answers_as_the_full_scan() -> Result<(), Error> {
    let stop = Stop::new();
    let mut work = Budget::unlimited();
    for at in [0., 1e5] {
        let mut solid = blocks(at)?;
        assert!(solid.index.is_some());
        for away in [0., 1e5, 1_099_511_627_776.] {
            for i in 0..12 {
                for turn in [[1., 0., 0.], [0., 1., 0.], [0.6, 0., 0.8], [-1., 1., 1.]] {
                    let [x, y, z] = turn.map(|t| t * away);
                    let p = Point3::new(at + 2.5 * f64::from(i) + x, at + 1. + y, 1. - at + z);
                    let fast = solid.closest_with(p, &mut work, &stop);
                    let tree = solid.index.take();
                    let all = solid.closest_with(p, &mut work, &stop);
                    solid.index = tree;
                    assert_eq!(fast, all, "{p:?}");
                }
            }
        }
    }
    Ok(())
}

/// The block's top as a net that ends short of x = 1, the trim running on over the net's
/// continuation. A strip within the zone is held by the face's grown box. A longer one is no
/// finished body, so no box can miss it.
#[test]
fn a_box_holds_a_face_past_the_end_of_its_net() -> Result<(), Error> {
    use scx_num::extent2d::Extent2d;
    let doc = Document::default();
    let made = scx_make::block(
        &Frame::WORLD,
        [Length::from_mm(1.); 3],
        &mut PlainCx::new().cx(&doc),
    )
    .map_err(|_| Error::Invalid)?;
    let id = made.faces.top;
    let ending = |end: f64| -> Result<Option<Brep>, Error> {
        let mut draft = made.body.edit();
        let top = draft.face_mut(id).ok_or(Error::Defect)?;
        let uv = Extent2d::from_bounds(0., 0., end, 1.).ok_or(Error::Invalid)?;
        top.surface = top
            .surface
            .to_nurbs(&uv)
            .map_err(|_| Error::Invalid)?
            .into();
        Ok(draft.finish(&doc).ok().map(|(body, _)| body))
    };
    let zone = doc.resolution().zone().mm();
    assert!(ending(1. - 2. * zone)?.is_none());
    let body = ending(1. - 0.9 * zone)?.ok_or(Error::Defect)?;
    let face = body.face(id).ok_or(Error::Defect)?;
    assert!(face.surface_box().ok_or(Error::Defect)?.max().x < 1.);
    assert!(face.bounding_box().ok_or(Error::Defect)?.max().x >= 1.);
    Ok(())
}

/// A ball whose face is a net is not read as a sphere, and gives no wrong distance.
#[test]
fn a_ball_on_a_net_is_not_read_as_a_sphere() -> Result<(), Error> {
    let doc = Document::default();
    let mut plain = PlainCx::with_budget(50_000_000);
    let made = scx_make::sphere(&Frame::WORLD, Length::from_mm(2.), &mut plain.cx(&doc))
        .map_err(|_| Error::Invalid)?;
    assert!(Primitive::recognize(&made.body).is_some());
    let id = made.body.faces().next().ok_or(Error::Defect)?.id();
    let uv = made.body.face(id).and_then(Face::uv_box);
    let mut draft = made.body.edit();
    let wall = draft.face_mut(id).ok_or(Error::Defect)?;
    wall.surface = wall
        .surface
        .to_nurbs(&uv.ok_or(Error::Defect)?)
        .map_err(|_| Error::Invalid)?
        .into();
    let (body, _) = draft.finish(&doc).map_err(|_| Error::Defect)?;
    let solid = BrepSolid::metered_only(body)?;
    assert!(solid.primitive.is_none());
    for p in [[0.; 3], [0.5, 0.25, 0.], [3., 0., 1.]] {
        let want = hypot(hypot(p[0], p[1]), p[2]) - 2.;
        match solid.query(p, &mut Budget::new(50_000_000), &Stop::new()) {
            Ok(d) => assert!((d - want).abs() < 1e-9, "{p:?} {d}"),
            Err(Error::Unknown | Error::Unsupported) => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
