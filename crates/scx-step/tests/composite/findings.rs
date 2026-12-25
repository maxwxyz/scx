// Written for solidcorex. Apache-2.0.
//! What reviews of the reader found, each as the file that showed it.

use scx_num::math::Affine;
use scx_p21::units::Units;
use scx_step::composite::{Basis, Composites, PlyKind, UnreadKind, read};
use scx_step::{ReadOptions, World};

use super::file::{FOUR, File, plate, ply};

fn said(c: &Composites, entity: u64, what: &UnreadKind) -> bool {
    c.unread
        .iter()
        .any(|u| u.entity == entity && u.what == *what)
}

/// The context of a file whose length unit is the inch, its factor a complex instance.
const INCHES: &str = "GLOBAL_UNIT_ASSIGNED_CONTEXT((#9,#10,#3))";
const MILLIMETRES: &str = "GLOBAL_UNIT_ASSIGNED_CONTEXT((#1,#10,#3))";

/// The factor of #9 is `(LENGTH_MEASURE_WITH_UNIT()MEASURE_WITH_UNIT(..))`, which the geometry
/// reader of a part does not take: the caller's millimetres must not stand in for it.
#[test]
fn a_complex_inch_is_no_missing_unit() {
    let p = plate("PLY_LAMINATE", &FOUR[..1], 0.0);
    let ex = p.file.whole().replace(MILLIMETRES, INCHES);
    let ex = scx_p21::parse(&ex).unwrap().exchange;
    let assumed = Units { len: 1.0, ang: 1.0 };
    for opts in [
        ReadOptions::default(),
        ReadOptions::default().assuming_units(assumed),
    ] {
        let mut p = plate("PLY_LAMINATE", &FOUR[..1], 0.0);
        let f = &mut p.file;
        let at = f.point([1.0, 2.0, 4.0]);
        let rep = f.add(format!("SHAPE_REPRESENTATION('',(#{at}),#4)"));
        f.aspect(p.plies[0], "sector strategy point", rep);
        let text = f.whole().replace(MILLIMETRES, INCHES);
        let shapes = &read(&scx_p21::parse(&text).unwrap().exchange, &opts).plies[0].shapes;
        assert_eq!(shapes[1].points, [[25.4, 50.8, 101.6]]);
        let context = shapes[0].bodies[0].context;
        assert_eq!(context.units.len, 25.4);
        assert!(!context.assumed.any());
        // The angle unit is the degree, whose factor is a simple instance.
        assert!((context.units.ang - 1f64.to_radians()).abs() < 1e-15);
        assert_eq!(read(&ex, &opts).unread, []);
    }
}

/// A sheet a ply's representation lists in inches, and the part's in millimetres. The part's is
/// the one it is read in, so nothing scales it.
#[test]
fn a_body_a_layer_lists_in_another_unit_keeps_the_parts_scale() {
    let mut p = plate("PLY_LAMINATE", &[], 0.0);
    let f = &mut p.file;
    let (_, part) = f.product("part", "part");
    let inch = f.add("LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#1)");
    let inch = f.add(format!(
        "(CONVERSION_BASED_UNIT('INCH',#{inch})LENGTH_UNIT()NAMED_UNIT(#11))"
    ));
    let inches = f.add(format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#{inch},#10,#3))\
         REPRESENTATION_CONTEXT('',''))"
    ));
    let model = f.sheet([10.0, 10.0], 0.0);
    // The ply's first, with the lower id.
    let rep = f.add(format!(
        "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#{model}),#{inches})"
    ));
    let s = f.definition("PLY_LAMINATE_SEQUENCE_DEFINITION", "", "", p.formation);
    f.uses(p.table, s);
    let (_, d) = f.product("ply", "ply");
    f.uses(s, d);
    f.aspect(d, "laid ply shape", rep);
    let own = f.add(format!(
        "MANIFOLD_SURFACE_SHAPE_REPRESENTATION('',(#{model}),#4)"
    ));
    f.shape(part, own);
    let read = f.imported();
    let body = read.bodies.iter().find(|b| b.entity == model).unwrap();
    assert_eq!(
        (body.representation, body.context.units.len),
        (Some(own), 1.0)
    );
    let placed = read.products.placements_of(model).next().unwrap();
    let World::Placed(at) = placed.world else {
        panic!("{:?}", placed.world)
    };
    assert_eq!(at, Affine::IDENTITY);
}

/// A ply whose whole shape maps the representation its sheet is in.
#[test]
fn a_layers_mapped_body_is_no_body_of_the_import() {
    let mut p = plate("PLY_LAMINATE", &FOUR[..1], 0.0);
    let f = &mut p.file;
    let model = f.sheet([10.0, 10.0], 1.0);
    let rep = f.laid(model);
    let o = f.point([0.0; 3]);
    let at = f.add(format!("AXIS2_PLACEMENT_3D('',#{o},$,$)"));
    let map = f.add(format!("REPRESENTATION_MAP(#{at},#{rep})"));
    let item = f.add(format!("MAPPED_ITEM('',#{map},#{at})"));
    let whole = f.add(format!("SHAPE_REPRESENTATION('',(#{item}),#4)"));
    let (_, d) = f.product("mapped", "ply");
    f.uses(p.sequences[0], d);
    f.shape(d, whole);
    let read = f.imported();
    assert!(read.bodies.iter().all(|b| b.entity != model));
    assert_eq!((read.bodies.len(), read.products.placed.len()), (1, 1));
    // What a part maps too stays the part's.
    let (_, part) = f.product("part", "part");
    f.shape(part, whole);
    assert_eq!(f.imported().bodies.len(), 2);
}

/// A ply whose shape is the whole product's, with no aspect, as an assembly's part has it: a
/// frame, and the sheet in a representation related to that.
#[test]
fn a_whole_shape_of_a_ply_is_read_and_is_no_parts() {
    let mut p = plate("PLY_LAMINATE", &FOUR[..1], 0.0);
    let f = &mut p.file;
    let model = f.sheet([10.0, 10.0], 1.0);
    let rep = f.laid(model);
    let o = f.point([0.0; 3]);
    let at = f.add(format!("AXIS2_PLACEMENT_3D('',#{o},$,$)"));
    let whole = f.add(format!("SHAPE_REPRESENTATION('whole',(#{at}),#4)"));
    f.add(format!(
        "SHAPE_REPRESENTATION_RELATIONSHIP('','',#{whole},#{rep})"
    ));
    let (_, d) = f.product("whole", "ply");
    f.uses(p.sequences[0], d);
    f.shape(d, whole);
    let c = f.composites();
    assert_eq!(c.unread, []);
    let [shape] = &c.plies[1].shapes[..] else {
        panic!("{:?}", c.plies[1].shapes)
    };
    assert_eq!((shape.aspect, shape.name.as_str()), (None, "whole"));
    assert_eq!((shape.bodies.len(), shape.placements.len()), (1, 1));
    let read = f.imported();
    assert_eq!((read.bodies.len(), read.products.placed.len()), (1, 1));
}

fn curve_basis(f: &mut File, own: &str) -> u64 {
    let o = f.point([0.0; 3]);
    let at = f.add(format!("AXIS2_PLACEMENT_3D('',#{o},$,$)"));
    f.add(format!(
        "(CIRCLE(20.)CONIC(#{at})CURVE()CURVE_11()GEOMETRIC_REPRESENTATION_ITEM(){own}\
         REPRESENTATION_ITEM(''))"
    ))
}

#[test]
fn a_curves_own_offset_and_a_listed_one_have_to_agree() {
    let own = "MEASURE_REPRESENTATION_ITEM()MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(5.),#10)";
    for (listed, reads) in [(5.0, true), (9.0, false)] {
        let mut p = plate("PLY_LAMINATE", &[], 0.0);
        let f = &mut p.file;
        let curve = curve_basis(f, own);
        let offset = f.add(format!(
            "MEASURE_REPRESENTATION_ITEM('fiber_11_offset',PLANE_ANGLE_MEASURE({listed:?}),#10)"
        ));
        f.add(format!("REPRESENTATION('',(#{curve},#{offset}),#4)"));
        let rob = f.basis(p.table, curve);
        let c = f.composites();
        let basis = &c.rosettes[1].basis;
        assert_eq!(matches!(basis, Basis::Curve { .. }), reads);
        assert_eq!(said(&c, rob, &UnreadKind::CurveOffset), !reads);
    }
}

/// N curves in one representation, each a basis: N² visits, counted and ended.
#[test]
fn many_curves_in_one_representation_are_bounded() {
    const N: usize = 1_500;
    let mut p = plate("PLY_LAMINATE", &FOUR, 0.0);
    let f = &mut p.file;
    let curves: Vec<u64> = (0..N).map(|_| curve_basis(f, "")).collect();
    let list: Vec<String> = curves.iter().map(|c| format!("#{c}")).collect();
    f.add(format!("REPRESENTATION('',({}),#4)", list.join(",")));
    let bases: Vec<u64> = curves.iter().map(|&c| f.basis(p.table, c)).collect();
    let c = f.composites();
    let cut = bases.iter().filter(|b| said(&c, **b, &UnreadKind::TooMany));
    assert!(cut.count() > 500);
    // A limit of its own: the plies' values are all there.
    assert!(
        c.plies
            .iter()
            .all(|p| p.thickness == Some(0.125) && p.orientations.len() == 1)
    );
    for r in c.rosettes.iter().filter(|r| bases.contains(&r.entity)) {
        let read = matches!(r.basis, Basis::Curve { .. });
        assert_ne!(read, said(&c, r.entity, &UnreadKind::TooMany));
    }
}

/// Copying what complex curves stand on has a limit; past it a basis is not malformed.
#[test]
fn a_curve_past_the_copying_limit_is_too_many() {
    let mut p = plate("PLY_LAMINATE", &[], 0.0);
    let f = &mut p.file;
    let points: Vec<String> = (0..10_000)
        .map(|i| format!("#{}", f.point([f64::from(i), 0.0, 0.0])))
        .collect();
    let points = points.join(",");
    let mut bases = Vec::new();
    for _ in 0..105 {
        let curve = f.add(format!(
            "(BOUNDED_CURVE()CURVE()CURVE_11()GEOMETRIC_REPRESENTATION_ITEM()POLYLINE(({points}))\
             REPRESENTATION_ITEM(''))"
        ));
        bases.push(f.basis(p.table, curve));
    }
    let c = f.composites();
    let last = bases[bases.len() - 1];
    assert!(said(&c, last, &UnreadKind::TooMany));
    let malformed = |u: &UnreadKind| matches!(u, UnreadKind::Malformed(_));
    assert!(!c.unread.iter().any(|u| malformed(&u.what)));
}

/// A core that states two thicknesses has none, whatever its bevelled sheet says.
#[test]
fn a_height_does_not_settle_two_thicknesses() {
    let mut p = plate("COMPOSITE_ASSEMBLY", &[ply(0.0, 0)], 0.0);
    let f = &mut p.file;
    let (_, core) = f.product("core", "processed_core");
    f.uses(p.sequences[0], core);
    let height = f.add("MEASURE_REPRESENTATION_ITEM('',LENGTH_MEASURE(12.),#1)");
    let rep = f.add(format!("BEVELED_SHEET_REPRESENTATION('',(#{height}),#4)"));
    f.aspect(core, "core shape", rep);
    assert_eq!(f.composites().plies[1].thickness, Some(12.0));
    f.thickness(core, 10.0, 1);
    assert_eq!(f.composites().plies[1].thickness, Some(10.0));
    f.thickness(core, 11.0, 1);
    let c = f.composites();
    assert_eq!((c.plies[1].thickness, c.tables[0].thickness), (None, None));
    assert!(said(&c, core, &UnreadKind::Thickness));
}

/// A laminate as a layer has its table's thickness, unless it states its own, or two.
#[test]
fn a_laminate_as_a_layer_has_its_tables_thickness() {
    let mut p = plate("COMPOSITE_ASSEMBLY", &[ply(0.0, 0)], 0.0);
    let f = &mut p.file;
    let (formation, skin) = f.product("skin", "ply_laminate");
    let table = f.definition("PLY_LAMINATE_TABLE", "", "", formation);
    f.made_from(skin, table);
    let s = f.definition("PLY_LAMINATE_SEQUENCE_DEFINITION", "", "", formation);
    f.uses(table, s);
    let (_, d) = f.product("S1", "ply");
    f.uses(s, d);
    f.thickness(d, 0.25, 1);
    let next = f.definition(
        "COMPOSITE_ASSEMBLY_SEQUENCE_DEFINITION",
        "",
        "",
        p.formation,
    );
    f.uses(p.sequences[0], next);
    f.uses(next, skin);
    let of = |c: &Composites| {
        let skin = c.plies.iter().find(|p| p.definition == skin).unwrap();
        assert_eq!(skin.kind, PlyKind::Laminate);
        (skin.thickness, c.table(p.table).unwrap().thickness)
    };
    assert_eq!(of(&f.composites()), (Some(0.25), Some(0.375)));
    f.thickness(skin, 0.3, 1);
    assert_eq!(of(&f.composites()), (Some(0.3), Some(0.425)));
    f.thickness(skin, 0.4, 1);
    assert_eq!(of(&f.composites()), (None, None));
}

/// A shape or basis whose representation stands in another by a transformation is not in the
/// part's coordinates, and that is said. A flat pattern has one by the practice.
#[test]
fn a_transformed_representation_is_said() {
    let mut p = plate("PLY_LAMINATE", &FOUR[..1], 0.0);
    let f = &mut p.file;
    let at = f.point([1.0, 2.0, 3.0]);
    let point = |f: &mut File| f.add(format!("SHAPE_REPRESENTATION('',(#{at}),#4)"));
    let (own, laid, flat) = (point(f), point(f), point(f));
    f.aspect(p.plies[0], "laid ply shape", laid);
    f.aspect(p.plies[0], "flat pattern ply shape", flat);
    let axes = f.add(format!("AXIS2_PLACEMENT_3D('',#{at},$,$)"));
    let by = f.add(format!(
        "ITEM_DEFINED_TRANSFORMATION('','',#{axes},#{axes})"
    ));
    for (kind, rep) in [
        ("", laid),
        ("FLAT_PATTERN_PLY_REPRESENTATION_RELATIONSHIP()", flat),
    ] {
        f.add(format!(
            "({kind}REPRESENTATION_RELATIONSHIP('','',#{own},#{rep})\
             REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{by})\
             SHAPE_REPRESENTATION_RELATIONSHIP())"
        ));
    }
    let c = f.composites();
    assert!(said(&c, laid, &UnreadKind::Transformed));
    assert_eq!(c.unread.len(), 1);
}

/// A percentage ply whose makeup is a zone's table (the practice's figure 11).
#[test]
fn a_percentage_ply_has_its_makeup() {
    let mut f = File::new();
    let (formation, part) = f.product("panel", "ply_laminate");
    let table = f.definition("PERCENTAGE_LAMINATE_TABLE", "", "", formation);
    f.made_from(part, table);
    let d = f.definition("PRODUCT_DEFINITION", "p", "", formation);
    f.uses(table, d);
    let makeup = f.definition("THICKNESS_LAMINATE_TABLE", "", "", formation);
    f.uses(d, makeup);
    let c = f.composites();
    assert_eq!(c.plies[0].kind, PlyKind::Percentage);
    assert_eq!(c.plies[0].table, Some(makeup));
}
