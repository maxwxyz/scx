// Written for solidcorex (scx#561). Apache-2.0.
//! The unused records of a file written back with its parts: read, written with what the anchors
//! are now, read again. The truths are the records each test puts into the file of a box and the
//! places of the box's faces.

use super::*;
use scx_p21::protocol::Ap242Edition;
use scx_step::nets::{self, Anchor, Limits, Net, Nets, PartRecord};
use scx_step::pmi::FileItem;
use scx_step::write::{Element, KeptNets, NetCause, NetPlace, NewItem, Omitted, plan};

const SIZE: V = [40.0, 24.0, 10.0];

/// A file that was read: its bodies and what a caller keeps beside them.
struct Was {
    ex: Exchange,
    imp: Import,
    nets: Arc<Nets>,
}

impl Was {
    fn new(ex: Exchange) -> Self {
        let imp = run(|cx| import(&ex, &ReadOptions::default(), cx)).unwrap();
        assert!(imp.unbuilt.is_empty(), "{:?}", imp.unbuilt);
        let nets = nets::read(&ex, &ReadOptions::default(), &Limits::default()).unwrap();
        assert!(nets.left_out.is_empty());
        let nets = Arc::new(nets);
        Self { ex, imp, nets }
    }

    /// The bodies of the file as part 0 of another write.
    fn part(&self) -> Part<'_> {
        let bodies = self.imp.built.iter();
        Part {
            name: "Box",
            bodies: bodies.map(|b| Body::new("Box", &b.body)).collect(),
            ..Part::default()
        }
    }

    /// What an anchor is in [`Was::part`].
    fn now(&self, anchor: Anchor) -> Option<NewItem> {
        let built = || self.imp.built.iter().enumerate();
        let on = |body, item| {
            Some(NewItem::Item {
                part: 0,
                on: on(body, item),
            })
        };
        match anchor {
            Anchor::Part { .. } => Some(NewItem::Part(0)),
            Anchor::Body(entity) => {
                let body = built().find(|(_, b)| b.entity == entity)?.0;
                Some(NewItem::Body { part: 0, body })
            }
            Anchor::Item(FileItem::Face(id)) => {
                built().find_map(|(k, b)| on(k, Item::Face(b.faces.iter().find(|f| f.0 == id)?.1)))
            }
            Anchor::Item(FileItem::Edge(id)) => {
                built().find_map(|(k, b)| on(k, Item::Edge(b.edges.iter().find(|e| e.0 == id)?.1)))
            }
            Anchor::Item(FileItem::Vertex(id)) => built()
                .find_map(|(k, b)| on(k, Item::Vertex(b.vertices.iter().find(|v| v.0 == id)?.1))),
            Anchor::Pmi { record, .. } => Some(NewItem::Record { part: 0, record }),
            _ => None,
        }
    }

    fn kept(&self) -> KeptNets {
        KeptNets::new(Arc::clone(&self.nets), |anchor| self.now(anchor))
    }

    /// Writes the bodies with all nets and reads the file.
    fn again(&self) -> (Written, Self) {
        self.with(&keeping(self.kept()))
    }

    fn with(&self, opts: &WriteOptions) -> (Written, Self) {
        let w = run(|cx| write(&[self.part()], 0, opts, cx)).unwrap();
        let read = Self::new(parse(&w.clone().into_parts().0.text).unwrap().exchange);
        (w, read)
    }

    /// Which anchor an item is, told by where it is: the ends of an edge, the corners of a face.
    fn told(&self, id: u64) -> String {
        let anchor = self.nets.anchors[&id];
        let corners = |item: Item, b: &Brep| {
            let ends = |e: EdgeId| b.edge(e).unwrap().ends().to_vec();
            let mut all: Vec<VertexId> = match item {
                Item::Edge(e) => ends(e),
                Item::Vertex(v) => vec![v],
                Item::Face(f) | Item::Centre(f) => {
                    let face = b.face(f).unwrap();
                    let uses = face.loops().flat_map(scx_brep::Loop::uses);
                    uses.flat_map(|u| ends(u.edge().id())).collect()
                }
            };
            all.sort();
            all.dedup();
            let mut all: Vec<_> = all
                .into_iter()
                .map(|v| point(b, v).map(|x| x.round()))
                .collect();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap());
            format!("{all:?}")
        };
        match (anchor, self.now(anchor)) {
            (_, Some(NewItem::Item { on, .. })) => corners(on.item, &self.imp.built[on.body].body),
            (Anchor::Part { record, .. }, now) => format!("{record:?} {now:?}"),
            (Anchor::Pmi { record, entity, .. }, now) => format!("{record:?} {entity:?} {now:?}"),
            (_, now) => format!("{now:?}"),
        }
    }

    /// A net without its entity ids: each record with the place in the net or the anchor for each
    /// reference, and the anchors that name it.
    fn form(&self, net: &Net) -> Vec<String> {
        let label = |id: u64| match net.records.binary_search(&id) {
            Ok(k) => format!("<record {k}>"),
            Err(_) => format!("<{}>", self.told(id)),
        };
        let mut out = vec![format!(
            "{:?} {:?} {}",
            net.what,
            net.edition,
            label(net.root)
        )];
        for id in &net.records {
            let mut text = String::new();
            for r in self.nets.records.get(*id).unwrap().records() {
                text += &format!("{}{:?}", r.name, r.params);
            }
            let mut pieces = text.split("Ref(");
            let mut said = pieces.next().unwrap().to_owned();
            for piece in pieces {
                let (id, rest) = piece.split_once(')').unwrap();
                said += &(label(id.parse().unwrap()) + rest);
            }
            for by in self.nets.named.get(id).into_iter().flatten() {
                said += &format!(" in {}", self.told(*by));
            }
            out.push(said);
        }
        out
    }

    fn forms(&self) -> Vec<Vec<String>> {
        self.nets.nets.iter().map(|n| self.form(n)).collect()
    }
}

fn keeping(kept: KeptNets) -> WriteOptions {
    WriteOptions::default().without_validation().keeping(kept)
}

/// The ids of the records of `ex` of one kind.
fn all_of(ex: &Exchange, kind: &str) -> Vec<u64> {
    let all = ex.instances().filter(|(_, e)| e.has(kind));
    all.map(|(id, _)| id).collect()
}

/// `text` with `records` in it. In these, `@KIND` is the file's first record of that kind and
/// `@KIND.2` the third.
fn beside(text: &str, records: &str) -> Exchange {
    let ex = parse(text).unwrap().exchange;
    let mut said = String::new();
    let mut pieces = records.split('@');
    said += pieces.next().unwrap();
    for piece in pieces {
        let end = piece.find(|c: char| !(c.is_ascii_uppercase() || "_.0123456789".contains(c)));
        let (kind, rest) = piece.split_at(end.unwrap());
        let (kind, k) = kind.split_once('.').unwrap_or((kind, "0"));
        let id = all_of(&ex, kind)[k.parse::<usize>().unwrap()];
        said += &format!("#{id}{rest}");
    }
    let (data, end) = text.rsplit_once("ENDSEC;").unwrap();
    let text = format!("{data}{said}\nENDSEC;{end}");
    parse(&text).unwrap().exchange
}

/// The file of a box as the crate writes it.
fn box_file() -> String {
    let w = written(&block([0.0; 3], SIZE), "Box");
    w.into_parts().0.text
}

/// A file of a box with `records` beside it.
fn boxed(records: &str) -> Was {
    Was::new(beside(&box_file(), records))
}

/// A requirement `#n1` on a face, by the records `#n0` to `#n3`.
fn requirement(n: u64, face: &str) -> String {
    format!(
        "#{n}0=REQUIREMENT_ASSIGNMENT('R{n}','flat within 0.1','','');
#{n}1=REQUIREMENT_ASSIGNED_OBJECT(#{n}0,(#{n}2));
#{n}2=SHAPE_ASPECT('seat',$,@PRODUCT_DEFINITION_SHAPE,.T.);
#{n}3=GEOMETRIC_ITEM_SPECIFIC_USAGE('','',#{n}2,@ADVANCED_BREP_SHAPE_REPRESENTATION,{face});
"
    )
}

fn left(w: &Written) -> Vec<(NetPlace, NetCause)> {
    left_of(&w.omitted)
}

fn left_of(omitted: &[(usize, Omitted)]) -> Vec<(NetPlace, NetCause)> {
    let nets = omitted.iter().map(|(_, o)| match o {
        Omitted::Net { at, cause } => (*at, *cause),
        o => panic!("{o:?}"),
    });
    nets.collect()
}

const fn net(net: usize) -> NetPlace {
    NetPlace { kept: 0, net }
}

/// The table of scx#561: a net written with the same box and read again is the same net, on the
/// same face, with equal attribute values.
#[test]
fn a_net_reads_back_as_it_was() {
    let was = boxed(&requirement(90001, "@ADVANCED_FACE.2"));
    let (w, now) = was.again();
    assert_eq!(w.omitted, vec![]);
    assert_eq!((w.nets.nets.len(), w.nets.records), (1, 4));
    assert_eq!(w.nets.unnamed, []);
    assert_eq!(w.nets.nets[0].at, net(0));
    assert_eq!(w.nets.nets[0].root, now.nets.nets[0].root);
    assert_eq!(w.edition, Ap242Edition::First);
    assert_eq!(was.forms(), now.forms());
    let form = now.forms().concat().join("\n");
    assert!(
        form.contains("flat within 0.1") && form.contains("seat"),
        "{form}"
    );
    // The usage names the representation that has the face.
    let usage = all_of(&now.ex, "GEOMETRIC_ITEM_SPECIFIC_USAGE")[0];
    let rep = all_of(&now.ex, "ADVANCED_BREP_SHAPE_REPRESENTATION")[0];
    let usage = &now.ex.get(usage).unwrap().records()[0].params;
    assert_eq!(usage[3], Param::Ref(rep));
    let said = w.nets.to_string();
    assert!(said.contains("neither interpreted nor checked"), "{said}");
    // All before it is the file without the net.
    let plain = run(|cx| {
        write(
            &[was.part()],
            0,
            &WriteOptions::default().without_validation(),
            cx,
        )
    });
    let plain = plain.unwrap().into_parts().0.exchange;
    let same = plain.instances().zip(now.ex.instances());
    assert_eq!(same.filter(|(a, b)| a == b).count(), plain.len());
    assert_eq!(now.ex.len(), plain.len() + 4);
}

/// The table of scx#561: a person that two requirements share is written once.
#[test]
fn what_two_nets_share_is_written_once() {
    let was = boxed(&format!(
        "{}{}#900031=PERSON('p','Doe','Jo',$,$,$);
#900032=ORGANIZATION('o','Works','');
#900033=PERSON_AND_ORGANIZATION(#900031,#900032);
#900034=PERSON_AND_ORGANIZATION_ROLE('creator');
#900035=APPLIED_PERSON_AND_ORGANIZATION_ASSIGNMENT(#900033,#900034,(#900010));
#900036=APPLIED_PERSON_AND_ORGANIZATION_ASSIGNMENT(#900033,#900034,(#900020));",
        requirement(90001, "@ADVANCED_FACE"),
        requirement(90002, "@ADVANCED_FACE.1"),
    ));
    let (w, now) = was.again();
    assert_eq!(w.omitted, vec![]);
    assert_eq!((w.nets.nets.len(), w.nets.records), (2, 14));
    assert_eq!(all_of(&now.ex, "PERSON").len(), 1);
    assert_eq!(was.forms(), now.forms());
    // And once more.
    assert_eq!(now.again().1.forms(), was.forms());
}

/// The table of scx#561: a net with an anchor that is gone is left out as a whole and listed, and
/// the other is written.
#[test]
fn a_net_without_its_anchor_is_left_out() {
    let was = boxed(&format!(
        "{}{}",
        requirement(90001, "@ADVANCED_FACE"),
        requirement(90002, "@ADVANCED_FACE.1"),
    ));
    let gone = all_of(&was.ex, "ADVANCED_FACE")[0];
    let kept = KeptNets::new(Arc::clone(&was.nets), |anchor| {
        let there = anchor != Anchor::Item(FileItem::Face(gone));
        was.now(anchor).filter(|_| there)
    });
    let (w, now) = was.with(&keeping(kept.clone()));
    let cause = NetCause::NoItem { anchor: gone };
    assert_eq!(left(&w), [(net(0), cause)]);
    assert_eq!((w.nets.nets.len(), w.nets.records), (1, 4));
    assert_eq!(w.nets.nets[0].at, net(1));
    assert_eq!(now.forms(), was.forms()[1..]);
    assert_eq!(all_of(&now.ex, "REQUIREMENT_ASSIGNMENT").len(), 1);
    // The plan says the same, and a caller that wants all or nothing has the cause.
    let opts = keeping(kept);
    let planned = run(|cx| plan(&[was.part()], 0, &opts, cx)).unwrap();
    assert_eq!(planned.omitted, w.omitted);
    let refused = run(|cx| write(&[was.part()], 0, &opts.refusing_unwritable(), cx));
    let refused = refused.unwrap_err();
    assert!(matches!(refused, WriteError::Net { at, cause: c } if at == net(0) && c == cause));
    assert_eq!(refused.to_string(), "net 0 of the kept nets 0 does not write");
    let why = std::error::Error::source(&refused).unwrap().to_string();
    assert!(why.contains(&format!("#{gone}")), "{why}");
}

/// The table of scx#561: a net of an edition 4 record is left out of a file in edition 1. With no
/// edition named the file is in the fourth and has it.
#[test]
fn a_net_the_edition_does_not_have_is_left_out() {
    let was = boxed(&format!(
        "{}#900020=REQUIREMENT_ASSIGNMENT('R','','',#900021);
#900021=V4_UUID_ATTRIBUTE('0b3f6a8e-37f0-4f0e-9a39-5d5a4b1f9d10',(@PRODUCT_DEFINITION));",
        requirement(90001, "@ADVANCED_FACE"),
    ));
    let lowest = keeping(was.kept());
    let (w, now) = was.with(&lowest);
    assert_eq!(w.edition, Ap242Edition::Fourth);
    assert!(
        w.needing
            .iter()
            .any(|n| matches!(n.element, Element::Net { at } if at == net(1)))
    );
    assert!(
        !w.needing
            .iter()
            .any(|n| matches!(n.element, Element::Net { at } if at == net(0)))
    );
    assert_eq!(was.forms(), now.forms());
    let first = lowest.in_edition(Ap242Edition::First);
    let (w, now) = was.with(&first);
    assert_eq!(w.edition, Ap242Edition::First);
    let (first, last) = (Ap242Edition::Fourth, Ap242Edition::Fourth);
    let cause = NetCause::Edition { first, last };
    assert_eq!(left(&w), [(net(1), cause)]);
    assert_eq!(cause.to_string(), "it needs edition 4 of AP242");
    assert_eq!(now.forms(), was.forms()[..1]);
}

/// An entity type that a later edition dropped: the nets that need two editions are not in one
/// file, and one with both types is in none.
#[test]
fn a_net_of_a_dropped_entity_type_is_left_out_of_a_later_edition() {
    let was = boxed(
        "#900010=REQUIREMENT_ASSIGNMENT('A','','',#900011);
#900011=SEAM_EDGE('',*,*,@EDGE_CURVE,.T.,$);
#900020=REQUIREMENT_ASSIGNMENT('B','','',#900021);
#900021=V4_UUID_ATTRIBUTE('0b3f6a8e-37f0-4f0e-9a39-5d5a4b1f9d10',(@PRODUCT_DEFINITION));
#900030=REQUIREMENT_ASSIGNMENT(#900011,'','',#900021);
#900040=REQUIREMENT_ASSIGNMENT('','','',#900041);
#900041=!OURS('');",
    );
    let (w, _) = was.again();
    assert_eq!(w.edition, Ap242Edition::Fourth);
    let (first, last) = (Ap242Edition::Second, Ap242Edition::Third);
    let causes = [
        (net(0), NetCause::Edition { first, last }),
        (net(2), NetCause::NoEdition),
        (net(3), NetCause::NoEdition),
    ];
    assert_eq!(left(&w), causes);
    let said = causes[0].1.to_string();
    assert_eq!(
        said,
        "only editions 2 to 3 of AP242 have all its entity types"
    );
    // Without the one that needs the fourth, the file is in the second.
    let opts = keeping(was.kept().only(|net| net.root != 900_020));
    let (w, now) = was.with(&opts);
    assert_eq!(w.edition, Ap242Edition::Second);
    assert_eq!(left(&w), causes[1..]);
    assert_eq!(now.forms(), was.forms()[..1]);
}

/// Records that refer to themselves and in a ring of 1000.
#[test]
fn a_ring_is_written_as_a_ring() {
    let ring: String = (0..1000)
        .map(|i| {
            format!(
                "#{}=REQUIREMENT_ASSIGNMENT(#{},'','','');\n",
                900_000 + i,
                900_000 + (i + 1) % 1000
            )
        })
        .collect();
    let was = boxed(&format!(
        "{ring}#899999=REQUIREMENT_ASSIGNMENT(#899999,'','','');"
    ));
    let (w, now) = was.again();
    assert_eq!((left(&w), w.nets.records), (vec![], 1001));
    assert_eq!(was.forms(), now.forms());
}

/// An anchor that becomes another kind of thing, or one the file does not have, says so.
#[test]
fn an_anchor_has_to_be_what_it_was() {
    let was = boxed(&requirement(90001, "@ADVANCED_FACE"));
    let face = all_of(&was.ex, "ADVANCED_FACE")[0];
    let shape = all_of(&was.ex, "PRODUCT_DEFINITION_SHAPE")[0];
    let edge = was.imp.built[0].edges[0].1;
    let none = Item::Face(FaceId::from_raw(7777));
    let causes = |item: NewItem| {
        let kept = KeptNets::new(Arc::clone(&was.nets), |anchor| match anchor {
            Anchor::Item(_) => Some(item),
            anchor => was.now(anchor),
        });
        let (w, now) = was.with(&keeping(kept));
        assert_eq!((now.nets.nets.len(), w.nets.records), (0, 0));
        left(&w)
    };
    let new = |part, body, item| NewItem::Item {
        part,
        on: on(body, item),
    };
    for item in [
        new(0, 0, Item::Edge(edge)),
        NewItem::Part(0),
        NewItem::Mesh(0),
    ] {
        assert_eq!(
            causes(item),
            [(net(0), NetCause::OtherKind { anchor: face, item })]
        );
    }
    let own = was.imp.built[0].faces[0].1;
    for item in [
        new(0, 0, none),
        new(0, 1, Item::Face(own)),
        new(1, 0, Item::Face(own)),
    ] {
        assert_eq!(
            causes(item),
            [(net(0), NetCause::NotWritten { anchor: face, item })]
        );
    }
    let item = NewItem::Part(3);
    let kept = KeptNets::new(Arc::clone(&was.nets), |anchor| match anchor {
        Anchor::Part { .. } => Some(item),
        anchor => was.now(anchor),
    });
    let (w, _) = was.with(&keeping(kept));
    let [(_, NetCause::NotWritten { anchor, item: i })] = left(&w)[..] else {
        panic!("{:?}", w.omitted)
    };
    assert_eq!((anchor, i), (shape, item));
}

/// The records of the part, its body, an edge and a corner are led to the new ones.
#[test]
fn every_record_of_the_part_is_led_to_its_own() {
    let was = boxed(
        "#900001=REQUIREMENT_ASSIGNMENT('R','','','');
#900002=REQUIREMENT_ASSIGNED_OBJECT(#900001,(@PRODUCT,@PRODUCT_DEFINITION_FORMATION,\
@PRODUCT_DEFINITION,@PRODUCT_DEFINITION_SHAPE,@ADVANCED_BREP_SHAPE_REPRESENTATION,\
@MANIFOLD_SOLID_BREP,@EDGE_CURVE.5,@VERTEX_POINT.3,@ADVANCED_FACE.4));",
    );
    let (w, now) = was.again();
    assert_eq!(left(&w), []);
    assert_eq!(was.forms(), now.forms());
    let form = now.forms().concat().join("\n");
    for record in [
        PartRecord::Product,
        PartRecord::Version,
        PartRecord::Definition,
        PartRecord::Shape,
        PartRecord::Representation,
    ] {
        assert!(form.contains(&format!("<{record:?} ")), "{form}");
    }
}

/// A free curve in the representation of the part, on a layer, hidden and styled: each list is
/// written again with what is in it.
#[test]
fn the_lists_that_name_a_net_are_written_again() {
    let text = box_file();
    let ex = parse(&text).unwrap().exchange;
    let body = all_of(&ex, "MANIFOLD_SOLID_BREP")[0];
    let text = text.replacen(&format!("(#{body},"), &format!("(#900001,#{body},"), 1);
    let was = Was::new(beside(
        &text,
        "#900001=CIRCLE('axis',#900002,1.);
#900002=AXIS2_PLACEMENT_3D('',#900003,$,$);
#900003=CARTESIAN_POINT('',(0.,0.,0.));
#900004=STYLED_ITEM('',(),#900001);
#900005=PRESENTATION_LAYER_ASSIGNMENT('L','of centre lines',(#900001,@ADVANCED_FACE));
#900006=INVISIBILITY((#900004));",
    ));
    assert_eq!(was.nets.nets.len(), 1);
    let (w, now) = was.again();
    assert_eq!((left(&w), &w.nets.unnamed[..]), (vec![], &[][..]));
    assert_eq!(w.nets.records, 4);
    let lists = |ex: &Exchange, kind: &str| -> Vec<Vec<Param>> {
        let all = all_of(ex, kind).into_iter();
        all.map(|id| ex.get(id).unwrap().records()[0].params.clone())
            .collect()
    };
    let one = |kind: &str| Param::List(vec![Param::Ref(all_of(&now.ex, kind)[0])]);
    let layer = [
        Param::Str("L".into()),
        Param::Str("of centre lines".into()),
        one("CIRCLE"),
    ];
    assert_eq!(
        lists(&now.ex, "PRESENTATION_LAYER_ASSIGNMENT"),
        [layer.to_vec()]
    );
    let hidden = lists(&now.ex, "INVISIBILITY");
    assert_eq!(hidden, [vec![one("STYLED_ITEM")]]);
    // The curve is in a representation of its own beside the part's, in the units it was in.
    let reps = lists(&now.ex, "SHAPE_REPRESENTATION");
    assert_eq!(reps.iter().filter(|r| r[1] == one("CIRCLE")).count(), 1);
    // A reader has it as a curve of the part, which it does not use.
    let what = |was: &Was| {
        was.nets
            .nets
            .iter()
            .flat_map(|n| n.what.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(what(&was), what(&now));
}
