// Written for solidcorex. Apache-2.0.
//! What a read says of the length units its meshes are read and placed in.

use scx_num::budget::Stop;
use scx_p21::units::Units;
use scx_step::{AssumedUnits, Import, ImportWarning, PlacedMesh, ReadOptions, World};

use crate::fixture::*;

/// A context #2 of angles in degrees that names no length unit.
const DEGREES: &str = "#2=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#3))\
    REPRESENTATION_CONTEXT('',''));\
    #3=(CONVERSION_BASED_UNIT('DEGREE',#4)NAMED_UNIT(#5)PLANE_ANGLE_UNIT());\
    #4=PLANE_ANGLE_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(0.5),#6);\
    #5=DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.);\
    #6=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));";

/// Millimetres and radians, as the context #82.
const FIRST: &str = "#81=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\
    #82=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#81,#83))\
    REPRESENTATION_CONTEXT('',''));#83=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));";
/// A body with no shell: it does not read, and is placed all the same.
const BODY: &str = "#60=MANIFOLD_SOLID_BREP('',$);";

/// Two parts that both list `item`: the shape of the one is #90 in millimetres, that of the
/// other #95 in the context #2 of `second`.
fn twice(second: &str, item: &str) -> String {
    let part = |n: u64, shape: u64| {
        format!(
            "#{n}=PRODUCT('P{n}','P{n}','',(#7));#{}=PRODUCT_DEFINITION_FORMATION('','',#{n});\
             #{}=PRODUCT_DEFINITION('','',#{},#8);#{}=PRODUCT_DEFINITION_SHAPE('','',#{});\
             #{}=SHAPE_DEFINITION_REPRESENTATION(#{},#{shape});",
            n + 1,
            n + 2,
            n + 1,
            n + 3,
            n + 2,
            n + 4,
            n + 3
        )
    };
    format!(
        "{FIRST}{second}#7=PRODUCT_CONTEXT('',#9,'');#8=PRODUCT_DEFINITION_CONTEXT('',#9,'');\
         #9=APPLICATION_CONTEXT('');{}{}\
         #90=TESSELLATED_SHAPE_REPRESENTATION('',({item}),#82);\
         #95=TESSELLATED_SHAPE_REPRESENTATION('',({item}),#2);",
        part(100, 90),
        part(110, 95)
    )
}

/// `data` read with a length unit of 10 mm assumed.
fn read_assuming(data: &str) -> Import {
    let opts = ReadOptions::default().assuming_units(Units {
        len: 10.0,
        ..Units::default()
    });
    read_with(data, &opts, &Stop::new())
}

/// The representations a length, and no angle, was assumed for, with the units said.
fn assumed(got: &Import) -> Vec<(Option<u64>, Units)> {
    let length_only = |a: &AssumedUnits| {
        assert!(a.which.length && !a.which.angle);
        (a.representation, a.units)
    };
    got.read.report.assumed.iter().map(length_only).collect()
}

/// The length assumed, and the angle that [`DEGREES`] names.
const SAID: Units = Units {
    len: 10.0,
    ang: 0.5,
};

/// How much larger `world` makes what it places.
fn scale(world: &World) -> f64 {
    let World::Placed(world) = world else {
        panic!("{world:?}");
    };
    world.x_axis().length()
}

#[test]
fn a_length_assumed_to_place_a_mesh_in_a_second_representation_is_said() {
    let got = read_assuming(&(twice(DEGREES, "#10") + &box_of_faces(|_| [0.; 3])));
    assert_eq!(got.meshes[0].representation, 90);
    let placed = got.read.products.meshes.iter();
    let placed: Vec<_> = placed
        .map(|p| (p.representation, scale(&p.world)))
        .collect();
    assert_eq!(placed, [(90, 1.0), (95, 10.0)]);
    assert_eq!(assumed(&got), [(Some(95), SAID)]);
}

#[test]
fn the_angle_a_file_names_is_said_beside_the_length_assumed() {
    let data = format!("#90=TESSELLATED_SHAPE_REPRESENTATION('',(#10),#2);{DEGREES}");
    let got = read_assuming(&(data + &box_of_faces(|_| [0.; 3])));
    assert_eq!(assumed(&got), [(Some(90), SAID)]);
}

#[test]
fn a_length_assumed_to_place_a_body_in_a_second_representation_is_said() {
    let got = read_assuming(&(twice(DEGREES, "#60") + BODY));
    let placed = got.read.products.placed.iter();
    let placed: Vec<_> = placed
        .map(|p| (p.representation, scale(&p.world)))
        .collect();
    assert_eq!(placed, [(90, 1.0), (95, 10.0)]);
    assert_eq!(assumed(&got), [(Some(95), SAID)]);
}

#[test]
fn a_length_assumed_for_a_body_and_a_mesh_of_one_representation_is_said_once() {
    // The representation is read for the body, which does not read, and then for the mesh.
    let data = format!("#90=SHAPE_REPRESENTATION('',(#60,#10),#2);{DEGREES}{BODY}");
    let got = read_assuming(&(data + &box_of_faces(|_| [0.; 3])));
    assert_eq!((got.read.skipped.len(), got.meshes.len()), (1, 1));
    assert_eq!(assumed(&got), [(Some(90), SAID)]);
}

#[test]
fn a_prefix_that_is_not_known_is_said_of_a_second_representation_too() {
    let odd = context("#1=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.GROSS.,.METRE.));");
    let got = read(&(twice(&odd, "#10") + &box_of_faces(|_| [0.; 3])));
    let of = |w: &ImportWarning| match w {
        ImportWarning::UnknownPrefix { representation, .. } => *representation,
        _ => None,
    };
    let said: Vec<u64> = got.read.report.warnings.iter().filter_map(of).collect();
    assert_eq!(said, [95]);
}

/// The meshes of a part whose shape is #90 of `first` in millimetres and #95 of `second`,
/// related to it, in the context #2 of `context`, as placed: each with its representation and
/// how many millimetres its file unit is there.
fn in_two_units(first: &str, context: &str, second: &str) -> Vec<(u64, u64, f64)> {
    let lists = |id, items| format!("#{id}=TESSELLATED_SHAPE_REPRESENTATION('',({items})");
    let data = twice(context, "#10")
        .replace(&lists(90, "#10"), &lists(90, first))
        .replace(&lists(95, "#10"), &lists(95, second))
        // One part of both.
        .replace("#114=SHAPE_DEFINITION_REPRESENTATION(#113,#95);", "")
        + "#97=SHAPE_REPRESENTATION_RELATIONSHIP('','',#90,#95);"
        + &box_of_faces(|_| [0.; 3]);
    let got = read(&data);
    let read_at = |mesh| {
        got.read
            .meshes
            .iter()
            .find(|m| m.entity == mesh)
            .unwrap()
            .mm
    };
    let placed = got.read.products.meshes.iter();
    let unit = |p: &PlacedMesh| read_at(p.mesh).unwrap() * scale(&p.world);
    placed
        .map(|p| (p.mesh, p.representation, unit(p)))
        .collect()
}

#[test]
fn a_face_beside_its_solid_in_another_unit_is_placed_in_that_unit() {
    let placed = in_two_units("#10", &context(INCH), "#20");
    assert_eq!(placed, [(10, 90, 1.0), (20, 95, 25.4)]);
}

#[test]
fn a_mesh_a_shape_lists_in_two_units_is_placed_in_each() {
    // The face is beside its solid in both.
    let placed = in_two_units("#10,#20", &context(INCH), "#10,#20");
    assert_eq!(placed, [(10, 90, 1.0), (10, 95, 25.4)]);
}

#[test]
fn a_unit_written_in_two_ways_is_one() {
    // A conversion to 1 mm that is a last bit off, as the product of two factors can be.
    let odd = context(INCH).replace("LENGTH_MEASURE(25.4)", "LENGTH_MEASURE(1.0000000000000002)");
    assert_eq!(in_two_units("#10", &odd, "#20").len(), 1);
    assert_eq!(in_two_units("#10,#20", &odd, "#10,#20").len(), 1);
}
