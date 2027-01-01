//! Plurimath's source-text encodings: the MathML conversion writes
//! `unicode[:name]` markers for the table's math symbols and numeric or
//! named HTML entities for the rest of a text token's characters. The wire
//! decodes them to the characters they display (mirroring plurimath's
//! writer text decoder).

use crate::text_tables::{HTML_ENTITIES, TEXT_UNICODE_INVERT};

fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table
        .binary_search_by(|probe| probe.0.cmp(key))
        .ok()
        .map(|at| table[at].1)
}

/// Replaces `unicode[:name]` markers with the text they stand for (a
/// malformed marker stays as written); an unknown name drops, as in
/// plurimath's writer.
fn tokens(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut remaining = value;
    while let Some(at) = remaining.find("unicode[:") {
        out.push_str(&remaining[..at]);
        let rest = &remaining[at + "unicode[:".len()..];
        let Some(end) = rest.find(']') else {
            out.push_str(&remaining[at..]);
            return out;
        };
        let name = &rest[..end];
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            out.push_str("unicode[:");
            remaining = rest;
            continue;
        }
        if let Some(text) = lookup(TEXT_UNICODE_INVERT, name) {
            out.push_str(text);
        }
        remaining = &rest[end + 1..];
    }
    out.push_str(remaining);
    out
}

/// Decodes numeric and named HTML character references (`&#x3b1;`,
/// `&#945;`, `&alpha;`); an unrecognized reference stays literal.
fn decode_entities(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] != b'&' {
            let character = value[pos..].chars().next().expect("a char boundary");
            out.push(character);
            pos += character.len_utf8();
            continue;
        }
        let start = pos;
        let mut at = pos + 1;
        let mut base = 0u32;
        if at < bytes.len() && bytes[at] == b'#' {
            at += 1;
            base = 10;
            if at < bytes.len() && (bytes[at] == b'x' || bytes[at] == b'X') {
                base = 16;
                at += 1;
            }
        }
        let first = at;
        if base == 0 {
            if at < bytes.len() && bytes[at].is_ascii_alphabetic() {
                at += 1;
                while at < bytes.len() && bytes[at].is_ascii_alphanumeric() {
                    at += 1;
                }
            }
        } else {
            let max = if base == 16 { 6 } else { 7 };
            while at < bytes.len()
                && at - first < max
                && if base == 16 {
                    bytes[at].is_ascii_hexdigit()
                } else {
                    bytes[at].is_ascii_digit()
                }
            {
                at += 1;
            }
        }
        if at == first
            || at == bytes.len()
            || !(bytes[at] == b';' || bytes[at] == b'\n' || bytes[at] == b'<')
        {
            out.push('&');
            pos = start + 1;
            continue;
        }
        let digits = &value[first..at];
        let decoded = if base == 0 {
            lookup(HTML_ENTITIES, digits)
        } else {
            u32::from_str_radix(digits, base).ok()
        };
        if let Some(character) = decoded.and_then(char::from_u32) {
            out.push(character);
            pos = at + usize::from(bytes[at] == b';');
        } else {
            out.push('&');
            pos = start + 1;
        }
    }
    out
}

/// Resolves one source-encoded text token to the characters it displays.
pub(crate) fn resolve(value: &str) -> String {
    decode_entities(&tokens(value))
}

/// A wire token string resolved to the characters it displays, with the
/// MathML token whitespace processing applied: the spelling a source pass
/// compares and the layout draws.
pub fn token_display_text(value: &str) -> String {
    collapse_token_text(&resolve(value))
}

/// Encodes displayed token text the way the wire carries non-ASCII
/// characters (a numeric character reference for anything outside printable
/// ASCII, plus the XML-significant characters).
pub fn encode_token_text(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for character in text.chars() {
        if !(' '..='~').contains(&character) || "<>'\"&".contains(character) {
            encoded.push_str(&format!("&#x{:x};", character as u32));
        } else {
            encoded.push(character);
        }
    }
    encoded
}

/// MathML Core's token whitespace processing: variation selectors drop,
/// whitespace runs collapse to one space, and boundary whitespace drops.
/// A token keeps its source bytes in the model; display folds them with
/// this, and an operator token folds before the operator gate.
pub fn collapse_token_text(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text
        .chars()
        .filter(|character| !matches!(character, '\u{fe00}'..='\u{fe0f}'))
    {
        if matches!(character, ' ' | '\t' | '\r' | '\n') {
            pending_space = !collapsed.is_empty();
        } else {
            if pending_space {
                collapsed.push(' ');
                pending_space = false;
            }
            collapsed.push(character);
        }
    }
    collapsed
}

/// An operator token's displayed text: the source-encoded text resolved,
/// then the Core token whitespace processing applied, so the boundary
/// whitespace of an `mo` or a fence never reaches the operator gate.
pub(crate) fn resolve_operator(value: &str) -> String {
    collapse_token_text(&resolve(value))
}

#[cfg(test)]
mod tests {
    use super::{collapse_token_text, resolve};

    #[test]
    fn resolves_plurimath_text_markers_and_entities() {
        assert_eq!(resolve("unicode[:alpha]beta"), "αbeta");
        // A marker name outside the alphanumeric vocabulary stays literal,
        // as in plurimath's own token reader.
        assert_eq!(resolve("aunicode[:&]b"), "aunicode[:&]b");
        assert_eq!(resolve("&#x3b1;&#946;&alpha;"), "αβα");
        assert_eq!(resolve("unicode[:unknown]x"), "x");
        assert_eq!(resolve("plain text"), "plain text");
        assert_eq!(resolve("a & b"), "a & b");
    }

    #[test]
    fn collapses_token_whitespace_per_core() {
        assert_eq!(collapse_token_text("  x\t\ny "), "x y");
        assert_eq!(collapse_token_text(" \t\r\n"), "");
        assert_eq!(collapse_token_text("x\u{fe0f}y"), "xy");
    }
}
