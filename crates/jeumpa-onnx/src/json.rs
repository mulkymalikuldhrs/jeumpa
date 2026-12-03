//! Minimal JSON reader for model bundles and parity fixtures.
//!
//! Only what the contract needs: objects, arrays, strings, numbers,
//! booleans, and null. Used to read `model.json`, `fixture.json`, and
//! `python_reference.json`; never for untrusted network input.

use std::collections::BTreeMap;
use std::fmt;

const MAX_DEPTH: usize = 64;

/// A parsed JSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// A number, widened to f64.
    Number(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Json>),
    /// An object with sorted keys.
    Object(BTreeMap<String, Json>),
}

impl Json {
    /// Object member by key.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(map) => map.get(key),
            _ => None,
        }
    }

    /// Array elements, when this is an array.
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    /// String value.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// Numeric value as f64.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// Boolean value.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }
}

/// Malformed JSON input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// Input ended while a value was open.
    UnexpectedEnd,
    /// A byte that cannot start a value here.
    Unexpected { pos: usize },
    /// A literal (`true`, `false`, `null`) was misspelled.
    BadLiteral { pos: usize },
    /// A string escape was unknown or malformed.
    BadEscape { pos: usize },
    /// A number did not parse.
    BadNumber { pos: usize },
    /// Nesting exceeded [`MAX_DEPTH`].
    DepthLimit,
    /// Bytes remained after the top-level value.
    Trailing { pos: usize },
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd => write!(f, "JSON ends inside a value"),
            Self::Unexpected { pos } => write!(f, "unexpected JSON token at byte {pos}"),
            Self::BadLiteral { pos } => write!(f, "malformed JSON literal at byte {pos}"),
            Self::BadEscape { pos } => write!(f, "malformed JSON escape at byte {pos}"),
            Self::BadNumber { pos } => write!(f, "malformed JSON number at byte {pos}"),
            Self::DepthLimit => write!(f, "JSON nesting exceeds {MAX_DEPTH} levels"),
            Self::Trailing { pos } => write!(f, "trailing JSON content at byte {pos}"),
        }
    }
}

impl std::error::Error for JsonError {}

/// Parses one complete JSON document.
pub fn parse(text: &str) -> Result<Json, JsonError> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    parser.skip_whitespace();
    let value = parser.value()?;
    parser.skip_whitespace();
    if parser.pos != parser.bytes.len() {
        return Err(JsonError::Trailing { pos: parser.pos });
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if matches!(byte, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn literal(&mut self, word: &[u8]) -> Result<(), JsonError> {
        if self.bytes.get(self.pos..self.pos + word.len()) == Some(word) {
            self.pos += word.len();
            Ok(())
        } else {
            Err(JsonError::BadLiteral { pos: self.pos })
        }
    }

    fn value(&mut self) -> Result<Json, JsonError> {
        if self.depth >= MAX_DEPTH {
            return Err(JsonError::DepthLimit);
        }
        self.skip_whitespace();
        match self.peek().ok_or(JsonError::UnexpectedEnd)? {
            b'n' => {
                self.literal(b"null")?;
                Ok(Json::Null)
            }
            b't' => {
                self.literal(b"true")?;
                Ok(Json::Bool(true))
            }
            b'f' => {
                self.literal(b"false")?;
                Ok(Json::Bool(false))
            }
            b'"' => Ok(Json::String(self.string()?)),
            b'[' => self.array(),
            b'{' => self.object(),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(JsonError::Unexpected { pos: self.pos }),
        }
    }

    fn array(&mut self) -> Result<Json, JsonError> {
        self.pos += 1;
        self.depth += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b']') => break,
                _ => return Err(JsonError::Unexpected { pos: self.pos }),
            }
        }
        self.depth -= 1;
        Ok(Json::Array(items))
    }

    fn object(&mut self) -> Result<Json, JsonError> {
        self.pos += 1;
        self.depth += 1;
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(JsonError::Unexpected { pos: self.pos });
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.bump() != Some(b':') {
                return Err(JsonError::Unexpected { pos: self.pos });
            }
            let value = self.value()?;
            map.insert(key, value);
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b'}') => break,
                _ => return Err(JsonError::Unexpected { pos: self.pos }),
            }
        }
        self.depth -= 1;
        Ok(Json::Object(map))
    }

    fn string(&mut self) -> Result<String, JsonError> {
        if self.bump() != Some(b'"') {
            return Err(JsonError::Unexpected { pos: self.pos });
        }
        let mut out = String::new();
        loop {
            let byte = self.bump().ok_or(JsonError::UnexpectedEnd)?;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let escape = self.bump().ok_or(JsonError::UnexpectedEnd)?;
                    let ch = match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{0008}',
                        b'f' => '\u{000c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode_escape()?,
                        _ => return Err(JsonError::BadEscape { pos: self.pos }),
                    };
                    out.push(ch);
                }
                byte if byte < 0x20 => return Err(JsonError::BadEscape { pos: self.pos }),
                byte => out.push(char::from(byte)),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let byte = self.bump().ok_or(JsonError::UnexpectedEnd)?;
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => return Err(JsonError::BadEscape { pos: self.pos }),
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn unicode_escape(&mut self) -> Result<char, JsonError> {
        let first = self.hex4()?;
        if (0xD800..0xDC00).contains(&first) {
            if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                return Err(JsonError::BadEscape { pos: self.pos });
            }
            let second = self.hex4()?;
            if !(0xDC00..0xE000).contains(&second) {
                return Err(JsonError::BadEscape { pos: self.pos });
            }
            let combined = 0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00);
            return char::from_u32(combined).ok_or(JsonError::BadEscape { pos: self.pos });
        }
        char::from_u32(first).ok_or(JsonError::BadEscape { pos: self.pos })
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| JsonError::BadNumber { pos: start })?;
        let value = text
            .parse::<f64>()
            .map_err(|_| JsonError::BadNumber { pos: start })?;
        if !value.is_finite() {
            return Err(JsonError::BadNumber { pos: start });
        }
        Ok(Json::Number(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, Json, JsonError};

    #[test]
    fn parses_nested_document() {
        let value = parse(r#"{"a": [1, 2.5, -3e-2], "b": {"c": null}, "d": true}"#).unwrap();
        assert_eq!(value.get("a").and_then(Json::as_array).unwrap().len(), 3);
        assert_eq!(
            value.get("a").and_then(Json::as_array).unwrap()[0].as_f64(),
            Some(1.0)
        );
        assert_eq!(value.get("d").and_then(Json::as_bool), Some(true));
    }

    #[test]
    fn parses_string_escapes() {
        let value = parse(r#""a\u00e9b\n\"c""#).unwrap();
        assert_eq!(value, Json::String("a\u{00e9}b\n\"c".to_string()));
    }

    #[test]
    fn rejects_trailing_content() {
        assert!(matches!(parse("{} x"), Err(JsonError::Trailing { .. })));
    }

    #[test]
    fn rejects_truncated_input() {
        assert_eq!(parse("{\"a\": [1, "), Err(JsonError::UnexpectedEnd));
        assert_eq!(parse(""), Err(JsonError::UnexpectedEnd));
    }

    #[test]
    fn rejects_deep_nesting() {
        let text = "[".repeat(200) + &"]".repeat(200);
        assert_eq!(parse(&text), Err(JsonError::DepthLimit));
    }
}
