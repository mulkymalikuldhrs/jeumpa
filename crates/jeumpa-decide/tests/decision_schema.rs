//! Checks the decision head's JSON against `schemas/decision.schema.json`.
//!
//! The workspace has no third-party crates, so this test carries a small
//! JSON reader and a validator for the schema keywords the file actually
//! uses (`type`, `enum`, `const`, `required`, `properties`,
//! `additionalProperties`, `items`, `minItems`, `uniqueItems`,
//! `minimum`, `maximum`, `allOf`, `if`/`then`). The schema is read from
//! disk, so a change to the contract is caught here rather than in a
//! hand-copied expectation.
//!
//! Negative controls prove the validator is not vacuous: an
//! `abstain: true` response carrying a choice, and a metadata block
//! missing `ms`, must both be rejected.

use jeumpa_decide::decision::{DecisionHead, DecisionRequest, PredictionType};
use jeumpa_decide::Distribution;

const SCHEMA_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../schemas/decision.schema.json"
);

fn schema() -> Value {
    let text = std::fs::read_to_string(SCHEMA_PATH)
        .unwrap_or_else(|error| panic!("cannot read {SCHEMA_PATH}: {error}"));
    Parser::new(&text).parse().expect("schema is valid JSON")
}

fn validate(instance: &Value) -> Result<(), String> {
    Validator::validate(&schema(), instance)
}

fn check(instance: &Value) {
    if let Err(error) = validate(instance) {
        panic!("decision JSON does not match the schema: {error}\n{instance:#?}");
    }
}

fn parse_decision(json: &str) -> Value {
    Parser::new(json)
        .parse()
        .unwrap_or_else(|error| panic!("decision output is not valid JSON ({error}): {json}"))
}

const CLASSES: [&str; 3] = ["A", "B", "C"];

fn head() -> DecisionHead {
    DecisionHead::new("jeumpa-prob-baseline@sha256:abc", "sha256:def", 0.60)
        .with_calibration("temperature_scaling", 0.90)
}

fn decide(probs: [f32; 3], set: &[usize], request_type: PredictionType) -> String {
    let distribution = Distribution::new(probs.to_vec()).expect("valid distribution");
    head()
        .decide(&DecisionRequest {
            classes: &CLASSES,
            probabilities: &distribution,
            prediction_set: set,
            prediction_type: request_type,
            levels_used: Some(1),
            ms: 4,
        })
        .expect("decision")
        .to_json()
}

#[test]
fn very_small_probabilities_use_an_exponent() {
    let json = decide([1.0e-30, 1.0, 0.0], &[1], PredictionType::Multiclass);
    assert!(json.contains("1e-30"), "{json}");
    assert!(!json.contains("0.00000000"), "{json}");
}

#[test]
fn answered_decision_matches_the_schema() {
    let value = parse_decision(&decide(
        [0.10, 0.80, 0.10],
        &[1],
        PredictionType::Multiclass,
    ));
    check(&value);
    assert_eq!(
        value.get("decision").and_then(|d| d.get("choice")),
        Some(&Value::String("B".to_string()))
    );
}

#[test]
fn low_confidence_abstention_matches_the_schema() {
    let value = parse_decision(&decide(
        [0.40, 0.35, 0.25],
        &[0, 1],
        PredictionType::Multiclass,
    ));
    check(&value);
    assert_eq!(
        value.get("uncertainty").and_then(|u| u.get("abstain")),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        value.get("decision").and_then(|d| d.get("choice")),
        Some(&Value::Null)
    );
}

#[test]
fn empty_prediction_set_abstention_matches_the_schema() {
    let value = parse_decision(&decide([0.05, 0.93, 0.02], &[], PredictionType::Multiclass));
    check(&value);
    assert_eq!(
        value.get("uncertainty").and_then(|u| u.get("unbound")),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        value
            .get("uncertainty")
            .and_then(|u| u.get("prediction_set")),
        Some(&Value::Array(Vec::new()))
    );
}

#[test]
fn binary_decision_matches_the_schema() {
    let distribution = Distribution::new(vec![0.85, 0.15]).unwrap();
    let classes = ["benign", "malignant"];
    let json = head()
        .decide(&DecisionRequest {
            classes: &classes,
            probabilities: &distribution,
            prediction_set: &[0],
            prediction_type: PredictionType::Binary,
            levels_used: None,
            ms: 2,
        })
        .expect("decision")
        .to_json();
    let value = parse_decision(&json);
    check(&value);
    assert_eq!(
        value.get("prediction").and_then(|p| p.get("type")),
        Some(&Value::String("binary".to_string()))
    );
}

#[test]
fn uncalibrated_and_abstain_disabled_decisions_match_the_schema() {
    let distribution = Distribution::new(vec![0.10, 0.80, 0.10]).unwrap();
    let request = DecisionRequest {
        classes: &CLASSES,
        probabilities: &distribution,
        prediction_set: &[],
        prediction_type: PredictionType::Multiclass,
        levels_used: Some(2),
        ms: 9,
    };
    let uncalibrated = parse_decision(
        &DecisionHead::new("m", "h", 0.0)
            .decide(&request)
            .unwrap()
            .to_json(),
    );
    check(&uncalibrated);
    assert_eq!(
        uncalibrated
            .get("uncertainty")
            .and_then(|u| u.get("nominal_coverage")),
        Some(&Value::Null)
    );

    // Abstention off: still a non-null choice, so the `else` branch of the
    // schema's `allOf` applies.
    let disabled = parse_decision(
        &head()
            .with_abstain_allowed(false)
            .decide(&request)
            .unwrap()
            .to_json(),
    );
    check(&disabled);
    assert_eq!(
        disabled.get("uncertainty").and_then(|u| u.get("abstain")),
        Some(&Value::Bool(false))
    );
}

#[test]
fn escaped_class_names_match_the_schema() {
    let distribution = Distribution::new(vec![0.70, 0.30]).unwrap();
    let classes = ["be\"nign", "ma\\lignant\t"];
    let json = head()
        .decide(&DecisionRequest {
            classes: &classes,
            probabilities: &distribution,
            prediction_set: &[1],
            prediction_type: PredictionType::Binary,
            levels_used: None,
            ms: 0,
        })
        .expect("decision")
        .to_json();
    check(&parse_decision(&json));
}

#[test]
fn schema_rejects_abstention_that_still_chooses() {
    let mut value = parse_decision(&decide([0.05, 0.93, 0.02], &[], PredictionType::Multiclass));
    let mut decision = value
        .object_mut("decision")
        .expect("decision object is present");
    decision.set("choice", Value::String("B".to_string()));
    assert!(
        validate(&value).is_err(),
        "abstain=true with a choice must violate the schema"
    );
}

#[test]
fn schema_rejects_a_decision_with_a_missing_metadata_field() {
    let mut value = parse_decision(&decide(
        [0.10, 0.80, 0.10],
        &[1],
        PredictionType::Multiclass,
    ));
    let mut metadata = value.object_mut("metadata").expect("metadata object");
    metadata.remove("ms");
    assert!(validate(&value).is_err(), "missing ms must be rejected");
}

#[test]
fn schema_rejects_a_non_integer_latency() {
    let mut value = parse_decision(&decide(
        [0.10, 0.80, 0.10],
        &[1],
        PredictionType::Multiclass,
    ));
    let mut metadata = value.object_mut("metadata").expect("metadata object");
    metadata.set("ms", Value::Number(1.5));
    assert!(validate(&value).is_err(), "ms must be an integer");
}

// --------------------------------------------------------------------
// Minimal JSON reader.
// --------------------------------------------------------------------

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

    fn object_mut(&mut self, key: &str) -> Option<JsonObject<'_>> {
        match self {
            Value::Object(entries) => {
                for (name, value) in entries.iter_mut() {
                    if name == key {
                        return match value {
                            Value::Object(fields) => Some(JsonObject { fields }),
                            _ => None,
                        };
                    }
                }
                None
            }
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

struct JsonObject<'a> {
    fields: &'a mut Vec<(String, Value)>,
}

impl JsonObject<'_> {
    fn set(&mut self, key: &str, value: Value) {
        for (name, slot) in self.fields.iter_mut() {
            if name == key {
                *slot = value;
                return;
            }
        }
        self.fields.push((key.to_string(), value));
    }

    fn remove(&mut self, key: &str) {
        self.fields.retain(|(name, _)| name != key);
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
                            // Surrogate pairs are not used by this project's
                            // output; a lone surrogate is encoded lossily.
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        other => {
                            return Err(format!("unknown escape \\{}", other as char));
                        }
                    }
                }
                byte if byte < 0x80 => out.push(byte as char),
                _ => {
                    // Multi-byte UTF-8: re-decode from the starting byte.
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

// --------------------------------------------------------------------
// Minimal Draft 2020-12 validator for the keywords this schema uses.
// --------------------------------------------------------------------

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
