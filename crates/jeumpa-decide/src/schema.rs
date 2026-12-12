//! Pemeriksa JSON terhadap `schemas/decision.schema.json`.
//!
//! Repo ini tidak memakai crate pihak ketiga, jadi pemeriksa ditulis di
//! sini: pembaca JSON kecil dan validator untuk kata kunci skema yang
//! benar-benar dipakai (`type`, `enum`, `const`, `required`,
//! `properties`, `additionalProperties`, `items`, `minItems`,
//! `uniqueItems`, `minimum`, `maximum`, `allOf`, `if`/`then`).
//!
//! Dipakai dua tempat: tes `jeumpa-decide` dan perintah
//! `jeumpa-serve decide`, yang memeriksa keluarannya sendiri sebelum
//! dicetak. Bila skema berubah, keduanya ikut berubah karena skema
//! dibaca dari berkas yang sama.

#![forbid(unsafe_code)]

/// Skema keputusan yang di-commit, disematkan supaya perintah offline
/// tidak perlu tahu letak repo.
pub const DECISION_SCHEMA: &str = include_str!("../../../schemas/decision.schema.json");

/// Memeriksa satu dokumen JSON keputusan terhadap skema yang di-commit.
pub fn validate_decision_json(instance_json: &str) -> Result<(), String> {
    validate(instance_json, DECISION_SCHEMA)
}

/// Memeriksa `instance_json` terhadap `schema_json`.
pub fn validate(instance_json: &str, schema_json: &str) -> Result<(), String> {
    let schema = Parser::new(schema_json)
        .parse()
        .map_err(|error| format!("schema is not valid JSON: {error}"))?;
    let instance = Parser::new(instance_json)
        .parse()
        .map_err(|error| format!("instance is not valid JSON: {error}"))?;
    Validator::validate(&schema, &instance)
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }

    fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn parse(mut self) -> Result<Value, String> {
        let value = self.value()?;
        self.skip_whitespace();
        if self.pos != self.bytes.len() {
            return Err(format!("trailing data at byte {}", self.pos));
        }
        Ok(value)
    }

    fn skip_whitespace(&mut self) {
        while let Some(&byte) = self.bytes.get(self.pos) {
            if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected {:?} at byte {}", byte as char, self.pos))
        }
    }

    fn literal(&mut self, text: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(text.as_bytes()) {
            self.pos += text.len();
            Ok(())
        } else {
            Err(format!("expected {text:?} at byte {}", self.pos))
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Value::String(self.string()?)),
            Some(b't') => {
                self.literal("true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Value::Bool(false))
            }
            Some(b'n') => {
                self.literal("null")?;
                Ok(Value::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(other) => Err(format!(
                "unexpected {:?} at byte {}",
                other as char, self.pos
            )),
            None => Err("unexpected end of input".to_string()),
        }
    }

    fn object(&mut self) -> Result<Value, String> {
        self.expect(b'{')?;
        let mut entries = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(entries));
                }
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos)),
            }
        }
    }

    fn array(&mut self) -> Result<Value, String> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos)),
            }
        }
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "number is not utf-8".to_string())?;
        text.parse::<f64>()
            .map(Value::Number)
            .map_err(|_| format!("invalid number {text:?} at byte {start}"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = self
                .peek()
                .ok_or_else(|| "unterminated string".to_string())?;
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let escape = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_string())?;
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let digit =
                                    self.peek().ok_or_else(|| "short \\u escape".to_string())?;
                                self.pos += 1;
                                let value = (digit as char)
                                    .to_digit(16)
                                    .ok_or_else(|| format!("bad hex digit {:?}", digit as char))?;
                                code = code * 16 + value;
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        other => return Err(format!("unknown escape \\{}", other as char)),
                    }
                }
                byte if byte < 0x80 => out.push(byte as char),
                _ => {
                    self.pos -= 1;
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| "string is not utf-8".to_string())?;
                    let ch = rest.chars().next().expect("non-empty remainder");
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
    }
}

struct Validator;

impl Validator {
    fn validate(schema: &Value, instance: &Value) -> Result<(), String> {
        Self::at(schema, instance, "$")
    }

    fn at(schema: &Value, instance: &Value, path: &str) -> Result<(), String> {
        if let Some(kind) = schema.get("type") {
            Self::check_type(kind, instance, path)?;
        }
        if let Some(expected) = schema.get("const") {
            if expected != instance {
                return Err(format!("{path} must equal {expected:?}"));
            }
        }
        if let Some(Value::Array(options)) = schema.get("enum") {
            if !options.contains(instance) {
                return Err(format!("{path} is not one of {options:?}"));
            }
        }
        if let Some(limit) = schema.get("minimum").and_then(Value::as_f64) {
            if let Some(value) = instance.as_f64() {
                if value < limit {
                    return Err(format!("{path} = {value} is below {limit}"));
                }
            }
        }
        if let Some(limit) = schema.get("maximum").and_then(Value::as_f64) {
            if let Some(value) = instance.as_f64() {
                if value > limit {
                    return Err(format!("{path} = {value} is above {limit}"));
                }
            }
        }

        if let Value::Object(entries) = instance {
            if let Some(Value::Array(required)) = schema.get("required") {
                for key in required {
                    let key = match key {
                        Value::String(name) => name,
                        _ => return Err(format!("{path}: 'required' must hold strings")),
                    };
                    if !entries.iter().any(|(name, _)| name == key) {
                        return Err(format!("{path} is missing required key {key:?}"));
                    }
                }
            }
            let properties = schema.get("properties");
            for (name, value) in entries {
                match properties.and_then(|p| p.get(name)) {
                    Some(subschema) => {
                        Self::at(subschema, value, &format!("{path}.{name}"))?;
                    }
                    None => {
                        if let Some(Value::Bool(false)) = schema.get("additionalProperties") {
                            return Err(format!("{path} has undeclared key {name:?}"));
                        }
                    }
                }
            }
        }

        if let Value::Array(items) = instance {
            if let Some(subschema) = schema.get("items") {
                for (index, item) in items.iter().enumerate() {
                    Self::at(subschema, item, &format!("{path}[{index}]"))?;
                }
            }
            if let Some(Value::Number(minimum)) = schema.get("minItems") {
                if (items.len() as f64) < *minimum {
                    return Err(format!("{path} has {} items, needs {minimum}", items.len()));
                }
            }
            if let Some(Value::Bool(true)) = schema.get("uniqueItems") {
                for (index, item) in items.iter().enumerate() {
                    if items[..index].contains(item) {
                        return Err(format!("{path} repeats item {index}"));
                    }
                }
            }
        }

        if let Some(Value::Array(subschemas)) = schema.get("allOf") {
            for subschema in subschemas {
                Self::at(subschema, instance, path)?;
            }
        }

        if let Some(condition) = schema.get("if") {
            if Self::at(condition, instance, path).is_ok() {
                if let Some(then) = schema.get("then") {
                    Self::at(then, instance, path)?;
                }
            }
        }

        Ok(())
    }

    fn check_type(kind: &Value, instance: &Value, path: &str) -> Result<(), String> {
        let matches = match kind {
            Value::String(name) => Self::has_type(name, instance),
            Value::Array(names) => names
                .iter()
                .any(|name| matches!(name, Value::String(name) if Self::has_type(name, instance))),
            _ => return Err(format!("{path}: invalid 'type' in schema")),
        };
        if matches {
            Ok(())
        } else {
            Err(format!(
                "{path} is {} but the schema wants {kind:?}",
                instance.type_name()
            ))
        }
    }

    fn has_type(name: &str, instance: &Value) -> bool {
        match name {
            "null" => matches!(instance, Value::Null),
            "boolean" => matches!(instance, Value::Bool(_)),
            "number" => matches!(instance, Value::Number(_)),
            "integer" => matches!(instance, Value::Number(value) if value.fract() == 0.0),
            "string" => matches!(instance, Value::String(_)),
            "array" => matches!(instance, Value::Array(_)),
            "object" => matches!(instance, Value::Object(_)),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{validate, validate_decision_json};

    #[test]
    fn rejects_a_document_that_is_not_json() {
        assert!(validate_decision_json("not json").is_err());
    }

    #[test]
    fn rejects_a_document_missing_a_required_block() {
        assert!(validate_decision_json("{\"prediction\":{\"type\":\"binary\"}}").is_err());
    }

    #[test]
    fn rejects_undeclared_keys_and_bad_enums() {
        let document = "{\"prediction\":{\"type\":\"classifier\"},\"uncertainty\":{\"calibrated\":false,\"unbound\":false,\"abstain\":false},\"decision\":{\"choice\":\"a\",\"reason_code\":\"policy_satisfied\"},\"metadata\":{\"model\":\"m\",\"config_hash\":\"h\",\"schema_version\":\"1\",\"ms\":1}}";
        assert!(validate_decision_json(document).is_err());
    }

    #[test]
    fn a_minimal_valid_decision_passes() {
        let document = "{\"prediction\":{\"type\":\"binary\"},\"uncertainty\":{\"calibrated\":false,\"unbound\":false,\"abstain\":false},\"decision\":{\"choice\":\"a\",\"reason_code\":\"policy_satisfied\"},\"metadata\":{\"model\":\"m\",\"config_hash\":\"h\",\"schema_version\":\"1\",\"ms\":1}}";
        assert!(validate_decision_json(document).is_ok());
        // Negative control: abstaining yet still choosing breaks the schema.
        let broken = "{\"prediction\":{\"type\":\"binary\"},\"uncertainty\":{\"calibrated\":false,\"unbound\":false,\"abstain\":true},\"decision\":{\"choice\":\"a\",\"reason_code\":\"low_confidence\"},\"metadata\":{\"model\":\"m\",\"config_hash\":\"h\",\"schema_version\":\"1\",\"ms\":1}}";
        assert!(validate_decision_json(broken).is_err());
    }

    #[test]
    fn validates_against_a_supplied_schema() {
        let schema = "{\"type\":\"object\",\"required\":[\"a\"],\"properties\":{\"a\":{\"type\":\"integer\"}},\"additionalProperties\":false}";
        assert!(validate("{\"a\":2}", schema).is_ok());
        assert!(validate("{\"a\":2.5}", schema).is_err());
        assert!(validate("{\"a\":2,\"b\":1}", schema).is_err());
    }
}
