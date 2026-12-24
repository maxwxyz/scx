// Written for solidcorex. Apache-2.0.
//! Files made here byte by byte from the reference's figures, apart from the crate's writer.

use scx_num::vector3d::Point3;

use crate::bytes::ByteOrder;
use crate::guid::Guid;
use crate::structure::{Colour, ComponentKind, Value};
use crate::{
    File, Finding, JtError, Limit, Limits, Refusal, SegmentKind, Structure, Unit, Unsupported,
    kinds,
};

/// Bytes in one order.
#[derive(Clone)]
struct Out(ByteOrder, Vec<u8>);

impl Out {
    fn raw(mut self, b: &[u8]) -> Self {
        self.1.extend_from_slice(b);
        self
    }
    fn u8(self, x: u8) -> Self {
        self.raw(&[x])
    }
    fn u16(self, x: u16) -> Self {
        let b = match self.0 {
            ByteOrder::Little => x.to_le_bytes(),
            ByteOrder::Big => x.to_be_bytes(),
        };
        self.raw(&b)
    }
    fn u32(self, x: u32) -> Self {
        let b = match self.0 {
            ByteOrder::Little => x.to_le_bytes(),
            ByteOrder::Big => x.to_be_bytes(),
        };
        self.raw(&b)
    }
    fn u64(self, x: u64) -> Self {
        let b = match self.0 {
            ByteOrder::Little => x.to_le_bytes(),
            ByteOrder::Big => x.to_be_bytes(),
        };
        self.raw(&b)
    }
    fn i32(self, x: i32) -> Self {
        self.u32(x.cast_unsigned())
    }
    fn f32(self, x: f32) -> Self {
        self.u32(x.to_bits())
    }
    fn f64(self, x: f64) -> Self {
        self.u64(x.to_bits())
    }
    fn guid(self, g: Guid) -> Self {
        self.u32(g.0).u16(g.1).u16(g.2).raw(&g.3)
    }
    fn text(self, t: &str) -> Self {
        let units: Vec<u16> = t.encode_utf16().collect();
        units
            .iter()
            .fold(self.i32(units.len() as i32), |o, &u| o.u16(u))
    }
    fn list(self, ids: &[i32]) -> Self {
        ids.iter()
            .fold(self.i32(ids.len() as i32), |o, &i| o.i32(i))
    }
}

/// What an element's length counts besides its data, and the bytes of the mark that ends a
/// list.
#[derive(Clone, Copy)]
struct Form {
    more: usize,
    short_mark: bool,
}

const PLAIN: Form = Form {
    more: 0,
    short_mark: false,
};

/// A scene graph being made: elements and the property table.
struct Scene {
    order: ByteOrder,
    form: Form,
    elements: Vec<u8>,
    table: Vec<(i32, Vec<(i32, i32)>)>,
    next_atom: i32,
}

impl Scene {
    fn new(order: ByteOrder) -> Self {
        Self {
            order,
            form: PLAIN,
            elements: Vec::new(),
            table: Vec::new(),
            next_atom: 1000,
        }
    }
    fn out(&self) -> Out {
        Out(self.order, Vec::new())
    }
    fn element(&mut self, kind: Guid, base: u8, id: i32, data: &Out) {
        let head = self.out().i32((data.1.len() + self.form.more) as i32);
        let head = head.guid(kind).u8(base).i32(id);
        self.elements.extend_from_slice(&head.1);
        self.elements.extend_from_slice(&data.1);
    }
    fn node(&self, attributes: &[i32]) -> Out {
        self.out().u8(1).u32(0).list(attributes)
    }
    fn group(&self, attributes: &[i32], children: &[i32]) -> Out {
        self.node(attributes).u8(1).list(children)
    }
    fn partition(&mut self, id: i32, path: &str, children: &[i32]) {
        let data = self.group(&[], children).i32(0).text(path);
        let data = (0..13).fold(data, |o, _| o.f32(0.0));
        self.element(kinds::PARTITION, 1, id, &data);
    }
    fn assembly(&mut self, id: i32, attributes: &[i32], children: &[i32]) {
        let data = self.group(attributes, children).u8(1);
        self.element(kinds::ASSEMBLY, 1, id, &data);
    }
    fn part(&mut self, id: i32, attributes: &[i32], children: &[i32]) {
        let data = self.group(attributes, children).u8(1).u8(1).i32(0);
        self.element(kinds::PART, 1, id, &data);
    }
    fn instance(&mut self, id: i32, attributes: &[i32], child: i32) {
        let data = self.node(attributes).u8(1).i32(child);
        self.element(kinds::INSTANCE, 0, id, &data);
    }
    fn shape(&mut self, id: i32, attributes: &[i32], low: [f32; 3], high: [f32; 3]) {
        let data = self.node(attributes).u8(1);
        let data = low.iter().chain(&high).fold(data, |o, &x| o.f32(x));
        let data = data.raw(&[0; 4 + 24 + 8]).u8(1).u64(0);
        self.element(kinds::TRIANGLES, 2, id, &data);
    }
    fn move_by(&mut self, id: i32, x: f64) {
        // Bit 3 is the first entry of the last row.
        let data = self
            .out()
            .u8(1)
            .u8(8)
            .u32(0)
            .u32(0)
            .u8(1)
            .u16(1 << 3)
            .f64(x);
        self.element(kinds::TRANSFORM, 3, id, &data);
    }
    fn paint(&mut self, id: i32, state: u8, finals: u32, rgba: [f32; 4]) {
        let data = self.out().u8(2).u8(state).u32(0).u32(finals).u8(1).u16(0);
        let data = (0..4).fold(data, |o, _| o.f32(0.0));
        let data = rgba.iter().fold(data, |o, &x| o.f32(x));
        let data = (0..11).fold(data, |o, _| o.f32(0.0)).i32(-1);
        self.element(kinds::MATERIAL, 3, id, &data);
    }
    fn atom(&mut self, kind: Guid, value: &Out) -> i32 {
        let id = self.next_atom;
        self.next_atom += 1;
        let data = self.out().u8(1).u32(0x4000_0000).u8(1).raw(&value.1);
        self.element(kind, 5, id, &data);
        id
    }
    fn property(&mut self, node: i32, key: &str, kind: Guid, value: &Out) {
        let key = self.atom(kinds::TEXT_ATOM, &self.out().text(key));
        let value = self.atom(kind, value);
        self.table.push((node, vec![(key, value)]));
    }
    fn say(&mut self, node: i32, key: &str, value: &str) {
        self.property(node, key, kinds::TEXT_ATOM, &self.out().text(value));
    }
    fn late(&mut self, node: i32, segment: Guid, kind: u32) {
        let value = self.out().guid(segment).u32(kind).i32(7).i32(1);
        self.property(node, "late", kinds::LATE_ATOM, &value);
    }
    /// The scene graph's data after its compression fields.
    fn data(&self) -> Vec<u8> {
        let end = self
            .out()
            .raw(&self.elements)
            .i32(0)
            .guid(crate::element::END);
        let end = if self.form.short_mark {
            end
        } else {
            end.u8(255).i32(0)
        };
        let table = end.u16(1).i32(self.table.len() as i32);
        let whole = self.table.iter().fold(table, |o, (id, pairs)| {
            pairs
                .iter()
                .fold(o.i32(*id), |o, &(k, v)| o.i32(k).i32(v))
                .i32(0)
        });
        whole.1
    }
}

const GRAPH: Guid = Guid(1, 0, 0, [0; 8]);

/// A file of these segments: identifier, type and data; a type that can be packed gets the
/// compression fields before its data.
fn file(order: ByteOrder, segments: &[(Guid, u32, Vec<u8>)]) -> Vec<u8> {
    let out = Out(order, Vec::new());
    let mut body = Vec::new();
    let mut toc = out.clone().i32(segments.len() as i32);
    let start = 80 + 1 + 4 + 8 + 16 + 4 + segments.len() * 32;
    for (id, kind, data) in segments {
        let mut fields = out.clone();
        if SegmentKind::from_code(*kind).can_be_packed() {
            fields = fields.u32(0).i32(data.len() as i32 + 1).u8(1);
        }
        let length = 24 + fields.1.len() + data.len();
        let head = out.clone().guid(*id).u32(*kind).u32(length as u32);
        toc = toc.guid(*id).u64((start + body.len()) as u64);
        toc = toc.u32(length as u32).u32(kind << 24);
        body.extend_from_slice(&head.1);
        body.extend_from_slice(&fields.1);
        body.extend_from_slice(data);
    }
    let mut version = format!("{:<75}", "Version 10.6 test").into_bytes();
    version.extend_from_slice(b" \n\r\n ");
    let head = out.raw(&version).u8(u8::from(order == ByteOrder::Big));
    head.i32(0).u64(109).guid(GRAPH).raw(&toc.1).raw(&body).1
}

fn read(bytes: &[u8]) -> Result<Structure, JtError> {
    let limits = Limits::default();
    Structure::read(&File::open(bytes, &limits)?, &limits)
}

/// Block 20 × 10 × 5 in `unit` steps, placed at 0 and at 50 mm, the first red, the second blue.
fn two_blocks(order: ByteOrder, form: Form, unit: Option<&str>, scale: f64) -> Vec<u8> {
    let mut s = Scene::new(order);
    s.form = form;
    s.partition(1, "", &[2]);
    s.assembly(2, &[], &[3, 4]);
    s.instance(3, &[20], 5);
    s.instance(4, &[21, 22], 5);
    s.part(5, &[], &[6]);
    let data = s.group(&[], &[7]).u8(1).u8(1).i32(0);
    let data = (0..3).fold(data, |o, _| o.f32(0.0));
    s.element(kinds::RANGE_LEVELS, 1, 6, &data);
    let high = [20.0, 10.0, 5.0].map(|x: f64| (x * scale) as f32);
    s.shape(7, &[], [0.0; 3], high);
    s.paint(20, 8, 0, [1.0, 0.0, 0.0, 1.0]);
    s.paint(21, 8, 0, [0.0, 0.0, 1.0, 0.5]);
    s.move_by(22, 50.0 * scale);
    s.say(2, "JT_PROP_NAME", "Pair.asm;0;0:");
    s.say(3, "JT_PROP_NAME", "Left.part;0;1:");
    s.say(5, "JT_PROP_NAME", "Block.part;0;0:");
    if let Some(unit) = unit {
        s.say(5, "JT_PROP_MEASUREMENT_UNITS", unit);
    }
    file(order, &[(GRAPH, 1, s.data())])
}

fn assert_two_blocks(s: &Structure) {
    let kinds: Vec<_> = s.components.iter().map(|c| c.kind.clone()).collect();
    assert_eq!(kinds, [ComponentKind::Assembly, ComponentKind::Part]);
    assert_eq!(s.components[0].name.as_deref(), Some("Pair.asm"));
    let part = &s.components[1];
    assert_eq!(part.name.as_deref(), Some("Block.part"));
    assert_eq!(part.shapes.len(), 1);
    assert_eq!(s.occurrences.len(), 3);
    let [whole, left, right] = &s.occurrences[..] else {
        panic!("three occurrences");
    };
    assert_eq!((whole.parent, whole.component), (None, 0));
    assert_eq!((left.parent, left.component), (Some(0), 1));
    assert_eq!((right.parent, right.component), (Some(0), 1));
    assert_eq!(left.name.as_deref(), Some("Left.part"));
    assert_eq!(right.name, None);
    let near = |p: Point3, q: [f64; 3]| p.distance(Point3::new(q[0], q[1], q[2])) < 1e-6;
    let corners = part.stated_box().expect("a shape");
    assert!(near(corners[0], [0.0; 3]) && near(corners[1], [20.0, 10.0, 5.0]));
    assert!(near(left.placement.apply(corners[1]), [20.0, 10.0, 5.0]));
    assert!(near(right.placement.apply(corners[1]), [70.0, 10.0, 5.0]));
    let red = Colour {
        rgb: [1.0, 0.0, 0.0],
        alpha: 1.0,
    };
    let blue = Colour {
        rgb: [0.0, 0.0, 1.0],
        alpha: 0.5,
    };
    assert_eq!((left.colour, right.colour), (Some(red), Some(blue)));
    assert_eq!(s.colour(right, &part.shapes[0]), Some(blue));
}

#[test]
fn one_part_in_two_places_reads_in_both_byte_orders() {
    let little = read(&two_blocks(
        ByteOrder::Little,
        PLAIN,
        Some("millimeters"),
        1.0,
    ))
    .unwrap();
    let big = read(&two_blocks(ByteOrder::Big, PLAIN, Some("millimeters"), 1.0)).unwrap();
    assert_two_blocks(&little);
    assert_eq!(little, big);
    assert_eq!(little.findings, []);
    assert_eq!(little.not_read, []);
}

#[test]
fn an_element_length_may_count_its_header() {
    let want = read(&two_blocks(
        ByteOrder::Little,
        PLAIN,
        Some("millimeters"),
        1.0,
    ))
    .unwrap();
    for more in [0, 4, 21] {
        for short_mark in [false, true] {
            let form = Form { more, short_mark };
            let got = read(&two_blocks(
                ByteOrder::Little,
                form,
                Some("millimeters"),
                1.0,
            ));
            assert_eq!(got.as_ref(), Ok(&want), "{more} {short_mark}");
        }
    }
}

#[test]
fn inches_in_either_letter_case_give_the_size_in_millimetres() {
    for name in ["inches", "Inches"] {
        let s = read(&two_blocks(
            ByteOrder::Little,
            PLAIN,
            Some(name),
            1.0 / 25.4,
        ))
        .unwrap();
        assert_two_blocks(&s);
        assert_eq!(s.components[1].unit, Some(Unit::Inch));
        assert_eq!(s.findings, []);
    }
}

#[test]
fn no_unit_and_an_unknown_unit_are_findings_and_no_guess() {
    let s = read(&two_blocks(ByteOrder::Little, PLAIN, None, 1.0)).unwrap();
    assert_eq!(s.components[1].unit, None);
    assert_eq!(s.findings, [Finding::NoUnit(1)]);
    let s = read(&two_blocks(ByteOrder::Little, PLAIN, Some("ells"), 1.0)).unwrap();
    assert_eq!(s.components[1].unit, None);
    let unknown = Finding::UnknownUnit("ells".to_owned());
    assert_eq!(s.findings, [unknown, Finding::NoUnit(1)]);
}

#[test]
fn the_lowest_unit_counts_and_a_part_in_two_units_is_two_components() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    s.assembly(2, &[], &[3, 4]);
    s.instance(3, &[9], 5);
    s.instance(4, &[9], 5);
    s.part(5, &[], &[6]);
    s.shape(6, &[], [0.0; 3], [1.0; 3]);
    s.move_by(9, 2.0);
    s.say(2, "JT_PROP_MEASUREMENT_UNITS", "meters");
    s.say(4, "JT_PROP_MEASUREMENT_UNITS", "Centimeters");
    let s = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())])).unwrap();
    let units: Vec<_> = s.components.iter().map(|c| c.unit).collect();
    let (m, cm) = (Some(Unit::Metre), Some(Unit::Centimetre));
    assert_eq!(units, [m, m, cm]);
    let at = |i: usize| s.occurrences[i].placement.translation_part().x;
    assert_eq!((at(1), at(2)), (2000.0, 20.0));
}

#[test]
fn a_final_colour_holds_below_it_but_for_a_forced_one() {
    let red = [1.0, 0.0, 0.0, 1.0];
    let blue = [0.0, 0.0, 1.0, 1.0];
    // The flags of the assembly's red (rgb and alpha final or not) and of the shape's blue.
    for (finals, state, want) in [
        (0, 8, blue),
        (3 << 6, 8, red),
        (3 << 6, 8 | 2, blue),
        (0, 8 | 4, red),
    ] {
        let mut s = Scene::new(ByteOrder::Little);
        s.partition(1, "", &[2]);
        s.assembly(2, &[8], &[3]);
        s.part(3, &[], &[4]);
        s.shape(4, &[9], [0.0; 3], [1.0; 3]);
        s.paint(8, 8, finals, red);
        s.paint(9, state, 0, blue);
        let s = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())])).unwrap();
        let part = &s.occurrences[1];
        let [r, g, b, alpha] = want;
        let want = Colour {
            rgb: [r, g, b],
            alpha,
        };
        assert_eq!(s.colour(part, &s.components[1].shapes[0]), Some(want));
        assert_eq!(part.colour.map(|c| c.rgb), Some([1.0, 0.0, 0.0]));
    }
}

#[test]
fn placements_inside_a_part_and_around_it_are_kept_apart() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    s.assembly(2, &[10], &[3]);
    s.instance(3, &[11], 4);
    s.part(4, &[], &[5]);
    s.shape(5, &[12], [0.0; 3], [1.0; 3]);
    for (id, x) in [(10, 1.0), (11, 20.0), (12, 300.0)] {
        s.move_by(id, x);
    }
    s.say(4, "JT_PROP_MEASUREMENT_UNITS", "millimeters");
    let s = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())])).unwrap();
    assert_eq!(s.occurrences[1].placement.translation_part().x, 21.0);
    let shape = &s.components[1].shapes[0];
    assert_eq!(shape.placement.translation_part().x, 300.0);
}

#[test]
fn segments_not_read_are_listed_by_name_and_size() {
    let id = |n| Guid(n, 0, 0, [0; 8]);
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    s.part(2, &[], &[]);
    s.late(2, id(20), 20);
    // Properties in a segment of their own: read, so not listed.
    s.late(2, id(4), 4);
    let empty = Out(ByteOrder::Little, Vec::new());
    let late = empty.clone().u8(1);
    let late = late.text("Name::").u8(1).text("Bolt");
    let late = late.text("Count").u8(2).i32(3).text("");
    let late = empty
        .i32(late.1.len() as i32)
        .guid(kinds::PROPERTIES)
        .u8(9)
        .i32(7)
        .raw(&late.1);
    let mut segments = vec![(GRAPH, 1, s.data()), (id(4), 4, late.1)];
    for kind in [20, 23, 24, 33, 99] {
        segments.push((id(kind), kind, vec![0; kind as usize]));
    }
    let s = read(&file(ByteOrder::Little, &segments)).unwrap();
    let listed: Vec<_> = s
        .not_read
        .iter()
        .map(|e| (e.kind.name(), e.length))
        .collect();
    // 24 bytes of header, 9 of compression fields where the type has them, and the data.
    assert_eq!(
        listed,
        [
            ("nearly exact shape (ULP)", 24 + 9 + 20),
            ("smart topology table (STT)", 24 + 9 + 23),
            ("analytic surfaces (LWPA)", 24 + 9 + 24),
            ("exact shape (STEP)", 24 + 9 + 33),
            ("unknown", 24 + 99),
        ]
    );
    let part = &s.components[0];
    assert_eq!(part.name.as_deref(), Some("Bolt"));
    assert_eq!(part.segments, [(id(20), SegmentKind::Ulp)]);
    assert!(part.properties[0].is_shown());
    assert_eq!(part.properties[1].value, Value::Integer(3));
}

#[test]
fn a_reference_to_another_file_is_a_component() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "whole.jt", &[2]);
    s.instance(2, &[], 3);
    s.partition(3, "parts/wheel.jt", &[]);
    let s = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())])).unwrap();
    let path = ComponentKind::External("parts/wheel.jt".to_owned());
    assert_eq!(s.components.len(), 1);
    assert_eq!(s.components[0].kind, path);
}

#[test]
fn contents_and_segments_past_the_end_are_refused() {
    let good = two_blocks(ByteOrder::Little, PLAIN, Some("millimeters"), 1.0);
    for offset in [good.len() as u64 - 3, good.len() as u64, u64::MAX] {
        let mut bytes = good.clone();
        bytes[85..93].copy_from_slice(&offset.to_le_bytes());
        let size = good.len();
        assert_eq!(
            read(&bytes),
            Err(Refusal::ContentsOutside { offset, size }.into())
        );
    }
    // A count of entries the file has no room for.
    for count in [2_000, i32::MAX, -1] {
        let mut bytes = good.clone();
        bytes[109..113].copy_from_slice(&count.to_le_bytes());
        let refused = read(&bytes);
        assert!(
            matches!(
                refused,
                Err(JtError::Refused(Refusal::ContentsOutside { .. }))
            ),
            "{refused:?}"
        );
    }
    // The segment's offset, then its length.
    for at in [129, 137] {
        let mut bytes = good.clone();
        bytes[at..at + 4].fill(0xff);
        let refused = read(&bytes);
        assert!(
            matches!(
                refused,
                Err(JtError::Refused(Refusal::SegmentOutside { .. }))
            ),
            "{refused:?}"
        );
    }
}

#[test]
fn a_file_cut_off_or_changed_anywhere_does_not_panic() {
    let good = two_blocks(ByteOrder::Little, PLAIN, Some("millimeters"), 1.0);
    for end in 0..good.len() {
        assert!(read(&good[..end]).is_err(), "{end}");
    }
    for at in 0..good.len() {
        for value in [0, 1, 0x7f, 0x80, 0xff] {
            let mut bytes = good.clone();
            bytes[at] = value;
            // Either answer will do; a panic will not.
            drop(read(&bytes));
        }
    }
}

#[test]
fn other_files_and_versions_are_told_apart() {
    let good = two_blocks(ByteOrder::Little, PLAIN, Some("millimeters"), 1.0);
    assert_eq!(read(b"solid cube"), Err(Refusal::NotJt.into()));
    let mut old = good.clone();
    old[8..12].copy_from_slice(b"9.5 ");
    let version = Unsupported::Version { major: 9, minor: 5 };
    assert_eq!(read(&old), Err(version.into()));
    let mut newer = good.clone();
    newer[11] = b'9';
    let other = Finding::OtherVersion {
        major: 10,
        minor: 9,
    };
    assert_eq!(read(&newer).unwrap().findings, [other]);
    let mut text = good.clone();
    text[77] = b'\n';
    assert_eq!(read(&text), Err(Refusal::TextTransfer.into()));
    let mut order = good;
    order[80] = 2;
    assert_eq!(read(&order), Err(Refusal::ByteOrder(2).into()));
}

#[test]
fn a_packed_scene_graph_is_not_supported_yet() {
    let mut bytes = two_blocks(ByteOrder::Little, PLAIN, Some("millimeters"), 1.0);
    let flag = 109 + 4 + 32 + 24;
    bytes[flag] = 3;
    bytes[flag + 8] = 3;
    assert_eq!(read(&bytes), Err(Unsupported::Packed.into()));
}

#[test]
fn a_node_that_holds_itself_and_a_missing_one_are_left_out() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    s.assembly(2, &[77], &[3, 99]);
    s.instance(3, &[], 2);
    let s = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())])).unwrap();
    assert_eq!(s.occurrences.len(), 1);
    let out = |id, r: Refusal| Finding::LeftOut {
        id,
        cause: r.into(),
    };
    assert_eq!(
        s.findings,
        [
            out(77, Refusal::NoObject),
            out(2, Refusal::Cycle),
            out(99, Refusal::NoObject)
        ]
    );
}

#[test]
fn an_assembly_that_doubles_at_every_level_stops_at_the_limit() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    for id in 2..62 {
        s.assembly(id, &[], &[id + 1, id + 1]);
    }
    s.part(62, &[], &[]);
    let bytes = file(ByteOrder::Little, &[(GRAPH, 1, s.data())]);
    let limits = Limits {
        visits: 10_000,
        ..Limits::default()
    };
    let opened = File::open(&bytes, &limits).unwrap();
    let s = Structure::read(&opened, &limits).unwrap();
    assert!(s.occurrences.len() <= 10_000);
    let stopped = Finding::LeftOut {
        id: 1,
        cause: Limit::Visits.into(),
    };
    assert_eq!(s.findings, [stopped]);
    let limits = Limits {
        visits: 40,
        depth: 30,
        ..limits
    };
    let s = Structure::read(&opened, &limits).unwrap();
    let deep = Finding::LeftOut {
        id: 31,
        cause: Limit::Depth.into(),
    };
    assert_eq!(s.findings[0], deep);
}

#[test]
fn a_placement_that_flattens_space_is_refused() {
    let mut s = Scene::new(ByteOrder::Little);
    s.partition(1, "", &[2]);
    s.instance(2, &[3], 4);
    let flat = s
        .out()
        .u8(1)
        .u8(8)
        .u32(0)
        .u32(0)
        .u8(1)
        .u16(1 << 15)
        .f64(0.0);
    s.element(kinds::TRANSFORM, 3, 3, &flat);
    s.part(4, &[], &[]);
    let refused = read(&file(ByteOrder::Little, &[(GRAPH, 1, s.data())]));
    let object = Refusal::Object {
        id: 3,
        source: Box::new(Refusal::Transform.into()),
    };
    assert_eq!(refused, Err(object.into()));
}
