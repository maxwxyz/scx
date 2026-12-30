// Written for solidcorex. Apache-2.0.
//! What [`first`] spent is in its report and in the scratch, built or not.

use scx_boolean::{BooleanOp, boolean};
use scx_brep::Document;
use scx_brep::op::{NoTrace, Scratch, Settings};
use scx_num::cert::Proofs;
use scx_num::frame::Frame;
use scx_num::units::Length;

use super::*;
use crate::crease_sheet::{rounds_met, trimmed_in};

/// `f` with geometry promotion off, each step on `limit` units, and what it noted in the scratch.
fn noted<T>(limit: Option<u64>, f: impl FnOnce(&mut Cx<'_>) -> T) -> (T, u64) {
    let doc = Document::default();
    let mut settings = Settings::new()
        .with_proofs(Proofs::Sample)
        .with_geometry_promotion_disabled(true);
    if let Some(limit) = limit {
        settings = settings.with_budget(limit);
    }
    let (mut scratch, stop) = (Scratch::new(), Stop::new());
    let made = f(&mut Cx::new(&doc, &settings, &mut scratch, &stop, &NoTrace));
    (made, scratch.charged())
}

/// A ball of radius `10 sqrt 2` cut off at `y = 10` and at `z = 10`, every face a net, and its two
/// rims, which touch, asked for a round of 1.
fn two_rims() -> (Brep, [BlendAsk; 1]) {
    let mm = Length::from_mm;
    let (smooth, _) = noted(None, |cx| {
        let corner = Frame::new(Point3::new(-20.0, -20.0, -20.0), Vec3::Z, Vec3::X).unwrap();
        let block = scx_make::block(&corner, [40.0, 30.0, 30.0].map(mm), cx).unwrap();
        let ball = scx_make::sphere(&Frame::WORLD, mm(200.0_f64.sqrt()), cx).unwrap();
        let both = boolean(&block.body, &ball.body, BooleanOp::Intersect, cx);
        both.unwrap().body
    });
    let edges = (smooth.faces())
        .filter(|f| matches!(f.surface(), Surface::Plane(_)))
        .flat_map(|f| f.uses().map(|u| u.edge().id()).collect::<Vec<_>>())
        .collect();
    let body = scx_bodyq::nurbs_twin(&smooth, &[]).unwrap().body;
    let asks = [BlendAsk {
        edges,
        size: Size::Radius(mm(1.0)),
        section: Section::Circle,
    }];
    (body, asks)
}

/// The work of the report is the work noted. On a part of that work nothing is built, and what was
/// spent is noted all the same.
#[test]
fn the_work_is_noted_built_or_not() {
    let (body, asks) = two_rims();
    let opts = BlendOptions::default();
    let (made, charged) = noted(None, |cx| first(&body, &asks, &opts, cx));
    let work = made.unwrap().unwrap().done.report.work;
    assert_eq!(work, charged);
    let parts = [4, 2].map(|part| work - work / part);
    for limit in (0..32)
        .map(|k| work * k / 32)
        .chain(parts)
        .chain([work - 1])
    {
        let (made, charged) = noted(Some(limit), |cx| first(&body, &asks, &opts, cx));
        let refused = made.map(|m| m.is_some());
        assert!(
            matches!(
                refused,
                Err(InsertError::Exhausted(_) | InsertError::Plan(PlanError::Exhausted(_)))
            ),
            "{limit}: {refused:?}"
        );
        assert!(charged > limit, "{limit}: {charged}");
    }
}

/// The trim that sews the rounds into the body is on the budget of the rest: the splits, the
/// imprints and the stitch are noted in the scratch, the readings between them are left to
/// [`first`], and with any less than all of it the trim runs out, never makes less.
#[test]
fn the_trim_into_the_body_is_on_the_budget_of_the_rest() {
    let (body, asks) = two_rims();
    let asked = picked(&asks).unwrap();
    let trimmed = |limit: u64| {
        noted(None, |cx| {
            let mut free = Budget::unlimited();
            let found = touches(&body, &asked, &mut free, cx.stop).unwrap();
            let Planned { rims, touches } = planned(&body, &found, &asked).unwrap();
            let opts = BlendOptions::default();
            let reads = opts.reads(cx.settings.proofs);
            let of = (&rims[..], &touches[..]);
            let sheet = rounds_met(&body, &asks, of, reads, &mut free, cx).unwrap();
            let sheet = sheet.unwrap();
            let before = cx.scratch.charged();
            let mut budget = Budget::new(limit);
            let made = trimmed_in(&body, &sheet, &mut budget, cx);
            let steps = cx.scratch.charged() - before;
            (made.map(|m| m.is_some()), budget.used(), steps)
        })
        .0
    };
    let (made, work, steps) = trimmed(u64::MAX);
    assert_eq!(made, Ok(true));
    assert!(0 < steps && steps <= work, "{steps} of {work}");
    for limit in (0..32).map(|k| work * k / 32).chain([work - 1]) {
        let (made, spent, _) = trimmed(limit);
        assert!(
            matches!(made, Err(InsertError::Exhausted(_))),
            "{limit} of {work}: {made:?}"
        );
        assert!(spent > limit, "{limit} of {work}: {spent}");
    }
}
