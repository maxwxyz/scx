// Written for solidcorex. Apache-2.0.
//! The groups and searches against the plain search they replace, and the work of a walk,
//! counted: it goes by what the file has, not by how often a part is used.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::Ordering;

use scx_num::hash::Rng;
use scx_p21::Limit;
use scx_p21::P21Error;
use scx_p21::product::{Definition, Link, MAX_VISITS, ProductStructure, Representation, read};
use scx_p21::units::Context;

use super::{Copies, Duplicates, Related, Searches};
use crate::products::{Lengths, MAX_LOOKED_AT, MAX_SEARCHED, ProductTree, World, tree};
use crate::report::ImportWarning;
use crate::shapes::{Alternatives, given};
use crate::tessellated::Holders;

/// `n` representations, joined by `links`.
fn structure(n: usize, links: &[(usize, usize)]) -> ProductStructure {
    let representation = |entity| Representation {
        entity,
        kind: String::new(),
        name: String::new(),
        items: Vec::new(),
        context: None,
        units: Context::default(),
    };
    let link = |(&(rep_1, rep_2), entity)| Link {
        entity,
        rep_1,
        rep_2,
        transformation: None,
    };
    ProductStructure {
        representations: (0..n as u64).map(representation).collect(),
        links: links.iter().zip(1_000_000..).map(link).collect(),
        ..ProductStructure::default()
    }
}

/// The search as it was made at each use: `start`, those related to it, and so on, in the order
/// of the relationships.
fn plainly(ps: &ProductStructure, start: usize) -> Vec<usize> {
    let mut found = vec![start];
    let mut at = 0;
    while let Some(&r) = found.get(at) {
        at += 1;
        for link in &ps.links {
            for (one, other) in [(link.rep_1, link.rep_2), (link.rep_2, link.rep_1)] {
                if one == r && !found.contains(&other) {
                    found.push(other);
                }
            }
        }
    }
    found
}

#[test]
fn the_groups_and_searches_are_those_of_a_plain_search() {
    let mut rng = Rng::new(0x5EA2);
    let (mut closed, mut said) = ([0, 0], [0, 0]);
    let none = |_: &[usize]| Duplicates::default();
    for round in 0..600 {
        let mut pick = |n: usize| usize::try_from(rng.next_u64() % n as u64).unwrap();
        let n = 1 + pick(24);
        // With some twice, some either way round and some of one representation alone.
        let mut links: Vec<_> = (0..pick(2 * n)).map(|_| (pick(n), pick(n))).collect();
        if round % 3 == 0 {
            // A tree in any order.
            links = (1..n).map(|r| (r, pick(r))).collect();
            for at in 1..links.len() {
                links.swap(at, pick(at + 1));
            }
        }
        // Those a part keeps apart: any, or from one place on.
        let (parts, from) = (1 + pick(4), pick(n));
        let any = pick(2) == 0;
        let apart = |r: usize| {
            if any {
                r % parts
            } else {
                usize::from(r >= from)
            }
        };
        let apart: Vec<usize> = (0..n).map(apart).collect();
        let mut ps = structure(n, &links);
        let shapes: Vec<usize> = (0..pick(4)).map(|_| pick(n)).collect();
        ps.definitions.push(Definition {
            entity: 1,
            id: String::new(),
            description: String::new(),
            formation: None,
            revision: String::new(),
            product: None,
            shapes: shapes.clone(),
        });
        let related = Related::new(&ps);
        let copies = [vec![0; n], apart.clone()].map(|apart| Copies::new(&related, &apart));
        let sorted = |mut all: Vec<usize>| {
            all.sort_unstable();
            all.dedup();
            all
        };
        for r in 0..n {
            let plainly = plainly(&ps, r);
            let all = sorted(plainly.clone());
            assert_eq!(related.group(r), all[0]);
            for (at, copies) in copies.iter().enumerate() {
                let mut same = plainly.clone();
                same.retain(|&other| at == 0 || apart[other] == apart[r]);
                let mut searches = Searches::new(usize::MAX);
                for again in [false, true] {
                    let (found, certain) = searches.from(&related, copies, r, none);
                    assert!(certain);
                    assert_eq!(*found, *same, "{r} of {links:?}, {apart:?}, {again}");
                }
                // With no work left it is the same, or what is after the start is in the order of
                // the file.
                let (found, certain) = Searches::new(0).from(&related, copies, r, none);
                assert!(certain);
                let in_order = copies.closed[copies.shape(r)];
                closed[usize::from(in_order)] += 1;
                let mut rest = sorted(same.clone());
                rest.retain(|&other| other != r);
                let by_file = [vec![r], rest].concat();
                assert_eq!(*found, *if in_order { &same } else { &by_file });
                // With work for the duplicates alone the first to list each is the same; and with
                // little, that is so or it is said.
                let listings: Vec<(u64, usize, usize)> = (0..pick(6))
                    .map(|_| (pick(3) as u64, same[pick(same.len())], pick(2)))
                    .collect();
                for work in [usize::MAX, pick(12)] {
                    let mut searches = Searches::new(0);
                    searches.left.duplicates = work;
                    let of = |_: &[usize]| Duplicates::new(listings.iter().copied());
                    let (found, certain) = searches.from(&related, copies, r, of);
                    assert_eq!(sorted(found.to_vec()), sorted(same.clone()));
                    assert_eq!(found[0], r);
                    let differ = |item: u64| {
                        let mut of = listings.iter().filter(|l| l.0 == item).map(|l| l.2);
                        let first = of.next();
                        of.any(|place| Some(place) != first)
                    };
                    let first = |order: &[usize], item: u64| {
                        let lists = |r: &&usize| listings.iter().any(|l| (l.0, l.1) == (item, **r));
                        order.iter().find(lists).copied()
                    };
                    let mut differing = (0..3).filter(|&item| differ(item));
                    let kept = differing.all(|i| first(&found, i) == first(&same, i));
                    assert!(
                        kept || !certain,
                        "{r} of {links:?}, {apart:?}, {listings:?}"
                    );
                    assert!(certain || work != usize::MAX);
                    said[usize::from(certain)] += 1;
                }
            }
        }
        let own = sorted(shapes.iter().flat_map(|&s| plainly(&ps, s)).collect());
        let given = given(&ps, &ps.definitions[0], &related, &Alternatives::new());
        let given: Vec<usize> = given.iter().map(|g| g.rep).collect();
        assert_eq!(given, own, "{shapes:?} of {links:?}");
        for r in 0..n {
            assert_eq!(related.is_of_part(r, 0), own.contains(&r));
        }
    }
    assert!(closed.iter().all(|&n| n > 1_000), "{closed:?}");
    assert!(said.iter().all(|&n| n > 100), "{said:?}");
}

/// Chains, rings and stars of 20,000 representations: a search looks at each relationship once
/// from either side, and stops where it has them all.
#[test]
fn a_long_chain_a_ring_and_a_star_are_searched_in_one_pass() {
    let n = 20_000;
    let chain: Vec<_> = (1..n).map(|r| (r - 1, r)).collect();
    let ring: Vec<_> = (0..n).map(|r| (r, (r + 1) % n)).collect();
    let star: Vec<_> = (1..n).map(|r| (0, r)).collect();
    for links in [chain, ring, star] {
        let related = Related::new(&structure(n, &links));
        for start in [0, n / 2, n - 1] {
            assert_eq!(related.group(start), 0);
            let before = related.looked_at.load(Ordering::Relaxed);
            let copies = Copies::new(&related, &[]);
            let none = |_: &[usize]| Duplicates::default();
            let (found, _) = Searches::new(0).from(&related, &copies, start, none);
            assert_eq!(found.len(), n);
            assert!(related.looked_at.load(Ordering::Relaxed) - before <= 2 * links.len());
        }
    }
}

const HEADER: &str = "ISO-10303-21;\nHEADER;FILE_DESCRIPTION(('t'),'2;1');\
FILE_NAME('t','',(''),(''),'','','');FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));ENDSEC;\nDATA;\n\
#1=PRODUCT_DEFINITION_CONTEXT('part definition',#2,'design');#2=APPLICATION_CONTEXT('');\n\
#3=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));\
#4=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));\
#5=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#3,#4))\
REPRESENTATION_CONTEXT('',''));\n\
#6=AXIS2_PLACEMENT_3D('',#7,$,$);#7=CARTESIAN_POINT('',(0.,0.,0.));\
#8=AXIS2_PLACEMENT_3D('',#9,$,$);#9=CARTESIAN_POINT('',(5.,0.,0.));\n\
#10=MANIFOLD_SOLID_BREP('',#11);#11=CLOSED_SHELL('',());";

/// `levels` parts, each used twice in the one before, so that the last has two to the power of
/// their number less one uses. Every use of it is placed 5 mm along x. Its shape is #1000, and
/// `shape` has the rest of that.
fn doubled(levels: u64, shape: &str) -> ProductStructure {
    let mut text = HEADER.to_owned();
    for level in 0..levels {
        let part = 100_000 + 100 * level;
        let last = level + 1 == levels;
        writeln!(
            text,
            "#{}=PRODUCT('p{level}','p{level}','',());#{}=PRODUCT_DEFINITION_FORMATION('','',#{});\
             #{part}=PRODUCT_DEFINITION('','',#{},#1);#{}=PRODUCT_DEFINITION_SHAPE('','',#{part});\
             #{}=SHAPE_DEFINITION_REPRESENTATION(#{},#{});",
            part + 1,
            part + 2,
            part + 1,
            part + 2,
            part + 3,
            part + 4,
            part + 3,
            if last { 1000 } else { part + 5 },
        )
        .unwrap();
        if last {
            break;
        }
        let of = |level: u64| {
            if level + 1 == levels {
                1000
            } else {
                100_005 + 100 * level
            }
        };
        writeln!(text, "#{}=SHAPE_REPRESENTATION('',(#6,#8),#5);", part + 5).unwrap();
        for n in [part + 10, part + 20] {
            writeln!(
                text,
                "#{n}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#{part},#{},$);\
                 #{}=PRODUCT_DEFINITION_SHAPE('','',#{n});\
                 #{}=ITEM_DEFINED_TRANSFORMATION('','',#6,#8);\
                 #{}=(REPRESENTATION_RELATIONSHIP('','',#{},#{})\
                 REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{})\
                 SHAPE_REPRESENTATION_RELATIONSHIP());\
                 #{}=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{},#{});",
                part + 100,
                n + 1,
                n + 2,
                n + 3,
                of(level + 1),
                part + 5,
                n + 2,
                n + 4,
                n + 3,
                n + 1,
            )
            .unwrap();
        }
    }
    text += shape;
    text += "\nENDSEC;\nEND-ISO-10303-21;";
    let ex = scx_p21::parse(&text).unwrap().exchange;
    read(&ex).unwrap()
}

/// `n` representations from #`first` on that list a placement, each related to the next.
fn chain(first: u64, n: u64) -> String {
    let reps = (first..first + n).map(|r| format!("#{r}=SHAPE_REPRESENTATION('',(#6),#5);"));
    let links = (first..first + n - 1).map(|r| {
        let link = r + n;
        format!(
            "#{link}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{r},#{});",
            r + 1
        )
    });
    reps.chain(links).collect()
}

/// What a walk of `ps` gives, and how many representations it looked at to find those related.
fn walked(ps: &ProductStructure) -> (ProductTree, Vec<ImportWarning>, usize) {
    walked_with(ps, Alternatives::new())
}

/// The same with the shapes in `alternatives` marked so, and #30000 to #39999 in inches.
fn walked_with(
    ps: &ProductStructure,
    alternatives: Alternatives,
) -> (ProductTree, Vec<ImportWarning>, usize) {
    let related = Related::new(ps);
    let mm = |entity| {
        let inches = (30_000..40_000).contains(&entity);
        Ok(if inches { 25.4 } else { 1.0 })
    };
    let one = || ps.representations.iter().map(|r| (r.entity, mm(r.entity)));
    let lengths = Lengths {
        bodies: one().collect(),
        meshes: one().collect(),
    };
    let (meshes, mut holders) = (BTreeMap::new(), Holders::default());
    let (tree, warnings) =
        tree(ps, &related, &lengths, &meshes, &mut holders, alternatives).unwrap();
    (tree, warnings, related.looked_at.load(Ordering::Relaxed))
}

/// A shape of 500 related representations, the last of which has a solid. Its part is used once,
/// and 32,768 times, more often than the walk visits representations: the related ones are looked
/// for once.
#[test]
fn a_part_used_many_times_has_its_representations_looked_for_once() {
    let shape = chain(1000, 499)
        + "#1998=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#10,#6),#5);\
           #1999=SHAPE_REPRESENTATION_RELATIONSHIP('','',#1998,#1498);";
    for (levels, uses) in [(1, 1), (16, 1 << 15)] {
        let (tree, warnings, looked_at) = walked(&doubled(levels, &shape));
        let parts = levels as usize;
        assert_eq!(tree.instances.len(), 2 * uses - 1);
        // One for each other part, whose shape is one representation.
        assert_eq!(looked_at, 500 + parts - 1);
        assert!(tree.placed.iter().all(|p| p.representation == 1998));
        if uses == 1 {
            assert_eq!((tree.placed.len(), warnings.len()), (1, 0));
            continue;
        }
        // The walk visits 100,000, 501 for each part and the ones above it.
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(!tree.placed.is_empty());
        assert!(tree.placed.len() <= MAX_VISITS / 500);
        // What no limit leaves out is where it is: 5 mm along x for each level above.
        let last = tree.instances.last().unwrap();
        let World::Placed(at) = last.world else {
            panic!("{last:?}")
        };
        assert_eq!(at.translation_part().x, 75.0);
    }
}

/// The same where a mapped item copies the shape.
#[test]
fn a_shape_copied_many_times_is_searched_once() {
    let shape = "#1000=SHAPE_REPRESENTATION('',(#20,#6),#5);\
                 #20=MAPPED_ITEM('',#21,#8);#21=REPRESENTATION_MAP(#6,#2000);"
        .to_owned()
        + &chain(2000, 500);
    let counts = [1, 16].map(|levels| {
        let (_, _, looked_at) = walked(&doubled(levels, &shape));
        looked_at - usize::try_from(levels).unwrap()
    });
    // Each relationship from either side, but for what the last has: all are found by then.
    assert_eq!(counts, [2 * 499 - 1; 2]);
}

/// Representations that nest in one another by mapped items, 400 in a ring of relationships, each
/// with a mapped item of the ring: the walk ends at its limits, and those that nest too deep are
/// said once each.
#[test]
fn shapes_that_copy_themselves_end_at_the_limits() {
    let n = 400;
    let mut shape = String::new();
    for r in 0..n {
        writeln!(
            shape,
            "#{}=SHAPE_REPRESENTATION('',(#{},#6),#5);#{}=MAPPED_ITEM('',#{},#8);\
             #{}=REPRESENTATION_MAP(#6,#{});#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{},#{});",
            1000 + r,
            2000 + r,
            2000 + r,
            3000 + r,
            3000 + r,
            1000 + (r + 7) % n,
            4000 + r,
            1000 + r,
            1000 + (r + 1) % n,
        )
        .unwrap();
    }
    let (tree, warnings, looked_at) = walked(&doubled(1, &shape));
    assert!(tree.placed.is_empty());
    let (mut deep, mut many) = (0, 0);
    for w in &warnings {
        let ImportWarning::AssemblyLeftOut(e) = w else {
            panic!("{w:?}")
        };
        match **e {
            P21Error::Exhausted(Limit::TooDeep { .. }) => deep += 1,
            P21Error::Exhausted(Limit::TooManyInstances { .. }) => many += 1,
            ref other => panic!("{other:?}"),
        }
    }
    assert_eq!((deep, many), (n, 1));
    // One search for each of the shapes that can be copied at most.
    assert!(looked_at <= n * (2 * n + 1), "{looked_at}");
}

/// The limits on what a walk looks at that `warnings` say.
fn looked_at_limits(warnings: &[ImportWarning]) -> usize {
    let is = |w: &&ImportWarning| {
        let ImportWarning::AssemblyLeftOut(e) = w else {
            return false;
        };
        let P21Error::Exhausted(Limit::TooManyInstances { limit, .. }) = **e else {
            return false;
        };
        limit == MAX_LOOKED_AT
    };
    warnings.iter().filter(is).count()
}

/// A part whose main shape has a mapped item of each of its `n` alternatives. All are one group:
/// an alternative is three representations in a chain, the first of which is related to the main
/// shape and the last of which has the solid. All are placed, whichever relationships come first;
/// and also where the second is related to the first of the next alternative too, so that a way
/// leads round through the others and the work for the searches does not suffice.
#[test]
fn many_alternatives_joined_to_one_shape_are_all_placed() {
    let n = 3_300;
    let ids: Vec<_> = (10_000..10_000 + n).map(|id| format!("#{id}")).collect();
    // The numbers of the relationships of the main shape and `a`, of `a` and `b`, and of `b` and
    // the next `a`.
    for (main_a, a_b, b_next) in [
        (70_000, 80_000, None),
        (80_000, 70_000, None),
        (70_000, 80_000, Some(75_000)),
    ] {
        let mut shape = format!(
            "#1000=SHAPE_REPRESENTATION('',(#10,{},#6),#5);",
            ids.join(",")
        );
        for i in 0..n {
            let (a, b, c) = (20_000 + i, 30_000 + i, 40_000 + i);
            writeln!(
                shape,
                "#{}=MAPPED_ITEM('',#{},#8);#{}=REPRESENTATION_MAP(#6,#{a});\
                 #{a}=SHAPE_REPRESENTATION('',(#6),#5);#{b}=SHAPE_REPRESENTATION('',(#6),#5);\
                 #{c}=SHAPE_REPRESENTATION('',(#10,#6),#5);\
                 #{}=SHAPE_DEFINITION_REPRESENTATION(#100003,#{a});\
                 #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#1000,#{a});\
                 #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{a},#{b});\
                 #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{b},#{c});",
                10_000 + i,
                50_000 + i,
                50_000 + i,
                60_000 + i,
                main_a + i,
                a_b + i,
                90_000 + i,
            )
            .unwrap();
            if let Some(b_next) = b_next.filter(|_| i + 1 < n) {
                writeln!(
                    shape,
                    "#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{b},#{});",
                    b_next + i,
                    a + 1,
                )
                .unwrap();
            }
        }
        let marked = (20_000..20_000 + n).map(|a| (100_000, a)).collect();
        let (tree, warnings, looked_at) = walked_with(&doubled(1, &shape), marked);
        assert_eq!((tree.placed.len(), tree.alternatives.len()), (3_301, 3_300));
        assert_eq!(looked_at_limits(&warnings), 0);
        // The work of the searches: by the alternatives, or up to its limit.
        if b_next.is_none() {
            assert!(looked_at < 100_000, "{looked_at}");
        } else {
            assert!(looked_at > MAX_SEARCHED - 100_000, "{looked_at}");
            assert!(looked_at < MAX_SEARCHED + 100_000, "{looked_at}");
        }
    }
}

/// `n` alternatives of a part, each copied by its main shape #1000, which has the solid too: the
/// chain #20000, #40000, #30000 of representations and so on, the first related to the main shape.
/// #30000 is in inches and has the solid, `with` has it too in the unit it is read in. `links` has
/// the numbers of the relationships of the main shape and the first, and of the first and the
/// second; `round`, that the second is related to the first of the next too, so that a way leads
/// round through the others.
fn in_two_units(
    n: u64,
    with: u64,
    links: [u64; 2],
    round: bool,
) -> (ProductTree, Vec<ImportWarning>) {
    let maps: Vec<_> = (10_000..10_000 + n).map(|id| format!("#{id}")).collect();
    let mut shape = format!(
        "#1000=SHAPE_REPRESENTATION('',(#10,{},#6),#5);",
        maps.join(",")
    );
    for i in 0..n {
        let [a, b, c] = [20_000 + i, 40_000 + i, 30_000 + i];
        let solid = |rep: u64| if rep == with + i { "#10," } else { "" };
        write!(
            shape,
            "#{}=MAPPED_ITEM('',#{},#8);#{}=REPRESENTATION_MAP(#6,#{a});\
             #{a}=SHAPE_REPRESENTATION('',({}#6),#5);#{b}=SHAPE_REPRESENTATION('',({}#6),#5);\
             #{c}=SHAPE_REPRESENTATION('',(#10,#6),#5);\
             #{}=SHAPE_DEFINITION_REPRESENTATION(#100003,#{a});\
             #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#1000,#{a});\
             #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{a},#{b});\
             #{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{b},#{c});",
            10_000 + i,
            50_000 + i,
            50_000 + i,
            solid(a),
            solid(b),
            60_000 + i,
            links[0] + i,
            links[1] + i,
            90_000 + i,
        )
        .unwrap();
        if round && i + 1 < n {
            let next = a + 1;
            write!(
                shape,
                "#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{b},#{next});",
                75_000 + i
            )
            .unwrap();
        }
    }
    let marked = (20_000..20_000 + n).map(|a| (100_000, a)).collect();
    let (tree, warnings, looked_at) = walked_with(&doubled(1, &shape), marked);
    assert_eq!(looked_at > MAX_SEARCHED - 100_000, round, "{looked_at}");
    let n = usize::try_from(n).unwrap();
    assert_eq!((tree.placed.len(), tree.alternatives.len()), (n + 1, n));
    assert_eq!(looked_at_limits(&warnings), 0);
    (tree, warnings)
}

/// How often `warnings` say that listings in several units were not all compared.
fn not_compared(warnings: &[ImportWarning]) -> usize {
    let said = ImportWarning::ListingsNotCompared {
        limit: MAX_SEARCHED,
    };
    warnings.iter().filter(|&w| *w == said).count()
}

/// A solid that a copied shape lists in millimetres and in inches is placed by the first of the
/// two, on the representation copied or on the one after it, at the size it is read in: 1, not
/// 25.4. This holds where the work does not suffice to search all of each shape, too, down to the
/// last.
#[test]
fn a_solid_listed_in_two_units_is_placed_by_the_first_past_the_limit_too() {
    for with in [20_000, 40_000] {
        for round in [false, true] {
            let (tree, warnings) = in_two_units(3_300, with, [70_000, 80_000], round);
            assert_eq!(not_compared(&warnings), 0);
            for (at, p) in tree.placed.iter().skip(1).enumerate() {
                let i = at as u64;
                assert_eq!(
                    (p.mapped_by.as_slice(), p.representation),
                    (&[10_000 + i][..], with + i)
                );
                let World::Placed(world) = p.world else {
                    panic!("{p:?}")
                };
                let (x, y, z) = (world.x_axis(), world.y_axis(), world.z_axis());
                assert_eq!([x.x, y.y, z.z], [1.0; 3], "{p:?}");
                assert_eq!(world.translation_part().x, 5.0);
            }
        }
    }
}

/// Where the work does not suffice for the first listings either, that is said, once. All are
/// placed, and what the representation that is copied lists is placed by it all the same.
#[test]
fn a_listing_that_may_not_be_the_first_is_said_once() {
    // Each search goes through the main shape before it comes to the second of the alternative,
    // so one takes `n` relationships.
    let n = 4_700;
    let (_, warnings) = long_way(n, 41_000_000);
    assert_eq!(not_compared(&warnings), 1, "{warnings:?}");
    let (tree, warnings) = long_way(n, 20_000);
    assert_eq!(not_compared(&warnings), 0, "{warnings:?}");
    let firsts = tree.placed.iter().skip(1).zip(20_000..);
    assert!(firsts.into_iter().all(|(p, a)| p.representation == a));
}

/// As [`in_two_units`], but with one more between the first of each alternative and the two that
/// list the solid, so that the way to them is as long as that to the main shape's others.
fn long_way(n: u64, with: u64) -> (ProductTree, Vec<ImportWarning>) {
    let maps: Vec<_> = (10_000..10_000 + n).map(|id| format!("#{id}")).collect();
    let mut shape = format!(
        "#1000=SHAPE_REPRESENTATION('',(#10,{},#6),#5);",
        maps.join(",")
    );
    for i in 0..n {
        let (a, m, b, c) = (20_000 + i, 40_000 + i, 41_000_000 + i, 30_000 + i);
        let solid = |rep: u64| if rep == with + i { "#10," } else { "" };
        let rep = |id: u64, solid: &str| format!("#{id}=SHAPE_REPRESENTATION('',({solid}#6),#5);");
        shape += &[
            format!("#{}=MAPPED_ITEM('',#{},#8);", 10_000 + i, 50_000 + i),
            format!("#{}=REPRESENTATION_MAP(#6,#{a});", 50_000 + i),
            rep(a, solid(a)),
            rep(m, ""),
            rep(b, solid(b)),
            rep(c, "#10,"),
            format!(
                "#{}=SHAPE_DEFINITION_REPRESENTATION(#100003,#{a});",
                60_000 + i
            ),
        ]
        .concat();
        let next = if i + 1 < n { a + 1 } else { b };
        let links = [(1000, a), (a, m), (m, next), (m, b), (m, c)];
        for ((one, other), at) in links.into_iter().zip(1..) {
            write!(
                shape,
                "#{}=SHAPE_REPRESENTATION_RELATIONSHIP('','',#{one},#{other});",
                1_000_000 * at + i
            )
            .unwrap();
        }
    }
    let marked = (20_000..20_000 + n).map(|a| (100_000, a)).collect();
    let (tree, warnings, _) = walked_with(&doubled(1, &shape), marked);
    let n = usize::try_from(n).unwrap();
    assert_eq!((tree.placed.len(), tree.alternatives.len()), (n + 1, n));
    (tree, warnings)
}

/// The limit on what a walk looks at is met two mapped items deep, and said once. The alternative
/// is there so that the walk goes on where no body of the main shape can be placed any more.
#[test]
fn the_limit_met_in_nested_mapped_items_is_said_once() {
    let ids = |from: u64, n: u64| {
        let ids: Vec<_> = (from..from + n).map(|id| format!("#{id}")).collect();
        ids.join(",")
    };
    let (maps, solids) = (1_000, 11_000);
    let mut shape = format!(
        "#1000=SHAPE_REPRESENTATION('',(#20,#6),#5);#20=MAPPED_ITEM('',#21,#8);\
         #21=REPRESENTATION_MAP(#6,#1001);#1001=SHAPE_REPRESENTATION('',({},#6),#5);\
         #22=REPRESENTATION_MAP(#6,#1002);#1002=SHAPE_REPRESENTATION('',({},#6),#5);\
         #1003=SHAPE_REPRESENTATION('',(#10,#6),#5);\
         #1004=SHAPE_DEFINITION_REPRESENTATION(#100003,#1003);",
        ids(2_000, maps),
        ids(10_000, solids),
    );
    for i in 2_000..2_000 + maps {
        writeln!(shape, "#{i}=MAPPED_ITEM('',#22,#8);").unwrap();
    }
    for i in 10_000..10_000 + solids {
        writeln!(shape, "#{i}=MANIFOLD_SOLID_BREP('',#11);").unwrap();
    }
    let marked = Alternatives::from([(100_000, 1003)]);
    let (tree, warnings, _) = walked_with(&doubled(1, &shape), marked);
    assert_eq!((tree.placed.len(), tree.alternatives.len()), (10_000, 0));
    assert_eq!(looked_at_limits(&warnings), 1, "{warnings:?}");
}
