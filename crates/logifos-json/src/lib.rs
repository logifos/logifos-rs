//! Bounded, strict JSON decoding shared by runtime boundaries.

use serde::de::{self, MapAccess, SeqAccess};
use serde_json::{Map, Number, Value};
use std::fmt;

/// Maximum encoded request size.
pub const MAX_BYTES: usize = 8 << 20;
/// Maximum container nesting, counting the root container as one.
pub const MAX_DEPTH: usize = 64;
/// Maximum decoded JSON values in one request, counting object keys. A
/// flat array is depth 1 and its byte size says nothing about how many
/// values it decodes into, so the count is bounded while decoding: the
/// worst-case materialized allocation (250k boxed values plus the Vec's
/// doubling overshoot, ~28 MB at the 72-byte serde_json::Value the
/// arbitrary_precision feature carries) stays inside the WASM artifact's
/// 256 MiB linear memory with the request riding along, and the refusal
/// is a typed limit instead of a trap that invalidates the instance.
pub const MAX_VALUES: usize = 250_000;

/// A bounded diagnostic without caller content.
#[derive(Debug)]
pub struct DecodeError {
    /// Stable wire error category.
    pub code: &'static str,
    /// Diagnostic suitable for the public boundary.
    pub message: &'static str,
}

/// Decodes JSON using the shared hard ceilings.
pub fn decode(bytes: &[u8]) -> Result<Value, String> {
    decode_checked(bytes, MAX_BYTES, MAX_DEPTH).map_err(|error| error.message.into())
}

/// Decodes within caller-selected byte and container-depth ceilings.
pub fn decode_checked(
    bytes: &[u8],
    max_bytes: usize,
    max_depth: usize,
) -> Result<Value, DecodeError> {
    let fail = |code, message| DecodeError { code, message };
    if bytes.len() > max_bytes {
        return Err(fail("RESOURCE_LIMIT", "request byte limit exceeded"));
    }
    check_depth(bytes, max_depth)?;
    std::str::from_utf8(bytes).map_err(|_| fail("INVALID_UTF8", "request is not UTF-8"))?;
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let budget = ValueBudget::default();
    let value =
        de::Deserializer::deserialize_any(&mut decoder, StrictVisitor(&budget)).map_err(|_| {
            if budget.exceeded.get() {
                fail("RESOURCE_LIMIT", "JSON value limit exceeded")
            } else if unpaired_surrogate(bytes) {
                fail("INVALID_UTF8", "unpaired Unicode surrogate")
            } else {
                fail("INVALID_JSON", "invalid JSON or duplicate object key")
            }
        })?;
    decoder
        .end()
        .map_err(|_| fail("INVALID_JSON", "trailing bytes after JSON"))?;
    Ok(value)
}

/// Counts decoded JSON values so the ceiling trips mid-decode, before the
/// allocation the count governs.
#[derive(Default)]
struct ValueBudget {
    count: std::cell::Cell<usize>,
    exceeded: std::cell::Cell<bool>,
}

impl ValueBudget {
    fn charge(&self) -> Result<(), &'static str> {
        let count = self.count.get() + 1;
        self.count.set(count);
        if count > MAX_VALUES {
            self.exceeded.set(true);
            return Err("JSON value limit exceeded");
        }
        Ok(())
    }
}

/// Checks container depth before recursive decoding, ignoring string delimiters.
pub fn check_depth(bytes: &[u8], max_depth: usize) -> Result<(), DecodeError> {
    let fail = |code, message| DecodeError { code, message };
    // Scan before recursive deserialization, ignoring delimiters in strings.
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for &byte in bytes {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > max_depth {
                        return Err(fail("RESOURCE_LIMIT", "JSON depth limit exceeded"));
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    Ok(())
}

fn unpaired_surrogate(bytes: &[u8]) -> bool {
    let quad = |offset: usize| {
        let digits = std::str::from_utf8(bytes.get(offset..offset + 4)?).ok()?;
        u16::from_str_radix(digits, 16).ok()
    };
    let (mut index, mut quoted) = (0, false);
    while index < bytes.len() {
        match bytes[index] {
            b'"' => quoted = !quoted,
            b'\\' if quoted => {
                if bytes.get(index + 1) == Some(&b'u') {
                    if let Some(code) = quad(index + 2) {
                        if (0xd800..=0xdbff).contains(&code) {
                            if bytes.get(index + 6..index + 8) != Some(b"\\u")
                                || !quad(index + 8)
                                    .is_some_and(|low| (0xdc00..=0xdfff).contains(&low))
                            {
                                return true;
                            }
                            index += 12;
                            continue;
                        }
                        if (0xdc00..=0xdfff).contains(&code) {
                            return true;
                        }
                        index += 6;
                        continue;
                    }
                }
                index += 2;
                continue;
            }
            _ => {}
        }
        index += 1;
    }
    false
}

struct StrictVisitor<'a>(&'a ValueBudget);

impl<'de, 'a> de::Visitor<'de> for StrictVisitor<'a> {
    type Value = Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value with unique object keys")
    }
    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("nonfinite JSON number"))
    }
    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.into()))
    }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(StrictSeed(self.0))? {
            self.0.charge().map_err(de::Error::custom)?;
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        // serde_json's arbitrary_precision feature (unified in by a shared
        // dependency) delivers a number that is not a plain in-range integer
        // as a one-entry map keyed by its private number token. Keep the
        // strict finite-number contract: parse the spelling, refuse
        // non-finite and out-of-range values.
        let first = map.next_key::<String>()?;
        if first.as_deref() == Some("$serde_json::private::Number") {
            let spelling: String = map.next_value()?;
            return number_from_spelling(&spelling)
                .ok_or_else(|| de::Error::custom("nonfinite JSON number"));
        }
        let mut values = Map::new();
        let mut pending = first;
        loop {
            let key = match pending.take() {
                Some(key) => key,
                None => match map.next_key::<String>()? {
                    Some(key) => key,
                    None => break,
                },
            };
            self.0.charge().map_err(de::Error::custom)?;
            if values.contains_key(&key) {
                return Err(de::Error::custom("duplicate object key"));
            }
            let value = map.next_value_seed(StrictSeed(self.0))?;
            self.0.charge().map_err(de::Error::custom)?;
            values.insert(key, value);
        }
        Ok(Value::Object(values))
    }
}

/// A number spelled as serde_json's arbitrary-precision token: the strict
/// contract keeps in-range integers exact and finite f64 values; anything
/// else (1e999, an integer beyond u64) refuses.
fn number_from_spelling(spelling: &str) -> Option<Value> {
    let plain_integer = !spelling.contains(['.', 'e', 'E']);
    if plain_integer {
        if let Ok(signed) = spelling.parse::<i64>() {
            return Some(Value::Number(signed.into()));
        }
        if let Ok(unsigned) = spelling.parse::<u64>() {
            return Some(Value::Number(unsigned.into()));
        }
        return None;
    }
    let value: f64 = spelling.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Number::from_f64(value).map(Value::Number)
}

/// Decodes one JSON value through [`StrictVisitor`]: nested containers keep
/// the duplicate-key refusal and the value budget (serde_json's own `Value`
/// deserialization would keep the last duplicate silently).
struct StrictSeed<'a>(&'a ValueBudget);

impl<'de, 'a> de::DeserializeSeed<'de> for StrictSeed<'a> {
    type Value = Value;
    fn deserialize<D: de::Deserializer<'de>>(self, decoder: D) -> Result<Value, D::Error> {
        de::Deserializer::deserialize_any(decoder, StrictVisitor(self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_unicode_and_rejects_ambiguous_json() {
        assert_eq!(decode(br#"{"source":"\u03b1"}"#).unwrap()["source"], "α");
        for input in [
            &b"{\"x\":1,\"x\":2}"[..],
            br#"{"nested":{"x":1,"\u0078":2}}"#,
            b"{}{}",
            b"\xef\xbb\xbf{}",
            b"[NaN]",
            b"[1e999]",
        ] {
            assert_eq!(
                decode_checked(input, MAX_BYTES, MAX_DEPTH)
                    .unwrap_err()
                    .code,
                "INVALID_JSON"
            );
        }
        for input in [&b"\xff"[..], br#""\ud800""#, br#""\udc00""#] {
            assert_eq!(
                decode_checked(input, MAX_BYTES, MAX_DEPTH)
                    .unwrap_err()
                    .code,
                "INVALID_UTF8"
            );
        }
    }
    #[test]
    fn numbers_keep_their_values_under_arbitrary_precision() {
        assert_eq!(decode(br#"{"x":0.5}"#).unwrap()["x"].as_f64(), Some(0.5));
        assert_eq!(decode(b"[1,2]").unwrap()[1].as_u64(), Some(2));
        assert_eq!(decode(b"[-3]").unwrap()[0].as_i64(), Some(-3));
    }
    #[test]
    fn limits_apply_before_recursive_decoding() {
        assert!(decode_checked(b"{\"x\":[{}]}", MAX_BYTES, 3).is_ok());
        assert_eq!(
            decode_checked(b"{\"x\":[{}]}", MAX_BYTES, 2)
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT"
        );
        assert!(decode_checked(br#""[\"{]""#, MAX_BYTES, 1).is_ok());
        assert_eq!(
            decode_checked(b"{}", 1, MAX_DEPTH).unwrap_err().code,
            "RESOURCE_LIMIT"
        );
        let deep = [vec![b'['; MAX_DEPTH + 1], vec![b']'; MAX_DEPTH + 1]].concat();
        assert_eq!(
            decode_checked(&deep, MAX_BYTES, MAX_DEPTH)
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT"
        );
    }
    #[test]
    fn the_value_budget_bounds_flat_arrays_the_byte_ceiling_misses() {
        // A flat array is depth 1: only the value count bounds it.
        let flat = |count: usize| [b"[".as_slice(), &b"0,".repeat(count)[..], b"0]"].concat();
        // count numbers means count + 1 values; MAX_VALUES of them fit.
        let under = flat(MAX_VALUES - 1);
        assert!(under.len() < MAX_BYTES);
        assert!(decode_checked(&under, MAX_BYTES, MAX_DEPTH).is_ok());
        let over = flat(MAX_VALUES);
        assert!(over.len() < MAX_BYTES);
        assert_eq!(
            decode_checked(&over, MAX_BYTES, MAX_DEPTH)
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT"
        );
        // Object keys count: a wide flat object trips the same budget.
        let wide = format!(
            "{{{}}}",
            (0..MAX_VALUES + 1)
                .map(|index| format!("\"{index}\":0"))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(wide.len() < MAX_BYTES);
        assert_eq!(
            decode_checked(wide.as_bytes(), MAX_BYTES, MAX_DEPTH)
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT"
        );
    }
}
