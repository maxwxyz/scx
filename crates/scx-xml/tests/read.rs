// Written for solidcorex. Apache-2.0.
//! Documents with known contents, one per rule of XML 1.0 (§) and Namespaces in XML (NS §), and
//! what the reader must refuse, with the place.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::borrow::Cow;
use std::error::Error as _;

use scx_xml::{
    Element, Encoding, Event, Limit, Limits, Name, Position, Reader, Refusal, Unsupported,
    XML_NAMESPACE, XmlError, decode,
};

fn read_with(text: &str, limits: Limits) -> Result<Vec<Event<'_>>, XmlError> {
    let mut reader = Reader::with_limits(text, limits);
    let mut events = Vec::new();
    while let Some(event) = reader.next_event()? {
        events.push(event);
    }
    assert_eq!(reader.next_event(), Ok(None), "the end stays the end");
    assert_eq!(reader.depth(), 0);
    Ok(events)
}

fn read(text: &str) -> Vec<Event<'_>> {
    read_with(text, Limits::default()).unwrap_or_else(|e| panic!("{text:?}: {}", e.one_line()))
}

fn name(n: &Name<'_>) -> String {
    match n.namespace() {
        Some(uri) => format!("{{{uri}}}{}", n.local()),
        None => n.local().to_string(),
    }
}

/// The events in short: `<{ns}name key=value`, `>name`, `"text`, `?target data`.
fn short(text: &str) -> Vec<String> {
    read(text)
        .iter()
        .map(|event| match event {
            Event::Start(e) => {
                let mut s = format!("<{}", name(&e.name));
                for a in &e.attributes {
                    s += &format!(" {}={}", name(&a.name), a.value);
                }
                s
            }
            Event::End(e) => format!(">{}", name(&e.name)),
            Event::Text(t) => format!("\"{}", t.text),
            Event::Instruction(i) => format!("?{} {}", i.target, i.data),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn root(text: &str) -> Element<'_> {
    match read(text).into_iter().next() {
        Some(Event::Start(e)) => e,
        other => panic!("{other:?}"),
    }
}

/// What the reader refuses `text` for, and where.
#[track_caller]
fn refused(text: &str, line: usize, column: usize, cause: Refusal) {
    let at = Position { line, column };
    let expected = XmlError::Refused { at, cause };
    assert_eq!(
        read_with(text, Limits::default()),
        Err(expected),
        "{text:?}"
    );
}

#[track_caller]
fn exhausted(text: &str, limits: Limits, line: usize, column: usize, cause: Limit) {
    let at = Position { line, column };
    let expected = XmlError::Exhausted { at, cause };
    assert_eq!(read_with(text, limits), Err(expected), "{text:?}");
}

// ---- text, attributes and references ----

#[test]
fn text_and_attributes_with_references() {
    // The issue's own example.
    let text = r#"<a b="1 &lt; 2">x&#x2300;</a>"#;
    assert_eq!(short(text), ["<a b=1 < 2", "\"x⌀", ">a"]);
}

#[test]
fn the_five_entities_and_character_references() {
    assert_eq!(
        short(r#"<a b='&lt;&gt;&amp;&apos;&quot;'>&lt;&gt;&amp;&apos;&quot;</a>"#),
        ["<a b=<>&'\"", "\"<>&'\"", ">a"]
    );
    assert_eq!(
        short("<a>&#65;&#x42;&#x1F600;&#x1f600;&#0000000000000000000067;</a>"),
        ["<a", "\"AB😀😀C", ">a"]
    );
    // §4.4.2: what a reference gives is not read again.
    assert_eq!(short("<a>&#38;lt;&amp;#65;</a>")[1], "\"&lt;&#65;");
}

#[test]
fn references_refused() {
    refused(
        "<a>&nbsp;</a>",
        1,
        4,
        Refusal::UndeclaredEntity("nbsp".into()),
    );
    refused("<a b='&x;'/>", 1, 7, Refusal::UndeclaredEntity("x".into()));
    for bad in [
        "&#;",
        "&#x;",
        "&#xG;",
        "&#6a;",
        "&#65 ;",
        "&#X41;",
        "&#xD800;",
        "&#x110000;",
        "&#99999999999;",
    ] {
        refused(&format!("<a>{bad}</a>"), 1, 4, Refusal::InvalidReference);
    }
    refused("<a>&#0;</a>", 1, 4, Refusal::InvalidCharacter('\0'));
    refused("<a>&#x1;</a>", 1, 4, Refusal::InvalidCharacter('\u{1}'));
    refused(
        "<a>&#xFFFE;</a>",
        1,
        4,
        Refusal::InvalidCharacter('\u{FFFE}'),
    );
    refused("<a>& b</a>", 1, 5, Refusal::InvalidName);
    refused(
        "<a>&lt</a>",
        1,
        7,
        Refusal::Expected("; after an entity's name"),
    );
}

#[test]
fn a_text_is_one_event_across_sections_comments_and_references() {
    let text = "<a>1<!-- one -->.<![CDATA[5 <&]]>&#33;<b/> <?p?>2</a>";
    assert_eq!(
        short(text),
        ["<a", "\"1.5 <&!", "<b", ">b", "\" ", "?p ", "\"2", ">a"]
    );
    // Nothing is no text.
    assert_eq!(short("<a><!-- x --><![CDATA[]]></a>"), ["<a", ">a"]);
    // The text starts at its first character, not at what was left out before it.
    let events = read("<a><!-- x --><![CDATA[]]>y</a>");
    assert_eq!(
        events[1].position(),
        Position {
            line: 1,
            column: 26
        }
    );
}

#[test]
fn text_in_one_piece_is_borrowed() {
    let text = "<a b='c'>text</a>";
    let events = read(text);
    let (Event::Start(e), Event::Text(t)) = (&events[0], &events[1]) else {
        panic!("{events:?}");
    };
    assert!(matches!(e.attributes[0].value, Cow::Borrowed("c")));
    assert!(matches!(t.text, Cow::Borrowed("text")));
}

#[test]
fn line_ends_and_attribute_values_are_normalised() {
    // §2.11, in text, sections and instructions.
    assert_eq!(
        short("<a>1\r\n2\r3\n4<![CDATA[\r\n]]>&#13;<?p x\r\ny?></a>"),
        ["<a", "\"1\n2\n3\n4\n\r", "?p x\ny", ">a"]
    );
    // §3.3.3: a line end is one space, a reference stays what it is, spaces are kept.
    assert_eq!(
        root("<a b=' x\r\ny\rz\n\t&#10;&#9;&#13; '/>").attribute(None, "b"),
        Some(" x y z  \n\t\r ")
    );
}

#[test]
fn text_refused() {
    refused("<a>\n x]]></a>", 2, 3, Refusal::SectionEndInText);
    assert_eq!(short("<a>]]&gt;]] ></a>")[1], "\"]]>]] >");
    refused("<a>x\u{1}</a>", 1, 5, Refusal::InvalidCharacter('\u{1}'));
    refused(
        "<a><![CDATA[\u{FFFF}]]></a>",
        1,
        13,
        Refusal::InvalidCharacter('\u{FFFF}'),
    );
    refused("<a b='\u{B}'/>", 1, 7, Refusal::InvalidCharacter('\u{B}'));
    refused("<a><!--\u{0}--></a>", 1, 8, Refusal::InvalidCharacter('\0'));
}

// ---- tags ----

#[test]
fn an_empty_element_starts_and_ends() {
    let events = read("<a>\n<b c='1' /></a >");
    assert!(matches!(&events[2], Event::Start(e) if e.name.is(None, "b")));
    assert!(matches!(&events[3], Event::End(e) if e.name.is(None, "b")));
    assert_eq!(events[2].position(), Position { line: 2, column: 1 });
    assert_eq!(events[3].position(), Position { line: 2, column: 1 });
    assert_eq!(events.len(), 5);
}

#[test]
fn tags_refused() {
    let open = |open: &str, found: &str| Refusal::MismatchedEnd {
        open: open.into(),
        found: found.into(),
    };
    refused("<a>\n  <b></a>", 2, 6, open("b", "a"));
    // NS: the end tag repeats the start tag's own prefix.
    refused(
        "<p:a xmlns:p='u' xmlns:q='u'></q:a>",
        1,
        30,
        open("p:a", "q:a"),
    );
    refused(
        "<a b='1' b='2'/>",
        1,
        10,
        Refusal::DuplicateAttribute("b".into()),
    );
    refused("<a b='<'/>", 1, 7, Refusal::LessThanInValue);
    refused("<a b=1/>", 1, 6, Refusal::Expected("a quoted value"));
    refused(
        "<a b/>",
        1,
        5,
        Refusal::Expected("= after an attribute's name"),
    );
    refused(
        "<a b='1'c='2'/>",
        1,
        9,
        Refusal::Expected("white space, > or />"),
    );
    refused("<a / >", 1, 4, Refusal::Expected("/> to end the tag"));
    refused("<a></a b='1'>", 1, 8, Refusal::Expected("> to end the tag"));
    refused("< a/>", 1, 2, Refusal::InvalidName);
    refused("<1/>", 1, 2, Refusal::InvalidName);
    refused(
        "<a><!ELEMENT b ANY></a>",
        1,
        4,
        Refusal::Expected("a comment or a CDATA section"),
    );
}

#[test]
fn names() {
    assert_eq!(short("<é.-·1/>"), ["<é.-·1", ">é.-·1"]);
    for bad in [":a", "a:", "a:b:c", "a:1", ":"] {
        refused(&format!("<{bad}/>"), 1, 2, Refusal::InvalidName);
    }
    refused(
        "<a\u{D7}/>",
        1,
        3,
        Refusal::Expected("white space, > or />"),
    );
}

#[test]
fn comments_and_instructions() {
    assert_eq!(
        short("<?p?><!-- a - b --><a><?q  x ? > ?></a><?r s?>\n<!---->"),
        ["?p ", "<a", "?q x ? > ", ">a", "?r s"]
    );
    refused("<a><!-- a -- b --></a>", 1, 11, Refusal::HyphensInComment);
    refused("<a><!-- a ---></a>", 1, 11, Refusal::HyphensInComment);
    refused(" <?xml version='1.0'?><a/>", 1, 4, Refusal::ReservedTarget);
    refused("<a><?XML x?></a>", 1, 6, Refusal::ReservedTarget);
    refused("<a><?p:q x?></a>", 1, 6, Refusal::InvalidName);
}

// ---- the document ----

#[test]
fn the_xml_declaration() {
    for ok in [
        "<?xml version='1.0'?>",
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<?xml  version = '1.0'  encoding = 'utf-8'  standalone = 'yes' ?>\n",
        "<?xml version='1.0' standalone='no'?>",
        // §2.8: another 1.x is read as 1.0.
        "<?xml version='1.1'?>",
        "\u{FEFF}<?xml version='1.0'?>",
    ] {
        assert_eq!(short(&format!("{ok}<a/>")), ["<a", ">a"], "{ok}");
    }
    assert_eq!(
        short("<?xml-stylesheet href='x'?><a/>")[0],
        "?xml-stylesheet href='x'"
    );
    refused(
        "<?xml encoding='UTF-8'?><a/>",
        1,
        7,
        Refusal::Expected("the version of XML"),
    );
    refused(
        "<?xml version='2.0'?><a/>",
        1,
        7,
        Refusal::Expected("version 1.0"),
    );
    refused(
        "<?xml version='1.'?><a/>",
        1,
        7,
        Refusal::Expected("version 1.0"),
    );
    refused(
        "<?xml version='1.0' encoding='8'?><a/>",
        1,
        21,
        Refusal::Expected("the name of an encoding"),
    );
    refused(
        "<?xml version='1.0' standalone='1'?><a/>",
        1,
        21,
        Refusal::Expected("yes or no"),
    );
    refused(
        "<?xml version='1.0' standalone='no' encoding='UTF-8'?><a/>",
        1,
        37,
        Refusal::Expected("?> to end the XML declaration"),
    );
}

#[test]
fn one_root_element() {
    refused("", 1, 1, Refusal::NoRoot);
    refused(" <!-- x -->\n", 2, 1, Refusal::NoRoot);
    refused("x<a/>", 1, 1, Refusal::OutsideRoot);
    refused("<a/>x", 1, 5, Refusal::OutsideRoot);
    refused("<a/>\n<b/>", 2, 1, Refusal::OutsideRoot);
    refused("<a></a></a>", 1, 8, Refusal::OutsideRoot);
    refused("<a/>&#32;", 1, 5, Refusal::OutsideRoot);
    refused("<![CDATA[x]]><a/>", 1, 1, Refusal::OutsideRoot);
    refused("<a><b></b>", 1, 11, Refusal::UnexpectedEnd);
}

#[test]
fn a_document_type_is_refused_at_its_declaration() {
    // Entities that would grow to 10⁹ copies of the first.
    let mut text = String::from("<?xml version=\"1.0\"?>\n  <!DOCTYPE a [\n<!ENTITY e0 \"lol\">\n");
    for i in 1..10 {
        let inner = format!("&e{};", i - 1).repeat(10);
        text += &format!("<!ENTITY e{i} \"{inner}\">\n");
    }
    text += "]>\n<a>&e9;</a>";
    let at = Position { line: 2, column: 3 };
    let cause = Unsupported::DocumentType;
    let expected = XmlError::Unsupported { at, cause };
    let mut reader = Reader::new(&text);
    assert_eq!(reader.next_event(), Err(expected.clone()));
    assert_eq!(reader.next_event(), Err(expected), "an error stays");

    // Another file, and in every place a declaration might stand.
    for (text, column) in [
        ("<!DOCTYPE a SYSTEM 'file:///etc/passwd'><a/>", 1),
        ("<!DOCTYPE a><a/>", 1),
        ("<a><!DOCTYPE a></a>", 4),
        ("<a/><!DOCTYPE a>", 5),
    ] {
        let e = read_with(text, Limits::default()).unwrap_err();
        assert_eq!(
            (e.name(), e.position()),
            ("document_type", Position { line: 1, column })
        );
    }
}

#[test]
fn positions_count_lines_and_characters() {
    // §2.11's three line ends, and characters of one to four bytes.
    let events = read("\u{FEFF}<a>\r\n<b/>\r<c/>\n⌀é😀<d e='1'\n f='2'/></a>");
    let at: Vec<_> = events
        .iter()
        .map(|e| (e.position().line, e.position().column))
        .collect();
    assert_eq!(
        at,
        [
            (1, 1),
            (1, 4),
            (2, 1),
            (2, 1),
            (2, 5),
            (3, 1),
            (3, 1),
            (3, 5),
            (4, 4),
            (4, 4),
            (5, 9)
        ]
    );
    let Event::Start(d) = &events[8] else {
        panic!()
    };
    assert_eq!(d.attributes[0].position, Position { line: 4, column: 7 });
    assert_eq!(d.attributes[1].position, Position { line: 5, column: 2 });
}

// ---- namespaces ----

#[test]
fn a_rebound_namespace_holds_inside_its_element_only() {
    assert_eq!(
        short("<p:a xmlns:p='outer'><p:b xmlns:p='inner' p:x='1'><p:c/></p:b><p:d/></p:a>"),
        [
            "<{outer}a",
            "<{inner}b {inner}x=1",
            "<{inner}c",
            ">{inner}c",
            ">{inner}b",
            "<{outer}d",
            ">{outer}d",
            ">{outer}a"
        ]
    );
    // The default namespace, rebound and ended (NS §6.2); it is not an attribute's.
    assert_eq!(
        short("<a xmlns='outer' x='1'><b xmlns='inner'/><c xmlns=''><d/></c><e/></a>"),
        [
            "<{outer}a x=1",
            "<{inner}b",
            ">{inner}b",
            "<c",
            "<d",
            ">d",
            ">c",
            "<{outer}e",
            ">{outer}e",
            ">{outer}a"
        ]
    );
}

#[test]
fn a_declaration_holds_for_its_whole_tag() {
    let text = "<p:a p:x='1' xmlns:p='u&amp;v'/>";
    assert_eq!(short(text), ["<{u&v}a {u&v}x=1", ">{u&v}a"]);
    assert_eq!(root(text).name.prefix(), Some("p"));
    let lang = format!("<{{{XML_NAMESPACE}}}");
    assert_eq!(short("<xml:a/>")[0], format!("{lang}a"));
    assert_eq!(
        root("<a xml:lang='de'/>").attribute(Some(XML_NAMESPACE), "lang"),
        Some("de")
    );
    // Declared as what it is already.
    read(&format!("<a xmlns:xml='{XML_NAMESPACE}'/>"));
}

#[test]
fn namespaces_refused() {
    refused("<p:a/>", 1, 1, Refusal::UndeclaredPrefix("p".into()));
    refused(
        "<a\n p:b='1'/>",
        2,
        2,
        Refusal::UndeclaredPrefix("p".into()),
    );
    refused(
        "<a><p:b xmlns:p='u'/><p:c/></a>",
        1,
        22,
        Refusal::UndeclaredPrefix("p".into()),
    );
    refused(
        "<xmlns:a/>",
        1,
        1,
        Refusal::UndeclaredPrefix("xmlns".into()),
    );
    refused("<a xmlns:p=''/>", 1, 4, Refusal::EmptyNamespace("p".into()));
    refused(
        "<a xmlns:p='u' xmlns:p='v'/>",
        1,
        16,
        Refusal::DuplicateAttribute("xmlns:p".into()),
    );
    refused(
        "<a xmlns='u' xmlns='u'/>",
        1,
        14,
        Refusal::DuplicateAttribute("xmlns".into()),
    );
    // NS §6.3: two prefixes, one name.
    refused(
        "<a xmlns:p='u' xmlns:q='u' p:x='1' x='2' q:x='3'/>",
        1,
        42,
        Refusal::DuplicateAttribute("q:x".into()),
    );
    for reserved in [
        "xmlns:xml='u'",
        "xmlns:xmlns='u'",
        "xmlns:p='http://www.w3.org/XML/1998/namespace'",
        "xmlns='http://www.w3.org/XML/1998/namespace'",
        "xmlns:p='http://www.w3.org/2000/xmlns/'",
    ] {
        refused(
            &format!("<a {reserved}/>"),
            1,
            4,
            Refusal::ReservedNamespace,
        );
    }
}

#[test]
fn a_value_is_resolved_as_a_name() {
    let mut reader = Reader::new("<a xmlns='d' xmlns:p='u'><b xmlns:p='v'/></a>");
    let named = |r: &Reader<'_>, v: &str| r.resolve(v).map(|n| name(&n));
    assert_eq!(named(&reader, "p:T"), None);
    reader.next_event().unwrap();
    assert_eq!(named(&reader, " p:T\n").as_deref(), Some("{u}T"));
    assert_eq!(named(&reader, "T").as_deref(), Some("{d}T"));
    for bad in ["q:T", "", "a b", "p:"] {
        assert_eq!(named(&reader, bad), None, "{bad:?}");
    }
    reader.next_event().unwrap();
    assert_eq!(named(&reader, "p:T").as_deref(), Some("{v}T"));
    reader.next_event().unwrap();
    assert_eq!(named(&reader, "p:T").as_deref(), Some("{u}T"));
}

#[test]
fn an_element_is_skipped_to_its_end() {
    let mut reader = Reader::new("<a><b><b/>x<c/></b><d/></a>");
    reader.next_event().unwrap();
    reader.next_event().unwrap();
    assert_eq!(reader.depth(), 2);
    reader.skip_element().unwrap();
    assert_eq!(reader.depth(), 1);
    assert!(matches!(reader.next_event(), Ok(Some(Event::Start(e))) if e.name.is(None, "d")));
    // An empty element too.
    reader.skip_element().unwrap();
    assert!(matches!(reader.next_event(), Ok(Some(Event::End(e))) if e.name.is(None, "a")));
    reader.skip_element().unwrap();
    assert_eq!(reader.next_event(), Ok(None));
    // What is skipped is still checked.
    let mut reader = Reader::new("<a><b></c></a>");
    reader.next_event().unwrap();
    assert_eq!(reader.skip_element().unwrap_err().name(), "mismatched_end");
}

// ---- limits ----

fn nested(depth: usize) -> String {
    "<a>\n".repeat(depth) + &"</a>".repeat(depth)
}

#[test]
fn nesting_one_deeper_than_the_limit() {
    let limits = Limits::default().with_depth(3);
    assert!(read_with(&nested(3), limits).is_ok());
    exhausted(&nested(4), limits, 4, 1, Limit::Depth(3));
    exhausted(
        "<a><a><a>\n  <b/></a></a></a>",
        limits,
        2,
        3,
        Limit::Depth(3),
    );
    let default = Limits::default();
    assert!(read_with(&nested(default.depth), default).is_ok());
    exhausted(
        &nested(default.depth + 1),
        default,
        257,
        1,
        Limit::Depth(256),
    );
}

#[test]
fn depth_is_bounded_by_the_limit_alone() {
    // No recursion: a caller may allow any depth. Each element is a start, a line feed and an end.
    let limits = Limits::default().with_depth(usize::MAX);
    assert_eq!(read_with(&nested(200_000), limits).unwrap().len(), 600_000);
}

#[test]
fn attributes_names_and_nodes_at_and_beyond_their_limits() {
    let limits = Limits::default().with_attributes(2);
    assert!(read_with("<a xmlns:p='u' b='1'/>", limits).is_ok());
    exhausted(
        "<a xmlns:p='u' b='1' c='2'/>",
        limits,
        1,
        22,
        Limit::Attributes(2),
    );

    let limits = Limits::default().with_name(4);
    assert!(
        read_with(
            "<abcd éé='1' p:qr='2' xmlns:p='wxyz'/>",
            limits.with_name(8)
        )
        .is_ok()
    );
    assert!(read_with("<abcd éé='1'/>", limits).is_ok());
    exhausted("<abcde/>", limits, 1, 2, Limit::NameLength(4));
    exhausted("<a éée='1'/>", limits, 1, 4, Limit::NameLength(4));
    exhausted("<a>&abcde;</a>", limits, 1, 5, Limit::NameLength(4));
    exhausted("<a><?abcde?></a>", limits, 1, 6, Limit::NameLength(4));
    let limits = Limits::default().with_name(5);
    exhausted("<a xmlns='urn:abc'/>", limits, 1, 10, Limit::NameLength(5));

    // The element, its attribute, the text, the comment, the instruction and the element.
    let text = "<a b='1'>x<!--y--><?z?><c/></a>";
    assert!(read_with(text, Limits::default().with_nodes(6)).is_ok());
    exhausted(
        text,
        Limits::default().with_nodes(5),
        1,
        24,
        Limit::Nodes(5),
    );
    exhausted(text, Limits::default().with_nodes(1), 1, 4, Limit::Nodes(1));
    exhausted(text, Limits::default().with_nodes(0), 1, 1, Limit::Nodes(0));
}

// ---- encodings ----

fn utf16(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(unit).collect()
}

#[test]
fn utf8_and_utf16_read_the_same() {
    let body = "<a é='⌀'>\n😀</a>";
    for declared in ["", "<?xml version='1.0' encoding='UTF-16'?>"] {
        let text = format!("{declared}{body}");
        for unit in [u16::to_le_bytes, u16::to_be_bytes] {
            // With the byte order mark, and without.
            for mark in ["\u{FEFF}", ""] {
                let bytes = utf16(&format!("{mark}{text}"), unit);
                assert_eq!(read(&decode(&bytes).unwrap()), read(&text));
            }
        }
    }
    for text in [
        body.to_string(),
        format!("\u{FEFF}{body}"),
        format!("\u{FEFF}<?xml version='1.0' encoding='utf-8'?>{body}"),
    ] {
        let decoded = decode(text.as_bytes()).unwrap();
        assert!(matches!(decoded, Cow::Borrowed(_)));
        assert_eq!(short(&decoded), ["<a é=⌀", "\"\n😀", ">a"]);
    }
}

#[test]
fn encodings_refused() {
    let at = |line, column| Position { line, column };
    let invalid = |at, encoding| {
        let cause = Refusal::InvalidBytes(encoding);
        Err(XmlError::Refused { at, cause })
    };
    assert_eq!(
        decode(b"<a>\n\xC3\xA9\xFF</a>"),
        invalid(at(2, 2), Encoding::Utf8)
    );
    // Overlong, a surrogate, and cut off.
    for bad in [&b"<a>\xC0\xBC"[..], b"<a>\xED\xA0\x80", b"<a>\xE2\x8C"] {
        assert_eq!(decode(bad), invalid(at(1, 4), Encoding::Utf8));
    }
    // A lone surrogate, and half a unit.
    let mut bytes = utf16("\u{FEFF}<a>", u16::to_le_bytes);
    bytes.extend([0x00, 0xD8, b'<', 0]);
    assert_eq!(decode(&bytes), invalid(at(1, 4), Encoding::Utf16));
    let mut bytes = utf16("\u{FEFF}<a/>", u16::to_be_bytes);
    bytes.push(0);
    assert_eq!(decode(&bytes), invalid(at(1, 5), Encoding::Utf16));

    let mismatch = |declared: &str, found| {
        let declared = declared.to_string();
        let cause = Refusal::EncodingMismatch { declared, found };
        Err(XmlError::Refused {
            at: at(1, 21),
            cause,
        })
    };
    let declaring = |name: &str| format!("<?xml version='1.0' encoding='{name}'?><a/>");
    assert_eq!(
        decode(declaring("UTF-16").as_bytes()),
        mismatch("UTF-16", Encoding::Utf8)
    );
    assert_eq!(
        decode(&utf16(&declaring("UTF-8"), u16::to_be_bytes)),
        mismatch("UTF-8", Encoding::Utf16)
    );
    // Named before its bytes are found not to be UTF-8.
    let mut bytes = declaring("ISO-8859-1").into_bytes();
    bytes.extend(b"<!-- \xE9 -->");
    let cause = Unsupported::Encoding("ISO-8859-1".into());
    assert_eq!(
        decode(&bytes),
        Err(XmlError::Unsupported {
            at: at(1, 21),
            cause
        })
    );
    for utf32 in [
        &b"\0\0\xFE\xFF"[..],
        b"\xFF\xFE\0\0",
        b"\0\0\0<",
        b"<\0\0\0",
    ] {
        assert_eq!(decode(utf32).unwrap_err().name(), "encoding");
    }
}

#[test]
fn a_declared_byte_order_is_the_one_of_the_bytes() {
    let little: fn(u16) -> [u8; 2] = u16::to_le_bytes;
    let big: fn(u16) -> [u8; 2] = u16::to_be_bytes;
    for mark in ["", "\u{FEFF}"] {
        let bytes = |name: &str, unit| {
            let text = format!("{mark}<?xml version='1.0' encoding='{name}'?><a/>");
            utf16(&text, unit)
        };
        // The plain name fits either order.
        for (name, unit) in [
            ("UTF-16LE", little),
            ("utf-16be", big),
            ("UTF-16", little),
            ("UTF-16", big),
        ] {
            assert!(decode(&bytes(name, unit)).is_ok(), "{name}");
        }
        for (name, unit) in [("UTF-16BE", little), ("UTF-16LE", big)] {
            let at = Position {
                line: 1,
                column: 21,
            };
            let cause = Refusal::EncodingMismatch {
                declared: name.into(),
                found: Encoding::Utf16,
            };
            let message = cause.to_string();
            assert_eq!(
                decode(&bytes(name, unit)),
                Err(XmlError::Refused { at, cause })
            );
            assert_eq!(
                message,
                format!("the document declares {name} but is in the other byte order")
            );
        }
    }
}

// ---- errors ----

#[test]
fn an_error_prints_its_place_and_its_cause() {
    let e = read_with("<a>\n    <b></a>", Limits::default()).unwrap_err();
    assert_eq!(e.to_string(), "XML at line 2, column 8");
    let cause = e.source().unwrap().to_string();
    assert_eq!(cause, "the end tag a does not close the element b");
    assert_eq!(
        e.one_line().to_string(),
        format!("XML input refused: line 2, column 8: {cause}")
    );
    let e = read_with("<!DOCTYPE a>", Limits::default()).unwrap_err();
    assert_eq!(
        e.one_line().to_string(),
        "XML input not supported: line 1, column 1: a document type declaration is not read"
    );
}
