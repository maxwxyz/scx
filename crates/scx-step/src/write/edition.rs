// Written for solidcorex. Apache-2.0.
//! What a file says of the edition of AP242 it is written in
//! ([`WriteOptions::edition`](super::WriteOptions::edition)): the object identifier after the
//! schema's name in `FILE_SCHEMA`, and the year of its `APPLICATION_PROTOCOL_DEFINITION`. The
//! schema's name is the same in every edition.
//!
//! Nothing else of a file depends on it. Every entity the writer has a form for is in the long
//! form of edition 1, and has the same attributes in the same order in editions 2, 3 and 4
//! (docs/research/100-step-pmi.md, "The editions of AP242"). A record that a later edition
//! brought has to compare the edition asked for ([`Ap242Edition`] is ordered) and refuse with a
//! cause of its own where it is too early, as the persistent identifiers do ([`super::Ids`]).

use scx_p21::protocol::Ap242Edition;

/// The schema's name, shared by every edition.
const NAME: &str = "AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF";

/// The `FILE_SCHEMA` entry of a file in `edition`: the name and the edition's object
/// identifier, which [`scx_p21::protocol::declared`] reads back.
pub(super) fn schema(edition: Ap242Edition) -> String {
    // The long form's version in ISO/TS 10303-442, not the edition's number.
    let version = match edition {
        Ap242Edition::First => 1,
        Ap242Edition::Second => 3,
        Ap242Edition::Third => 4,
        Ap242Edition::Fourth => 7,
    };
    format!("{NAME} {{ 1 0 10303 442 {version} 1 4 }}")
}

/// The year ISO 10303-242 was published in `edition`: its `application_protocol_year`.
pub(super) const fn year(edition: Ap242Edition) -> i64 {
    match edition {
        Ap242Edition::First => 2014,
        Ap242Edition::Second => 2020,
        Ap242Edition::Third => 2022,
        Ap242Edition::Fourth => 2025,
    }
}
