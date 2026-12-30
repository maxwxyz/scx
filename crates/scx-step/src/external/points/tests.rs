// Written for solidcorex. Apache-2.0.
//! What the binding reads and copies is paid for before it is read: each count here is of the reads
//! themselves, not of the budget.

#![allow(clippy::unwrap_used)]

use scx_p21::Header;

use super::*;

/// What was read: names looked up, records, parameters and bytes of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reads {
    sources: u64,
    records: u64,
    params: u64,
    bytes: usize,
}

impl Reads {
    fn add(&mut self, seen: Seen) {
        match seen {
            Seen::Source => self.sources += 1,
            Seen::Record => self.records += 1,
            Seen::Param => self.params += 1,
            Seen::Text(n) => self.bytes += n,
        }
    }
}

/// Binds the points `root` takes from `part`, with `limit` units: what was read, the units used,
/// and whether it came to an end.
fn bound(root: &Exchange, part: &Exchange, limit: u64) -> (Reads, u64, bool) {
    let files = BTreeMap::from([("root", root), ("part", part)]);
    let delivery = Delivery::new("root", files).unwrap();
    let (mut reads, mut budget) = (Reads::default(), Budget::new(limit));
    let got = delivery.bind(Targets::Points, &mut budget, &Stop::new(), |s| reads.add(s));
    (reads, budget.used(), got.is_ok())
}

fn point(name: String) -> Instance {
    let at = Param::List(vec![Param::Real(1.); 3]);
    Instance::simple("CARTESIAN_POINT", vec![Param::Str(name), at])
}

fn data(instances: Vec<(u64, Instance)>) -> Exchange {
    Exchange::new(Header::default(), DataSection::new(None, instances).0)
}

/// A file of `count` references to the one point of another, named `name`.
fn pair(count: u64, name: String) -> (Exchange, Exchange) {
    let mut root = data(Vec::new());
    let names: Vec<_> = (1..=count).map(|id| format!("#{id}=<part#p>;")).collect();
    root.reference = Some(names.concat());
    let mut part = data(vec![(7, point(name))]);
    part.anchor = Some("<p>=#7;".to_owned());
    (root, part)
}

#[test]
fn each_copy_of_a_direction_pays_for_its_name_and_can_be_stopped() {
    let (root, _) = pair(2, String::new());
    let stop = Stop::new();
    let bind = |bytes, limit| -> Result<u64, Unbound> {
        let name = Param::Str("x".repeat(bytes));
        let ratios = Param::List(vec![Param::Int(1), Param::Int(0)]);
        let direction = Instance::simple("DIRECTION", vec![name, ratios]);
        let mut part = data(vec![(7, direction)]);
        part.anchor = Some("<p>=#7;".to_owned());
        let files = BTreeMap::from([("root", &root), ("part", &part)]);
        let delivery = Delivery::new("root", files).unwrap();
        let mut budget = Budget::new(limit);
        let bound = delivery.bind_points_and_directions(&mut budget, &stop)?;
        assert!(bound.findings.is_empty());
        assert_eq!(bound.exchange.len(), 2);
        Ok(budget.used())
    };
    // At 32 parts of 64 bytes per unit, each 4096-byte name adds exactly two units.
    let used = bind(4096, u64::MAX).unwrap();
    assert_eq!(used, bind(0, u64::MAX).unwrap() + 4);
    assert!(matches!(bind(4096, used - 1), Err(Unbound::Exhausted(_))));
    assert_eq!(bind(4096, used), Ok(used));
    stop.set();
    assert!(matches!(bind(4096, used), Err(Unbound::Stopped(_))));
}

#[test]
fn a_short_grant_reads_no_more_than_it_pays_for() {
    let (mut root, part) = pair(5000, String::new());
    root.sections = data((6000..9000).map(|id| (id, point(String::new()))).collect()).sections;
    assert_eq!(bound(&root, &part, 0), (Reads::default(), 1, false));
    let (all, used, done) = bound(&root, &part, u64::MAX);
    assert!(done);
    assert_eq!((all.sources, all.records), (5000, 8000));
    for limit in [1, 10, 777, used - 1] {
        let (reads, _, done) = bound(&root, &part, limit);
        assert!(!done);
        assert!(reads.sources + reads.records <= limit, "{limit}: {reads:?}");
        assert!(reads.params <= limit * PARTS_PER_UNIT, "{limit}: {reads:?}");
    }
    assert_eq!(bound(&root, &part, used), (all, used, true));
}

#[test]
fn a_stop_ends_even_an_empty_file_and_the_middle_of_a_list() {
    let empty = Exchange::default();
    let delivery = Delivery::new("root", BTreeMap::from([("root", &empty)])).unwrap();
    let stop = Stop::new();
    stop.set();
    let mut budget = Budget::unlimited();
    assert!(matches!(
        delivery.bind_points(&mut budget, &stop),
        Err(Unbound::Stopped(_))
    ));
    assert_eq!(budget.used(), 0);

    let list = Param::List(vec![Param::Real(1.); 64_000]);
    let root = data(vec![(9, Instance::simple("COORDINATES_LIST", vec![list]))]);
    let delivery = Delivery::new("root", BTreeMap::from([("root", &root)])).unwrap();
    let (stop, mut reads) = (Stop::new(), Reads::default());
    let got = delivery.bind(Targets::Points, &mut Budget::unlimited(), &stop, |s| {
        reads.add(s);
        if reads.params == 1000 {
            stop.set();
        }
    });
    assert!(matches!(got, Err(Unbound::Stopped(_))));
    assert!(reads.params < 1000 + PARTS_PER_UNIT, "{reads:?}");
    // The same by the grant: the list isn't gone through to learn its price.
    let (reads, _, done) = bound(&root, &root, 10);
    assert!(!done && reads.params <= 10 * PARTS_PER_UNIT, "{reads:?}");
}

/// Every text that is copied has its price: `long` bytes of it cost `long / 2048` units.
#[test]
fn a_long_text_costs_its_length_wherever_it_stands() {
    let long = 1 << 20;
    let text = "n".repeat(long);
    let (root, part) = pair(1, String::new());
    let (_, plain, _) = bound(&root, &part, u64::MAX);
    let record = |name: &str, value: Param| data(vec![(9, Instance::simple(name, vec![value]))]);
    let typed = Param::Typed {
        name: text.clone(),
        value: Box::new(Param::Int(1)),
    };
    let mut cases = vec![("a point's name", pair(1, text.clone()))];
    let local = [
        ("a record's keyword", record(&text, Param::Unset)),
        ("a typed keyword", record("A", typed)),
        ("an enumeration", record("A", Param::Enum(text.clone()))),
        ("a binary", record("A", Param::Binary(text.clone()))),
    ];
    for (what, data) in local {
        let mut root = root.clone();
        root.sections = data.sections;
        cases.push((what, (root, part.clone())));
    }
    let mut header = root.clone();
    header.header.records = vec![Record::new("FILE_NAME", vec![Param::Str(text.clone())])];
    cases.push(("the header", (header, part.clone())));
    let mut anchor = root.clone();
    anchor.anchor = Some(text);
    cases.push(("the anchors", (anchor, part.clone())));
    for (what, (root, part)) in cases {
        let (reads, used, done) = bound(&root, &part, u64::MAX);
        assert!(done && reads.bytes >= long, "{what}: {reads:?}");
        let price = long as u64 / (BYTES_PER_PART as u64 * PARTS_PER_UNIT);
        assert!(
            (plain + price - 1..=plain + price + 6).contains(&used),
            "{what}: {used}"
        );
        // Refused before it is copied.
        let (reads, _, done) = bound(&root, &part, price);
        assert!(!done && reads.bytes < long, "{what}: {reads:?}");
    }
}

/// A file of `count` references to one placement of another. Its point's name is `long` bytes.
fn placed(count: u64, long: usize) -> (Exchange, Exchange) {
    let (root, _) = pair(count, String::new());
    let direction = |ratios: [f64; 3]| {
        let ratios = Param::List(ratios.map(Param::Real).to_vec());
        Instance::simple("DIRECTION", vec![Param::Str(String::new()), ratios])
    };
    let refs = [8, 9, 10].map(Param::Ref);
    let mut params = vec![Param::Str(String::new())];
    params.extend(refs);
    let mut part = data(vec![
        (7, Instance::simple("AXIS2_PLACEMENT_3D", params)),
        (8, point("n".repeat(long))),
        (9, direction([0., 0., 1.])),
        (10, direction([1., 0., 0.])),
    ]);
    part.anchor = Some("<p>=#7;".to_owned());
    (root, part)
}

/// Binds the placements `root` takes from `part`, with `limit` units, as [`bound`].
fn bound_placed(root: &Exchange, part: &Exchange, limit: u64) -> (Reads, u64, bool) {
    let files = BTreeMap::from([("root", root), ("part", part)]);
    let delivery = Delivery::new("root", files).unwrap();
    let (mut reads, mut budget) = (Reads::default(), Budget::new(limit));
    let stop = Stop::new();
    let got = delivery.bind(Targets::Placements, &mut budget, &stop, |s| reads.add(s));
    (reads, budget.used(), got.is_ok())
}

#[test]
fn each_copy_of_a_placement_pays_for_all_it_brings() {
    let (root, part) = placed(1000, 0);
    let (all, used, done) = bound_placed(&root, &part, u64::MAX);
    assert!(done);
    // The reference and three numbers looked up, four records copied, each time.
    assert_eq!((all.sources, all.records), (4000, 4000));
    assert_eq!(bound_placed(&root, &part, used), (all, used, true));
    for limit in [0, 1, 7, 777, used - 1] {
        let (reads, _, done) = bound_placed(&root, &part, limit);
        assert!(!done);
        assert!(reads.sources + reads.records <= limit, "{limit}: {reads:?}");
        assert!(reads.params <= limit * PARTS_PER_UNIT, "{limit}: {reads:?}");
    }
    // The point's name of 4,096 bytes is 64 parts, so two units for each copy.
    let (_, long, done) = bound_placed(&root, &placed(1000, 4096).1, u64::MAX);
    assert!(done);
    assert_eq!(long, used + 2000);
}

#[test]
fn a_stop_between_two_parts_of_a_placement_is_heard() {
    let (root, part) = placed(5, 0);
    let files = BTreeMap::from([("root", &root), ("part", &part)]);
    let delivery = Delivery::new("root", files).unwrap();
    for at in 1..20 {
        let (stop, mut reads) = (Stop::new(), Reads::default());
        let got = delivery.bind(Targets::Placements, &mut Budget::unlimited(), &stop, |s| {
            reads.add(s);
            if reads.records == at {
                stop.set();
            }
        });
        assert!(matches!(got, Err(Unbound::Stopped(_))), "{at}");
        assert_eq!(reads.records, at);
    }
}

/// All names of a placement count, and one that passes the limit takes nothing from it.
#[test]
fn the_names_a_placement_brings_count_toward_the_limit() {
    let limit = crate::external::MAX_EXTERNAL_TEXT;
    for (long, copies) in [
        (limit, 1),
        (limit / 2, 2),
        (limit / 2 + 1, 1),
        (limit + 1, 0),
    ] {
        let (mut root, mut part) = placed(2, long);
        root.reference = Some(root.reference.unwrap() + "#3=<part#q>;");
        part.anchor = Some("<p>=#7;<q>=#9;".to_owned());
        let files = BTreeMap::from([("root", &root), ("part", &part)]);
        let delivery = Delivery::new("root", files).unwrap();
        let bound = delivery
            .bind_placements(&mut Budget::unlimited(), &Stop::new())
            .unwrap();
        let past: Vec<_> = (copies + 1..=2)
            .map(|source| Finding {
                source,
                document: "part",
                id: 8,
                problem: Problem::NameLimit,
            })
            .collect();
        assert_eq!(bound.findings, past, "{long}");
        assert_eq!(bound.exchange.len() as u64, 4 * copies + 1);
        assert_eq!(bound.exchange.get(3), part.get(9));
    }
}

/// The root's highest number leaves room for the three that one placement names, or not.
#[test]
fn a_root_without_numbers_left_says_so() {
    for (highest, copies) in [(u64::MAX - 6, 2), (u64::MAX - 5, 1), (u64::MAX, 0)] {
        let (mut root, part) = placed(2, 0);
        root.sections = data(vec![(highest, point(String::new()))]).sections;
        let files = BTreeMap::from([("root", &root), ("part", &part)]);
        let delivery = Delivery::new("root", files).unwrap();
        let bound = delivery
            .bind_placements(&mut Budget::unlimited(), &Stop::new())
            .unwrap();
        let without: Vec<_> = (copies + 1..=2)
            .map(|source| Finding {
                source,
                document: "part",
                id: 7,
                problem: Problem::NumberLimit,
            })
            .collect();
        assert_eq!(bound.findings, without, "{highest}");
        assert_eq!(bound.exchange.len() as u64, 1 + 4 * copies);
        assert_eq!(bound.exchange.get(highest), root.get(highest));
    }
}
