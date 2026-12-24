// Written for solidcorex. Apache-2.0.
//! A file's bytes as text (§4.3.3 and appendix F).

use std::borrow::Cow;

use crate::error::{Encoding, Position, Refusal, Unsupported, XmlError};
use crate::read::{Reader, advance};

/// The text of a document's bytes, for [`Reader::new`]: UTF-8, borrowed as it is, or UTF-16 in
/// either byte order.
///
/// The encoding is told from the byte order mark, or without one from how `<` is written. A
/// declaration that names another encoding, or the other byte order, is refused.
pub fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, XmlError> {
    match bytes {
        [0, 0, 0xFE, 0xFF, ..]
        | [0xFF, 0xFE, 0, 0, ..]
        | [0, 0, 0, b'<', ..]
        | [b'<', 0, 0, 0, ..] => Err(XmlError::Unsupported {
            at: Position::START,
            cause: Unsupported::Encoding("UTF-32".to_string()),
        }),
        [0xFE, 0xFF, ..] | [0, b'<', ..] => utf16(bytes, u16::from_be_bytes, "UTF-16BE"),
        [0xFF, 0xFE, ..] | [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes, "UTF-16LE"),
        _ => utf8(bytes),
    }
}

fn utf8(bytes: &[u8]) -> Result<Cow<'_, str>, XmlError> {
    let mut chunks = bytes.utf8_chunks();
    let valid = chunks.next().map_or("", |c| c.valid());
    // First, as another encoding's bytes are seldom valid UTF-8.
    declared(valid, Encoding::Utf8, &["UTF-8"])?;
    if valid.len() < bytes.len() {
        return Err(invalid(valid, Encoding::Utf8));
    }
    Ok(Cow::Borrowed(valid))
}

/// `unit` reads the byte order that `label` names.
fn utf16<'a>(
    bytes: &'a [u8],
    unit: fn([u8; 2]) -> u16,
    label: &str,
) -> Result<Cow<'a, str>, XmlError> {
    let (pairs, odd) = bytes.as_chunks::<2>();
    let mut text = String::new();
    for c in char::decode_utf16(pairs.iter().map(|p| unit(*p))) {
        match c {
            Ok(c) => text.push(c),
            Err(_) => return Err(invalid(&text, Encoding::Utf16)),
        }
    }
    if !odd.is_empty() {
        return Err(invalid(&text, Encoding::Utf16));
    }
    declared(&text, Encoding::Utf16, &["UTF-16", label])?;
    Ok(Cow::Owned(text))
}

/// The bytes after `valid` are not in `encoding`.
fn invalid(valid: &str, encoding: Encoding) -> XmlError {
    XmlError::Refused {
        at: advance(valid, 0, valid.len(), Position::START),
        cause: Refusal::InvalidBytes(encoding),
    }
}

/// Checks the encoding that `text`'s XML declaration names, if any: it is to be one of the `names`
/// of the encoding `found`.
fn declared(text: &str, found: Encoding, names: &[&str]) -> Result<(), XmlError> {
    // A malformed declaration is the reader's to refuse.
    let Ok(Some((name, at))) = Reader::new(text).xml_declaration() else {
        return Ok(());
    };
    let is = |known: &str| name.eq_ignore_ascii_case(known);
    if names.iter().any(|known| is(known)) {
        return Ok(());
    }
    let declared = name.to_string();
    if ["UTF-8", "UTF-16", "UTF-16LE", "UTF-16BE"]
        .into_iter()
        .any(is)
    {
        let cause = Refusal::EncodingMismatch { declared, found };
        return Err(XmlError::Refused { at, cause });
    }
    let cause = Unsupported::Encoding(declared);
    Err(XmlError::Unsupported { at, cause })
}
