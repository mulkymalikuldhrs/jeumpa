//! Decision head: a validated distribution plus policy, emitted as the
//! JSON object described by `schemas/decision.schema.json`.
//!
//! The head invents no numbers: `probabilities` come from a
//! [`Distribution`], the prediction set from a conformal calibrator, and
//! the policy is the Gate 2 rule — abstain when the prediction set is
//! empty or when the top probability is below the threshold. An empty set
//! takes precedence, as in [`crate::abstain`].
//!
//! JSON is written by hand so the crate stays dependency-free and the key
//! order is fixed; identical inputs give byte-identical output (Charter
//! #5, replay). Strings are escaped, numbers are finite (a
//! [`Distribution`] cannot hold anything else), and the abstain/choice
//! pair always satisfies the schema's `allOf` invariants: `abstain: true`
//! implies `decision.choice: null`, and `abstain: false` implies a
//! non-null choice.

use crate::dist::Distribution;
use std::fmt;

/// Schema version written to `metadata.schema_version`.
pub const SCHEMA_VERSION: &str = "1";

/// Reason code used when the policy answered the sample.
pub const REASON_POLICY_SATISFIED: &str = "policy_satisfied";
/// Reason code used when the conformal prediction set was empty.
pub const REASON_SET_EMPTY: &str = "prediction_set_empty";
/// Reason code used when `max_prob` was below the policy threshold.
pub const REASON_LOW_CONFIDENCE: &str = "low_confidence";
/// Reason code used when the policy would abstain but abstention is off.
pub const REASON_ABSTAIN_DISABLED: &str = "abstain_disabled";

/// Prediction kind, matching the schema's `prediction.type` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredictionType {
    /// Two mutually exclusive classes.
    Binary,
    /// More than two mutually exclusive classes.
    Multiclass,
    /// A distribution or quantiles for a regression target.
    RegressionDistribution,
    /// A distribution or quantiles per forecast horizon.
    TimeSeriesDistribution,
}

impl PredictionType {
    /// Wire representation used in the JSON output.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Multiclass => "multiclass",
            Self::RegressionDistribution => "regression_distribution",
            Self::TimeSeriesDistribution => "time_series_distribution",
        }
    }
}

/// Why a decision could not be built.
///
/// These are programmer/configuration errors, not abstentions: an invalid
/// request must be rejected before any distribution is dressed up as a
/// response (docs/api.md).
#[derive(Debug, Clone, PartialEq)]
pub enum DecisionError {
    /// The schema requires at least two classes.
    TooFewClasses { classes: usize },
    /// A class name was empty.
    EmptyClassName { index: usize },
    /// Two classes share a name, which the schema forbids (`uniqueItems`).
    DuplicateClass { name: String },
    /// The distribution has a different width than the class list.
    ClassCountMismatch {
        classes: usize,
        probabilities: usize,
    },
    /// A prediction-set label is not a class index.
    PredictionSetOutOfRange { label: usize, classes: usize },
    /// The policy threshold was not a probability.
    InvalidThreshold { value: f32 },
    /// Nominal coverage was not in `(0, 1]`.
    InvalidNominalCoverage { value: f32 },
    /// A calibration method and a coverage must be set together.
    IncompleteCalibration,
    /// A required metadata string was empty.
    EmptyMetadata { field: &'static str },
}

impl fmt::Display for DecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewClasses { classes } => {
                write!(f, "a decision needs at least 2 classes, got {classes}")
            }
            Self::EmptyClassName { index } => write!(f, "class at index {index} has an empty name"),
            Self::DuplicateClass { name } => write!(f, "duplicate class name {name:?}"),
            Self::ClassCountMismatch {
                classes,
                probabilities,
            } => write!(f, "{classes} class names but {probabilities} probabilities"),
            Self::PredictionSetOutOfRange { label, classes } => write!(
                f,
                "prediction-set label {label} is not one of {classes} classes"
            ),
            Self::InvalidThreshold { value } => {
                write!(f, "threshold must be a probability in [0, 1], got {value}")
            }
            Self::InvalidNominalCoverage { value } => {
                write!(f, "nominal coverage must be in (0, 1], got {value}")
            }
            Self::IncompleteCalibration => {
                write!(f, "calibration needs both a method and a nominal coverage")
            }
            Self::EmptyMetadata { field } => write!(f, "metadata field {field} is empty"),
        }
    }
}

impl std::error::Error for DecisionError {}

/// Header shared by every response: which model produced it, under which
/// configuration, and with which policy.
#[derive(Debug, Clone, PartialEq)]
pub struct DecisionHead {
    model: String,
    config_hash: String,
    threshold: f32,
    allow_abstain: bool,
    calibration_method: Option<String>,
    nominal_coverage: Option<f32>,
}

impl DecisionHead {
    /// Builds a head with the Gate 2 default: abstention allowed.
    pub fn new(model: impl Into<String>, config_hash: impl Into<String>, threshold: f32) -> Self {
        Self {
            model: model.into(),
            config_hash: config_hash.into(),
            threshold,
            allow_abstain: true,
            calibration_method: None,
            nominal_coverage: None,
        }
    }

    /// Records the calibration that produced the probabilities and the
    /// coverage the prediction set was built for.
    pub fn with_calibration(mut self, method: impl Into<String>, nominal_coverage: f32) -> Self {
        self.calibration_method = Some(method.into());
        self.nominal_coverage = Some(nominal_coverage);
        self
    }

    /// Turns abstention off. The head then answers every sample it is
    /// given, but still reports `unbound` and the `abstain_disabled`
    /// reason code so the override stays visible.
    pub fn with_abstain_allowed(mut self, allowed: bool) -> Self {
        self.allow_abstain = allowed;
        self
    }

    /// One prediction's worth of input.
    ///
    /// `prediction_set` holds class indices; the head sorts them and drops
    /// duplicates so the emitted order is deterministic.
    pub fn decide(&self, request: &DecisionRequest<'_>) -> Result<DecisionOutput, DecisionError> {
        self.validate(request)?;

        let classes: Vec<String> = request
            .classes
            .iter()
            .map(|name| (*name).to_string())
            .collect();
        let probabilities = request.probabilities.probs().to_vec();

        let mut set = request.prediction_set.to_vec();
        set.sort_unstable();
        set.dedup();
        let prediction_set: Vec<String> = set.iter().map(|&label| classes[label].clone()).collect();

        let selected = classes[request.probabilities.argmax()].clone();
        let unbound = set.is_empty();
        let low_confidence = request.probabilities.max_prob() < self.threshold;

        let (abstain, choice, reason_code, reason_codes) = if !unbound && !low_confidence {
            (
                false,
                Some(selected.clone()),
                REASON_POLICY_SATISFIED,
                Vec::new(),
            )
        } else if !self.allow_abstain {
            (
                false,
                Some(selected.clone()),
                REASON_ABSTAIN_DISABLED,
                vec![REASON_ABSTAIN_DISABLED.to_string()],
            )
        } else if unbound {
            (
                true,
                None,
                REASON_SET_EMPTY,
                vec![REASON_SET_EMPTY.to_string()],
            )
        } else {
            (
                true,
                None,
                REASON_LOW_CONFIDENCE,
                vec![REASON_LOW_CONFIDENCE.to_string()],
            )
        };

        Ok(DecisionOutput {
            prediction_type: request.prediction_type,
            calibrated: self.calibration_method.is_some(),
            calibration_method: self.calibration_method.clone(),
            classes,
            probabilities,
            // The top class of the distribution, not the decision: it is
            // kept when abstaining so the distribution stays readable.
            selected: Some(selected),
            prediction_set,
            nominal_coverage: self.nominal_coverage,
            unbound,
            abstain,
            reason_codes,
            choice,
            reason_code: reason_code.to_string(),
            model: self.model.clone(),
            config_hash: self.config_hash.clone(),
            schema_version: SCHEMA_VERSION.to_string(),
            levels_used: request.levels_used,
            ms: request.ms,
        })
    }

    fn validate(&self, request: &DecisionRequest<'_>) -> Result<(), DecisionError> {
        if self.model.trim().is_empty() {
            return Err(DecisionError::EmptyMetadata { field: "model" });
        }
        if self.config_hash.trim().is_empty() {
            return Err(DecisionError::EmptyMetadata {
                field: "config_hash",
            });
        }
        if !self.threshold.is_finite() || !(0.0..=1.0).contains(&self.threshold) {
            return Err(DecisionError::InvalidThreshold {
                value: self.threshold,
            });
        }
        match (self.calibration_method.is_some(), self.nominal_coverage) {
            (true, Some(coverage)) => {
                if !coverage.is_finite() || coverage <= 0.0 || coverage > 1.0 {
                    return Err(DecisionError::InvalidNominalCoverage { value: coverage });
                }
            }
            (false, None) => {}
            _ => return Err(DecisionError::IncompleteCalibration),
        }

        let classes = request.classes.len();
        if classes < 2 {
            return Err(DecisionError::TooFewClasses { classes });
        }
        for (index, name) in request.classes.iter().enumerate() {
            if name.is_empty() {
                return Err(DecisionError::EmptyClassName { index });
            }
            if request.classes[..index].contains(name) {
                return Err(DecisionError::DuplicateClass {
                    name: (*name).to_string(),
                });
            }
        }
        if request.probabilities.len() != classes {
            return Err(DecisionError::ClassCountMismatch {
                classes,
                probabilities: request.probabilities.len(),
            });
        }
        for &label in request.prediction_set {
            if label >= classes {
                return Err(DecisionError::PredictionSetOutOfRange { label, classes });
            }
        }
        Ok(())
    }
}

/// Per-sample input for [`DecisionHead::decide`].
#[derive(Debug, Clone)]
pub struct DecisionRequest<'a> {
    /// Class names in probability order.
    pub classes: &'a [&'a str],
    /// Validated probabilities, same width and order as `classes`.
    pub probabilities: &'a Distribution,
    /// Conformal prediction set as class indices.
    pub prediction_set: &'a [usize],
    /// Prediction kind written to `prediction.type`.
    pub prediction_type: PredictionType,
    /// Number of model phases used, when the predictor can report it.
    pub levels_used: Option<usize>,
    /// Measured decision latency in milliseconds.
    pub ms: u64,
}

/// A decision ready to be serialised.
#[derive(Debug, Clone, PartialEq)]
pub struct DecisionOutput {
    pub prediction_type: PredictionType,
    pub classes: Vec<String>,
    pub probabilities: Vec<f32>,
    pub selected: Option<String>,
    pub calibrated: bool,
    pub calibration_method: Option<String>,
    pub prediction_set: Vec<String>,
    pub nominal_coverage: Option<f32>,
    pub unbound: bool,
    pub abstain: bool,
    pub reason_codes: Vec<String>,
    pub choice: Option<String>,
    pub reason_code: String,
    pub model: String,
    pub config_hash: String,
    pub schema_version: String,
    pub levels_used: Option<usize>,
    pub ms: u64,
}

impl DecisionOutput {
    /// Serialises the decision to the JSON shape of
    /// `schemas/decision.schema.json`.
    ///
    /// Output is compact and single-line, with a fixed key order, so the
    /// same input always produces the same bytes.
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(512);

        out.push_str("{\"prediction\":{\"type\":");
        write_string(&mut out, self.prediction_type.as_str());
        out.push_str(",\"classes\":");
        write_string_array(&mut out, &self.classes);
        out.push_str(",\"probabilities\":");
        write_f32_array(&mut out, &self.probabilities);
        out.push_str(",\"selected\":");
        write_optional_string(&mut out, self.selected.as_deref());
        out.push('}');

        out.push_str(",\"uncertainty\":{\"calibrated\":");
        out.push_str(if self.calibrated { "true" } else { "false" });
        out.push_str(",\"calibration_method\":");
        write_optional_string(&mut out, self.calibration_method.as_deref());
        out.push_str(",\"prediction_set\":");
        write_string_array(&mut out, &self.prediction_set);
        out.push_str(",\"nominal_coverage\":");
        match self.nominal_coverage {
            Some(value) => write_f32(&mut out, value),
            None => out.push_str("null"),
        }
        out.push_str(",\"unbound\":");
        out.push_str(if self.unbound { "true" } else { "false" });
        out.push_str(",\"abstain\":");
        out.push_str(if self.abstain { "true" } else { "false" });
        out.push_str(",\"reason_codes\":");
        write_string_array(&mut out, &self.reason_codes);
        out.push('}');

        out.push_str(",\"decision\":{\"choice\":");
        write_optional_string(&mut out, self.choice.as_deref());
        out.push_str(",\"reason_code\":");
        write_string(&mut out, &self.reason_code);
        out.push('}');

        out.push_str(",\"metadata\":{\"model\":");
        write_string(&mut out, &self.model);
        out.push_str(",\"config_hash\":");
        write_string(&mut out, &self.config_hash);
        out.push_str(",\"schema_version\":");
        write_string(&mut out, &self.schema_version);
        if let Some(levels) = self.levels_used {
            out.push_str(",\"levels_used\":");
            out.push_str(&levels.to_string());
        }
        out.push_str(",\"ms\":");
        out.push_str(&self.ms.to_string());
        out.push_str("}}");

        out
    }
}

fn write_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
}

fn write_optional_string(out: &mut String, value: Option<&str>) {
    match value {
        Some(value) => write_string(out, value),
        None => out.push_str("null"),
    }
}

fn write_string_array(out: &mut String, values: &[String]) {
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_string(out, value);
    }
    out.push(']');
}

fn write_f32(out: &mut String, value: f32) {
    // `Distribution` rejects non-finite values at construction, so this
    // cannot produce `NaN`/`inf`, which are not JSON numbers.
    debug_assert!(value.is_finite(), "probability must be finite");
    // Probabilitas sangat kecil ditulis dengan eksponen (`2.46e-26`), bukan
    // deretan nol yang sulit dihitung. Ambangnya sama dengan `jeumpa-serve`.
    if value != 0.0 && value.abs() < 1.0e-4 {
        out.push_str(&format!("{value:e}"));
    } else {
        out.push_str(&format!("{value}"));
    }
}

fn write_f32_array(out: &mut String, values: &[f32]) {
    out.push('[');
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_f32(out, *value);
    }
    out.push(']');
}

#[cfg(test)]
mod tests {
    use super::{
        DecisionError, DecisionHead, DecisionRequest, PredictionType, REASON_ABSTAIN_DISABLED,
        REASON_LOW_CONFIDENCE, REASON_POLICY_SATISFIED, REASON_SET_EMPTY,
    };
    use crate::dist::Distribution;

    const CLASSES: [&str; 3] = ["A", "B", "C"];

    fn head() -> DecisionHead {
        DecisionHead::new("jeumpa-prob-baseline@sha256:abc", "sha256:def", 0.60)
            .with_calibration("temperature_scaling", 0.90)
    }

    fn distribution(probs: [f32; 3]) -> Distribution {
        Distribution::new(probs.to_vec()).expect("valid distribution")
    }

    fn request<'a>(distribution: &'a Distribution, set: &'a [usize]) -> DecisionRequest<'a> {
        DecisionRequest {
            classes: &CLASSES,
            probabilities: distribution,
            prediction_set: set,
            prediction_type: PredictionType::Multiclass,
            levels_used: Some(1),
            ms: 7,
        }
    }

    #[test]
    fn policy_satisfied_answers_the_top_class() {
        let probabilities = distribution([0.10, 0.80, 0.10]);
        let output = head().decide(&request(&probabilities, &[1])).unwrap();
        assert!(!output.abstain);
        assert!(!output.unbound);
        assert_eq!(output.choice.as_deref(), Some("B"));
        assert_eq!(output.reason_code, REASON_POLICY_SATISFIED);
        assert!(output.reason_codes.is_empty());
        assert_eq!(output.prediction_set, vec!["B"]);
        assert_eq!(output.schema_version, "1");
    }

    #[test]
    fn low_confidence_abstains_and_nulls_the_choice() {
        let probabilities = distribution([0.40, 0.35, 0.25]);
        let output = head().decide(&request(&probabilities, &[0, 1])).unwrap();
        assert!(output.abstain);
        assert!(!output.unbound);
        assert_eq!(output.choice, None);
        assert_eq!(output.reason_code, REASON_LOW_CONFIDENCE);
        assert_eq!(output.reason_codes, vec![REASON_LOW_CONFIDENCE.to_string()]);
        // The distribution is still reported, including its top class.
        assert_eq!(output.selected.as_deref(), Some("A"));
    }

    #[test]
    fn empty_set_abstains_even_when_confident() {
        let probabilities = distribution([0.05, 0.93, 0.02]);
        let output = head().decide(&request(&probabilities, &[])).unwrap();
        assert!(output.abstain);
        assert!(output.unbound);
        assert_eq!(output.choice, None);
        assert_eq!(output.reason_code, REASON_SET_EMPTY);
        assert!(output.prediction_set.is_empty());
    }

    #[test]
    fn empty_set_takes_precedence_over_low_confidence() {
        let probabilities = distribution([0.40, 0.35, 0.25]);
        let output = head().decide(&request(&probabilities, &[])).unwrap();
        assert_eq!(output.reason_code, REASON_SET_EMPTY);
        assert_eq!(output.reason_codes, vec![REASON_SET_EMPTY.to_string()]);
    }

    #[test]
    fn abstain_disabled_answers_but_flags_the_override() {
        let probabilities = distribution([0.40, 0.35, 0.25]);
        let output = head()
            .with_abstain_allowed(false)
            .decide(&request(&probabilities, &[0]))
            .unwrap();
        assert!(!output.abstain);
        assert_eq!(output.choice.as_deref(), Some("A"));
        assert_eq!(output.reason_code, REASON_ABSTAIN_DISABLED);
        assert_eq!(
            output.reason_codes,
            vec![REASON_ABSTAIN_DISABLED.to_string()]
        );
    }

    #[test]
    fn abstain_disabled_keeps_unbound_visible() {
        let probabilities = distribution([0.60, 0.30, 0.10]);
        let output = head()
            .with_abstain_allowed(false)
            .decide(&request(&probabilities, &[]))
            .unwrap();
        assert!(!output.abstain);
        assert!(output.unbound);
        assert_eq!(output.choice.as_deref(), Some("A"));
    }

    #[test]
    fn prediction_set_is_sorted_and_deduplicated() {
        let probabilities = distribution([0.40, 0.35, 0.25]);
        let output = head().decide(&request(&probabilities, &[2, 0, 2])).unwrap();
        assert_eq!(output.prediction_set, vec!["A", "C"]);
    }

    #[test]
    fn output_is_byte_identical_for_identical_input() {
        let probabilities = distribution([0.10, 0.80, 0.10]);
        let first = head().decide(&request(&probabilities, &[1])).unwrap();
        let second = head().decide(&request(&probabilities, &[1])).unwrap();
        assert_eq!(first.to_json(), second.to_json());
        assert!(first
            .to_json()
            .starts_with("{\"prediction\":{\"type\":\"multiclass\""));
    }

    #[test]
    fn class_names_are_escaped() {
        let probabilities = Distribution::new(vec![0.70, 0.30]).unwrap();
        let classes = ["be\"nign", "ma\\lignant\n"];
        let output = head()
            .decide(&DecisionRequest {
                classes: &classes,
                probabilities: &probabilities,
                prediction_set: &[0],
                prediction_type: PredictionType::Binary,
                levels_used: None,
                ms: 0,
            })
            .unwrap();
        let json = output.to_json();
        assert!(json.contains("\"classes\":[\"be\\\"nign\",\"ma\\\\lignant\\n\"]"));
        assert!(json.contains("\"type\":\"binary\""));
        assert!(!json.contains("levels_used"));
    }

    #[test]
    fn uncalibrated_head_says_so() {
        let probabilities = distribution([0.10, 0.80, 0.10]);
        let output = DecisionHead::new("m", "h", 0.0)
            .decide(&request(&probabilities, &[1]))
            .unwrap();
        assert!(!output.calibrated);
        assert_eq!(output.calibration_method, None);
        assert!(output.to_json().contains("\"calibrated\":false"));
        assert!(output.to_json().contains("\"nominal_coverage\":null"));
    }

    #[test]
    fn rejects_mismatched_class_and_probability_counts() {
        let probabilities = distribution([0.10, 0.80, 0.10]);
        let classes = ["A", "B"];
        assert!(matches!(
            head().decide(&DecisionRequest {
                classes: &classes,
                probabilities: &probabilities,
                prediction_set: &[],
                prediction_type: PredictionType::Binary,
                levels_used: None,
                ms: 0,
            }),
            Err(DecisionError::ClassCountMismatch {
                classes: 2,
                probabilities: 3
            })
        ));
    }

    #[test]
    fn rejects_duplicate_and_empty_class_names() {
        let probabilities = Distribution::new(vec![0.5, 0.5]).unwrap();
        let duplicate = ["A", "A"];
        assert!(matches!(
            head().decide(&DecisionRequest {
                classes: &duplicate,
                probabilities: &probabilities,
                prediction_set: &[0],
                prediction_type: PredictionType::Binary,
                levels_used: None,
                ms: 0,
            }),
            Err(DecisionError::DuplicateClass { .. })
        ));
        let empty = ["A", ""];
        assert!(matches!(
            head().decide(&DecisionRequest {
                classes: &empty,
                probabilities: &probabilities,
                prediction_set: &[0],
                prediction_type: PredictionType::Binary,
                levels_used: None,
                ms: 0,
            }),
            Err(DecisionError::EmptyClassName { index: 1 })
        ));
    }

    #[test]
    fn rejects_a_single_class_and_an_out_of_range_set() {
        let probabilities = distribution([0.5, 0.3, 0.2]);
        let single = ["A"];
        let wide = Distribution::new(vec![1.0]).unwrap();
        assert!(matches!(
            head().decide(&DecisionRequest {
                classes: &single,
                probabilities: &wide,
                prediction_set: &[0],
                prediction_type: PredictionType::Binary,
                levels_used: None,
                ms: 0,
            }),
            Err(DecisionError::TooFewClasses { classes: 1 })
        ));
        assert!(matches!(
            head().decide(&request(&probabilities, &[3])),
            Err(DecisionError::PredictionSetOutOfRange {
                label: 3,
                classes: 3
            })
        ));
    }

    #[test]
    fn rejects_an_invalid_policy() {
        let probabilities = distribution([0.5, 0.3, 0.2]);
        assert!(matches!(
            DecisionHead::new("m", "h", 1.5)
                .decide(&request(&probabilities, &[0]))
                .unwrap_err(),
            DecisionError::InvalidThreshold { .. }
        ));
        assert!(matches!(
            DecisionHead::new("m", "h", f32::NAN)
                .decide(&request(&probabilities, &[0]))
                .unwrap_err(),
            DecisionError::InvalidThreshold { .. }
        ));
        assert!(matches!(
            DecisionHead::new("m", "h", 0.5)
                .with_calibration("temperature_scaling", 0.0)
                .decide(&request(&probabilities, &[0]))
                .unwrap_err(),
            DecisionError::InvalidNominalCoverage { .. }
        ));
        assert!(matches!(
            DecisionHead::new(" ", "h", 0.5)
                .decide(&request(&probabilities, &[0]))
                .unwrap_err(),
            DecisionError::EmptyMetadata { field: "model" }
        ));
    }
}
