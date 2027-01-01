//! The MathML source tokenizer the `mathjax` profile's source passes share
//! (rs#358, rs#313, rs#315): tags and decoded text in document order, no
//! tree.
//!
//! A profile pass pairs what the conversion lost against what the source
//! says, so it needs a linear view of the source with no XML dependency:
//! `scan` yields start tags (local lower-cased name, decoded attributes,
//! self-closing flag and byte span), end tags (with the byte offset just
//! past their `>`), and the decoded character data between them. Comments,
//! processing instructions, doctypes and CDATA sections are skipped.
//!
//! The byte spans let the recovery pass (rs#315) splice a replacement at
//! the element's own extent in the source.

use std::collections::BTreeMap;

/// A start tag as the passes read it, with the byte span of the tag in the
/// source.
#[derive(Default)]
pub(crate) struct StartTag {
    pub(crate) name: String,
    pub(crate) attrs: BTreeMap<String, String>,
    pub(crate) self_closing: bool,
    /// Byte offset of the `<` that opens the tag.
    pub(crate) start: usize,
    /// Byte offset just past the `>` that closes the tag.
    pub(crate) end: usize,
}

pub(crate) enum Token {
    Start(StartTag),
    /// An end tag (`</name>`); `end` is the byte offset just past its `>`.
    End {
        name: String,
        end: usize,
    },
    Text(String),
}

pub(crate) fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_ascii_lowercase()
}

pub(crate) fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(character) => {
                out.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character data between two tags as one text token; empty runs and
/// runs that decode to nothing are dropped.
fn push_text(tokens: &mut Vec<Token>, raw: &str) {
    if raw.is_empty() {
        return;
    }
    let text = decode_entities(raw);
    if !text.is_empty() {
        tokens.push(Token::Text(text));
    }
}

pub(crate) fn scan(source: &str) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = source[i..].find('<') else {
            push_text(&mut tokens, &source[i..]);
            break;
        };
        if rel > 0 {
            push_text(&mut tokens, &source[i..i + rel]);
        }
        i += rel;
        let rest = &source[i..];
        let after_prefix = |prefix: &str, closing: &str| -> Option<usize> {
            rest.strip_prefix(prefix).map(|after| {
                after
                    .find(closing)
                    .map_or(bytes.len(), |at| i + prefix.len() + at + closing.len())
            })
        };
        if let Some(next) = after_prefix("<!--", "-->") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<![CDATA[", "]]>") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<?", "?>") {
            i = next;
            continue;
        }
        if let Some(next) = after_prefix("<!", ">") {
            i = next;
            continue;
        }
        if let Some(after) = rest.strip_prefix("</") {
            let name_end = after
                .find(|c: char| c == '>' || c.is_ascii_whitespace())
                .unwrap_or(after.len());
            let name = local_name(&after[..name_end]);
            let end = after[name_end..]
                .find('>')
                .map_or(bytes.len(), |at| i + 2 + name_end + at + 1);
            i = end;
            if !name.is_empty() {
                tokens.push(Token::End { name, end });
            }
            continue;
        }
        let start = i;
        let after = &source[i + 1..];
        if !after
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic())
        {
            i += 1;
            continue;
        }
        let name_len = after
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .unwrap_or(after.len());
        let name = local_name(&after[..name_len]);
        let mut j = i + 1 + name_len;
        let mut attrs = BTreeMap::new();
        let mut self_closing = false;
        loop {
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            if bytes[j] == b'>' {
                j += 1;
                break;
            }
            if bytes[j] == b'/' {
                if j + 1 < bytes.len() && bytes[j + 1] == b'>' {
                    self_closing = true;
                    j += 2;
                    break;
                }
                j += 1;
                continue;
            }
            let attr_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && bytes[j] != b'='
                && bytes[j] != b'>'
                && bytes[j] != b'/'
            {
                j += 1;
            }
            let attr_name = local_name(&source[attr_start..j]);
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut value = String::new();
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    j += 1;
                    let value_start = j;
                    while j < bytes.len() && bytes[j] != quote {
                        j += 1;
                    }
                    value = decode_entities(&source[value_start..j.min(bytes.len())]);
                    if j < bytes.len() {
                        j += 1;
                    }
                } else {
                    let value_start = j;
                    while j < bytes.len() && !bytes[j].is_ascii_whitespace() && bytes[j] != b'>' {
                        j += 1;
                    }
                    value = decode_entities(&source[value_start..j]);
                }
            }
            if !attr_name.is_empty() {
                attrs.entry(attr_name).or_insert(value);
            }
        }
        if j <= i {
            break;
        }
        i = j;
        tokens.push(Token::Start(StartTag {
            name,
            attrs,
            self_closing,
            start,
            end: i,
        }));
    }
    tokens
}
