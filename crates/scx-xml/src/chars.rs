// Written for solidcorex. Apache-2.0.
//! The character classes of XML 1.0 §2.2 and §2.3, and qualified names (NS §4).

/// `Char` (§2.2): what a document may hold. (A `char` is never a surrogate.)
pub(crate) const fn is_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{FFFD}' | '\u{10000}'..)
}

/// The first character of `s` a document may not hold, and its offset.
pub(crate) fn forbidden(s: &str) -> Option<(usize, char)> {
    s.char_indices().find(|&(_, c)| !is_char(c))
}

/// `S` (§2.3).
pub(crate) const fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// `NameStartChar` (§2.3).
pub(crate) const fn is_name_start(c: char) -> bool {
    matches!(c,
        ':' | 'A'..='Z' | '_' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

/// `NameChar` (§2.3).
pub(crate) const fn is_name_char(c: char) -> bool {
    is_name_start(c)
        || matches!(c,
            '-' | '.' | '0'..='9' | '\u{B7}'
            | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

/// Whether `s` is an `NCName` (NS §3): a name with no colon.
pub(crate) fn is_ncname(s: &str) -> bool {
    s.starts_with(is_name_start) && s.chars().all(|c| c != ':' && is_name_char(c))
}

/// `s` as a `QName` (NS §4): its prefix, if any, and its local part.
pub(crate) fn split_qname(s: &str) -> Option<(Option<&str>, &str)> {
    let (prefix, local) = match s.split_once(':') {
        Some((p, l)) => (Some(p), l),
        None => (None, s),
    };
    (prefix.is_none_or(is_ncname) && is_ncname(local)).then_some((prefix, local))
}
