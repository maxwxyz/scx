// Written for solidcorex. Apache-2.0.
//! Damaged input: cut off anywhere, any bit flipped, and random strings of markup. The reader
//! gives events or an error, never a panic, ends, and says nothing a reader may not say.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_xml::{Event, Limits, Reader, Refusal, Writer, XmlError, decode};

/// Uses every rule of the grammar the reader knows.
const SAMPLE: &str = "<?xml version='1.0' encoding=\"UTF-8\" standalone='yes'?>\r\n\
<!-- c - d --><?p q?>\n\
<p:a xmlns:p='urn:&#x2300;' xmlns=\"urn:d\" p:x='1 &lt; 2' y=\"\t\r\n\">\r\
x&#x2300;&#65;&amp;<![CDATA[<]] >]]><b xmlns='' é='😀'/>\
<p:c xmlns:p='urn:2'><p:d xml:lang='de'>⌀ 0.1</p:d ></p:c><?r?>\
</p:a>\n<!-- end --> \n";

fn utf16(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(unit).collect()
}

/// The sample in each encoding.
fn samples() -> [Vec<u8>; 3] {
    let wide = format!("\u{FEFF}{}", SAMPLE.replace("UTF-8", "UTF-16"));
    [
        SAMPLE.as_bytes().to_vec(),
        utf16(&wide, u16::to_le_bytes),
        utf16(&wide, u16::to_be_bytes),
    ]
}

/// Reads `bytes` to the end or the error, and holds what comes out to the rules.
fn read(bytes: &[u8]) -> Result<usize, XmlError> {
    let text = decode(bytes)?;
    // UTF-16 takes at most three bytes for two.
    assert!(text.len() <= bytes.len() / 2 * 3 + 1);
    let mut reader = Reader::new(&text);
    let mut open = Vec::new();
    let mut last = scx_xml::Position::START;
    let (mut events, mut held) = (0, 0);
    loop {
        let event = match reader.next_event() {
            Ok(Some(event)) => event,
            Ok(None) => break,
            Err(e) => {
                assert_eq!(reader.next_event(), Err(e.clone()));
                assert_eq!(
                    reader.skip_element(),
                    if reader.depth() > 0 {
                        Err(e.clone())
                    } else {
                        Ok(())
                    }
                );
                return Err(e);
            }
        };
        assert!(event.position() >= last);
        last = event.position();
        events += 1;
        match event {
            Event::Start(e) => {
                held += e.name.local().len();
                for a in &e.attributes {
                    held += a.name.local().len() + a.value.len();
                }
                open.push(e.name);
            }
            Event::End(e) => assert_eq!(Some(e.name), open.pop()),
            Event::Text(t) => {
                assert!(!t.text.is_empty() && !open.is_empty());
                held += t.text.len();
            }
            Event::Instruction(i) => held += i.target.len() + i.data.len(),
            other => panic!("{other:?}"),
        }
        assert_eq!(reader.depth(), open.len());
        // Nothing grows: the events hold no more than the text they came from.
        assert!(held <= text.len());
    }
    assert!(open.is_empty() && events >= 2);
    Ok(events)
}

#[test]
fn every_prefix_is_refused_until_the_root_ends() {
    for bytes in samples() {
        let events = read(&bytes).unwrap();
        // One character of ASCII in this encoding, and the last of the root's end tag.
        let unit = if bytes[0] == b'<' { 1 } else { 2 };
        let whole = bytes.len() - "\n<!-- end --> \n".len() * unit;
        for cut in 0..bytes.len() {
            match read(&bytes[..cut]) {
                Ok(n) => assert!(cut >= whole && n == events, "cut at {cut}"),
                Err(XmlError::Refused { cause, .. }) => assert!(
                    matches!(
                        cause,
                        Refusal::UnexpectedEnd | Refusal::NoRoot | Refusal::InvalidBytes(_)
                    ),
                    "cut at {cut}: {cause}"
                ),
                Err(e) => panic!("cut at {cut}: {}", e.one_line()),
            }
        }
    }
}

#[test]
fn every_flipped_bit_gives_events_or_an_error() {
    for bytes in samples() {
        let (mut read_on, mut refused) = (0, 0);
        for bit in 0..bytes.len() * 8 {
            let mut damaged = bytes.clone();
            damaged[bit / 8] ^= 1 << (bit % 8);
            match read(&damaged) {
                Ok(_) => read_on += 1,
                Err(_) => refused += 1,
            }
        }
        // Text may change unseen; markup may not.
        assert!(read_on > 0 && refused > 0);
    }
}

/// Numbers that look random, the same every run (Marsaglia's xorshift64).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n
    }
}

#[test]
fn random_markup_gives_events_or_an_error() {
    const PIECES: &[&str] = &[
        "<",
        ">",
        "/",
        "</",
        "/>",
        "<a",
        "<a>",
        "</a>",
        "<p:a",
        "a",
        ":",
        "=",
        "'",
        "\"",
        " ",
        "xmlns",
        "xmlns:p",
        "='u'",
        " b='1'",
        "&",
        "&#",
        "&#x",
        ";",
        "&lt;",
        "&#65;",
        "<!--",
        "-->",
        "--",
        "<![CDATA[",
        "]]>",
        "<!",
        "<!DOCTYPE",
        "<?",
        "?>",
        "<?xml version='1.0'",
        "\r",
        "\n",
        "é",
        "😀",
        "\0",
        "\u{FEFF}",
        "\u{FFFE}",
    ];
    let mut rng = Rng(431);
    let mut whole = 0;
    for _ in 0..50_000 {
        // Most inside a root element, so that the reader comes to them.
        let inside = rng.below(4) > 0;
        let mut text = String::from(if inside { "<a>" } else { "" });
        for _ in 0..rng.below(12) {
            text += PIECES[rng.below(PIECES.len())];
        }
        text += if inside { "</a>" } else { "" };
        whole += usize::from(read(text.as_bytes()).is_ok());
    }
    assert!(whole > 100, "{whole} documents read");
}

#[test]
fn random_bytes_give_an_error() {
    let mut rng = Rng(434);
    for _ in 0..20_000 {
        let bytes: Vec<u8> = (0..rng.below(24)).map(|_| rng.below(256) as u8).collect();
        assert!(read(&bytes).is_err(), "{bytes:?}");
    }
}

/// A tree as the writer is given it.
#[derive(Debug, PartialEq)]
enum Node {
    Element(String, Vec<(String, String)>, Vec<Node>),
    Text(String),
}

fn random_text(rng: &mut Rng) -> String {
    const CHARS: &[char] = &[
        'a', ' ', '\t', '\n', '\r', '<', '>', '&', '"', '\'', ']', '-', ';', '#', 'é', '⌀', '😀',
    ];
    (0..=rng.below(8))
        .map(|_| CHARS[rng.below(CHARS.len())])
        .collect()
}

fn random_element(rng: &mut Rng, depth: usize) -> Node {
    let names = ["a", "b.c", "é", "_1"];
    let mut attributes: Vec<(String, String)> = Vec::new();
    for name in names.iter().take(rng.below(4)) {
        attributes.push((name.to_string(), random_text(rng)));
    }
    let mut nodes = Vec::new();
    for _ in 0..rng.below(5) {
        // Two texts side by side would read as one.
        if rng.below(2) == 0 && !matches!(nodes.last(), Some(Node::Text(_))) {
            nodes.push(Node::Text(random_text(rng)));
        } else if depth > 0 {
            nodes.push(random_element(rng, depth - 1));
        }
    }
    Node::Element(names[rng.below(names.len())].to_string(), attributes, nodes)
}

fn write(w: &mut Writer, node: &Node) {
    match node {
        Node::Text(t) => w.text(t).unwrap(),
        Node::Element(name, attributes, nodes) => {
            w.start(name).unwrap();
            for (name, value) in attributes {
                w.attribute(name, value).unwrap();
            }
            for n in nodes {
                write(w, n);
            }
            w.end().unwrap();
        }
    }
}

fn read_nodes(reader: &mut Reader<'_>) -> Vec<Node> {
    let mut nodes = Vec::new();
    loop {
        match reader.next_event().unwrap() {
            Some(Event::Start(e)) => {
                let attributes = e
                    .attributes
                    .iter()
                    .map(|a| (a.name.local().to_string(), a.value.to_string()))
                    .collect();
                let name = e.name.local().to_string();
                nodes.push(Node::Element(name, attributes, read_nodes(reader)));
            }
            Some(Event::Text(t)) => nodes.push(Node::Text(t.text.into_owned())),
            _ => return nodes,
        }
    }
}

#[test]
fn random_trees_read_back_as_written() {
    let mut rng = Rng(78);
    for _ in 0..2_000 {
        let tree = random_element(&mut rng, 4);
        let text = || {
            let mut w = Writer::new();
            write(&mut w, &tree);
            w.finish().unwrap()
        };
        assert_eq!(text(), text());
        for bytes in [text().into_bytes(), {
            let wide = text().replacen("UTF-8", "UTF-16", 1);
            utf16(&format!("\u{FEFF}{wide}"), u16::to_be_bytes)
        }] {
            let decoded = decode(&bytes).unwrap();
            let mut reader = Reader::with_limits(&decoded, Limits::default());
            assert_eq!(read_nodes(&mut reader), std::slice::from_ref(&tree));
        }
    }
}
