// Written for solidcorex. Apache-2.0.
//! Row `PF3739`: the offset's causes audited by row `PF3727`'s rule, and its context frames
//! named by their cause.
//!
//! [`ErrorKind::Refused`] where the input cannot be built as asked (the caller changes it),
//! [`ErrorKind::Unsupported`] only where scx lacks the route or the proof. A frame that only
//! wraps another operation's refusal names that refusal, and the row that builds it where
//! the cause has one.

use scx_blend::{InsertError, PlanError, TraceError};
use scx_brep::{EdgeId, FaceId};
use scx_num::error::ErrorKind;
use scx_num::units::Length;
use scx_num::vector3d::Point3;
use scx_offset::{OffsetError, OffsetFacesError, OffsetSurfaceError};
use scx_ssi::SsiError;

fn edge() -> EdgeId {
    EdgeId::from_raw(3)
}

/// A tube folding over itself is past what the edge's bend holds: the caller's distance, as
/// the pin's `OffsetFolds`. A tube neither proved regular nor folding is a proof not made.
#[test]
fn a_folding_tube_is_refused_and_an_uncertified_one_unsupported() {
    let folds = OffsetError::TubeFolds {
        edge: edge(),
        largest: Some(Length::from_mm(0.5)),
    };
    assert_eq!(
        (folds.kind(), folds.name(), folds.row()),
        (ErrorKind::Refused, "offset_tube_folds", None)
    );
    let open = OffsetError::TubeNotCertified { edge: edge() };
    assert_eq!(open.kind(), ErrorKind::Unsupported);
}

/// A section that leaves a tangent end the pin builds names the row that builds it.
#[test]
fn a_tangent_end_outside_names_its_row() {
    let e = OffsetError::TangentEndOutside {
        edge: edge(),
        at: Point3::new(0.0, 0.0, 0.0),
        cause: SsiError::Unresolved {
            at: Point3::new(0.0, 0.0, 0.0),
            size: Length::from_mm(1.0),
        },
    };
    assert_eq!(
        (e.kind(), e.row()),
        (ErrorKind::Unsupported, Some("PF2941"))
    );
}

/// A round or reblend refused by the rolling ball names the ball's cause and its row, as
/// `scx_blend::PlanError` does since `PF3727`.
#[test]
fn a_round_refused_by_the_ball_names_the_ball_s_cause() {
    for cause in [
        TraceError::AtSeam {
            edge: edge(),
            face: FaceId::from_raw(1),
        },
        TraceError::Osculating { edge: edge() },
    ] {
        let insert = InsertError::Plan(PlanError::Trace { ask: 0, cause });
        for e in [
            OffsetError::Round(insert.clone()),
            OffsetError::Reblend(insert.clone()),
        ] {
            assert_eq!(e.kind(), cause.kind(), "{e:?}");
            assert_eq!(e.name(), cause.name(), "{e:?}");
            assert_eq!(e.row(), cause.row(), "{e:?}");
        }
    }
}

/// A face whose surface has no offset names the surface's cause.
#[test]
fn a_face_with_no_offset_names_the_surface_s_cause() {
    let cause = OffsetSurfaceError::NotFinite { value: f64::NAN };
    let faces = OffsetFacesError::Face {
        face: FaceId::from_raw(1),
        cause,
    };
    assert_eq!(faces.name(), cause.name());
    let e = OffsetError::Faces(faces);
    assert_eq!((e.kind(), e.name()), (cause.kind(), cause.name()));
}
