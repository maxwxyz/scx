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

use super::{Related, Searches};
use crate::products::{Lengths, ProductTree, World, tree};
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
    for _ in 0..400 {
        let mut pick = |n: usize| usize::try_from(rng.next_u64() % n as u64).unwrap();
        let n = 1 + pick(24);
        // With some twice, some either way round and some of one representation alone.
        let links: Vec<_> = (0..pick(2 * n)).map(|_| (pick(n), pick(n))).collect();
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
        let (related, mut searches) = (Related::new(&ps), Searches::default());
        let sorted = |mut all: Vec<usize>| {
            all.sort_unstable();
            all.dedup();
            all
        };
        for r in 0..n {
            let plainly = plainly(&ps, r);
            let all = sorted(plainly.clone());
            assert_eq!(related.group(r), all[0]);
            // All of them, and those of one of three shapes a part keeps apart.
            for shapes in [1, 3] {
                let is = |other: usize| other % shapes == r % shapes;
                let same: Vec<usize> = plainly.iter().copied().filter(|&r| is(r)).collect();
                let (found, passed) = related.search(r, same.len(), is);
                assert_eq!(found, same, "{r} of {links:?}");
                assert!(passed <= plainly.len() - same.len());
            }
            let all = |_| true;
            for again in [false, true] {
                let (found, _) = searches.from(&related, r, (plainly.len(), all));
                assert_eq!(*found, *plainly, "{again}");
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
            let (found, passed) = related.search(start, n, |_| true);
            assert_eq!((found.len(), passed), (n, 0));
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
    let related = Related::new(ps);
    let one = || ps.representations.iter().map(|r| (r.entity, Ok(1.0)));
    let lengths = Lengths {
        bodies: one().collect(),
        meshes: one().collect(),
    };
    let (meshes, mut holders) = (BTreeMap::new(), Holders::default());
    let (tree, warnings) = tree(
        ps,
        &related,
        &lengths,
        &meshes,
        &mut holders,
        Alternatives::new(),
    )
    .unwrap();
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
