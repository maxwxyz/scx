// Written for solidcorex. Apache-2.0.
//! What the writer writes, what it refuses, and that a document reads back as it was written.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use scx_xml::{Event, Limits, Reader, WriteError, Writer};

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// The bodies of a compact and of an indented document made by the same calls.
fn both(calls: impl Fn(&mut Writer) -> Result<(), WriteError>) -> [String; 2] {
    [Writer::new(), Writer::indented()].map(|mut w| {
        calls(&mut w).unwrap();
        let text = w.finish().unwrap();
        text.strip_prefix(HEAD).unwrap().to_string()
    })
}

fn sample(w: &mut Writer) -> Result<(), WriteError> {
    w.start("q:a")?;
    // Written before the attributes whatever the order of the calls.
    w.attribute("xsi:x", "1")?;
    w.namespace("q", "urn:q")?;
    w.namespace("xsi", "urn:i")?;
    w.leaf("q:b", "⌀ 0.1")?;
    w.start("c")?;
    w.namespace("", "urn:c")?;
    w.leaf("d", "")?;
    w.end()?;
    w.start("e")?;
    w.end()?;
    w.end()
}

#[test]
fn a_document_compact_and_indented() {
    let [compact, indented] = both(sample);
    assert_eq!(
        compact,
        "<q:a xmlns:q=\"urn:q\" xmlns:xsi=\"urn:i\" xsi:x=\"1\"><q:b>⌀ 0.1</q:b>\
         <c xmlns=\"urn:c\"><d/></c><e/></q:a>\n"
    );
    assert_eq!(
        indented,
        "<q:a xmlns:q=\"urn:q\" xmlns:xsi=\"urn:i\" xsi:x=\"1\">\n  <q:b>⌀ 0.1</q:b>\n  \
         <c xmlns=\"urn:c\">\n    <d/>\n  </c>\n  <e/>\n</q:a>\n"
    );
}

#[test]
fn the_same_calls_give_the_same_bytes() {
    assert_eq!(both(sample), both(sample));
}

#[test]
fn text_and_values_are_escaped_so_that_they_read_back() {
    let hard = "<&>\"' ]]> \t\r\n\r x\u{85}\u{2028}😀&amp;";
    let [text, _] = both(|w| {
        w.start("a")?;
        w.attribute("b", hard)?;
        w.text(hard)?;
        w.end()
    });
    assert_eq!(
        text,
        "<a b=\"&lt;&amp;&gt;&quot;' ]]&gt; &#9;&#13;&#10;&#13; x\u{85}\u{2028}😀&amp;amp;\">\
         &lt;&amp;&gt;\"' ]]&gt; \t&#13;\n&#13; x\u{85}\u{2028}😀&amp;amp;</a>\n"
    );
    let mut reader = Reader::new(&text);
    assert!(
        matches!(reader.next_event(), Ok(Some(Event::Start(e))) if e.attribute(None, "b") == Some(hard))
    );
    assert!(matches!(reader.next_event(), Ok(Some(Event::Text(t))) if t.text == hard));
}

#[test]
fn an_indented_document_keeps_the_text_it_is_given() {
    let [_, text] = both(|w| {
        w.start("a")?;
        w.start("b")?;
        w.text("x ")?;
        w.leaf("i", "y")?;
        w.text(" z")?;
        w.end()?;
        w.end()
    });
    assert_eq!(text, "<a>\n  <b>x <i>y</i> z</b>\n</a>\n");
}

#[test]
fn text_after_a_child_takes_the_indentation_back() {
    let [compact, text] = both(|w| {
        w.start("a")?;
        w.start("p")?;
        w.leaf("b", "")?;
        w.start("c")?;
        w.leaf("d", "")?;
        w.end()?;
        w.text("tail")?;
        w.leaf("e", "")?;
        w.end()?;
        w.leaf("f", "")?;
        w.end()
    });
    assert_eq!(compact, "<a><p><b/><c><d/></c>tail<e/></p><f/></a>\n");
    // Only what holds no text of its own is laid out: `a` and `c`.
    assert_eq!(
        text,
        "<a>\n  <p><b/><c>\n      <d/>\n    </c>tail<e/></p>\n  <f/>\n</a>\n"
    );
    // The text of `p` reads back as it was given.
    let mut reader = Reader::new(&text);
    let mut texts = Vec::new();
    while let Some(event) = reader.next_event().unwrap() {
        match event {
            Event::Text(t) if reader.depth() == 2 => texts.push(t.text.into_owned()),
            _ => {}
        }
    }
    assert_eq!(texts, ["tail"]);
}

#[test]
fn an_element_left_empty_by_a_refused_call_stays_empty() {
    let [_, text] = both(|w| {
        w.start("a")?;
        assert!(w.leaf("p:b", "x").is_err());
        w.end()
    });
    assert_eq!(text, "<a></a>\n");
}

#[test]
fn calls_refused() {
    let mut w = Writer::new();
    assert_eq!(w.text("x"), Err(WriteError::OutsideRoot));
    assert_eq!(w.end(), Err(WriteError::OutsideRoot));
    assert_eq!(w.attribute("b", ""), Err(WriteError::NoStartTag));
    assert_eq!(w.namespace("b", "u"), Err(WriteError::NoStartTag));
    for bad in ["", "1", "a b", "a:b:c", ":a", "a>"] {
        assert_eq!(w.start(bad), Err(WriteError::InvalidName(bad.into())));
    }
    assert_eq!(
        w.leaf("p:a", "x"),
        Err(WriteError::UndeclaredPrefix("p".into()))
    );
    assert_eq!(w.clone().finish(), Err(WriteError::NoRoot));

    w.start("a").unwrap();
    w.attribute("b", "1").unwrap();
    assert_eq!(
        w.attribute("b", "2"),
        Err(WriteError::DuplicateAttribute("b".into()))
    );
    assert_eq!(
        w.attribute("c", "\u{0}"),
        Err(WriteError::InvalidCharacter('\0'))
    );
    for bad in ["xmlns", "xmlns:p", "a b"] {
        assert_eq!(
            w.attribute(bad, "u"),
            Err(WriteError::InvalidName(bad.into()))
        );
    }
    assert_eq!(
        w.namespace("p", ""),
        Err(WriteError::EmptyNamespace("p".into()))
    );
    assert_eq!(
        w.namespace("p:q", "u"),
        Err(WriteError::InvalidName("p:q".into()))
    );
    assert_eq!(w.namespace("xml", "u"), Err(WriteError::ReservedNamespace));
    w.namespace("p", "u").unwrap();
    assert_eq!(
        w.namespace("p", "v"),
        Err(WriteError::DuplicateAttribute("xmlns:p".into()))
    );
    assert_eq!(
        w.text("\u{FFFF}"),
        Err(WriteError::InvalidCharacter('\u{FFFF}'))
    );
    assert_eq!(w.clone().finish(), Err(WriteError::Unclosed(1)));
    assert_eq!(
        w.leaf("q:c", "x"),
        Err(WriteError::UndeclaredPrefix("q".into()))
    );
    w.leaf("p:c", "x").unwrap();
    w.end().unwrap();
    assert_eq!(w.start("a"), Err(WriteError::OutsideRoot));
    assert_eq!(w.leaf("a", ""), Err(WriteError::OutsideRoot));
    // Nothing of what was refused is in the document.
    let body = "<a xmlns:p=\"u\" b=\"1\"><p:c>x</p:c></a>\n";
    assert_eq!(w.finish().unwrap(), format!("{HEAD}{body}"));
}

#[test]
fn names_are_checked_when_the_tag_is_complete() {
    let mut w = Writer::new();
    w.start("p:a").unwrap();
    assert_eq!(w.text("x"), Err(WriteError::UndeclaredPrefix("p".into())));
    // The tag is still open, so the declaration can follow.
    w.namespace("p", "u").unwrap();
    w.namespace("q", "u").unwrap();
    w.attribute("p:b", "1").unwrap();
    w.attribute("q:b", "2").unwrap();
    assert_eq!(w.end(), Err(WriteError::DuplicateAttribute("q:b".into())));

    // A declaration ends with its element.
    let mut w = Writer::new();
    w.start("a").unwrap();
    w.start("b").unwrap();
    w.namespace("p", "u").unwrap();
    w.end().unwrap();
    w.start("p:c").unwrap();
    assert_eq!(w.end(), Err(WriteError::UndeclaredPrefix("p".into())));
}

#[test]
fn what_is_read_can_be_written_again() {
    let text =
        format!("{HEAD}<a xmlns=\"d\" b=\"&lt;&#10;\"><b>x &amp; y</b> <c xmlns=\"\"/></a>\n");
    let mut reader = Reader::with_limits(&text, Limits::default());
    let mut w = Writer::new();
    let mut default = None;
    while let Some(event) = reader.next_event().unwrap() {
        match event {
            Event::Start(e) => {
                w.start(e.name.local()).unwrap();
                let namespace = e.name.namespace().map(str::to_string);
                if namespace != default {
                    w.namespace("", namespace.as_deref().unwrap_or("")).unwrap();
                    default = namespace;
                }
                for a in &e.attributes {
                    w.attribute(a.name.local(), &a.value).unwrap();
                }
            }
            Event::End(_) => w.end().unwrap(),
            Event::Text(t) => w.text(&t.text).unwrap(),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(w.finish().unwrap(), text);
}
