//! jeumpa-decide — probability, calibration, conformal, decisions.
//!
//! Tanggung jawab tiap modul dipisah (D5): distribusi tidak mengklaim
//! terkalibrasi, kalibrator tidak mengubah ranking, conformal tidak
//! memberi posterior, dan abstain tidak menyembunyikan error.

#![forbid(unsafe_code)]

pub mod abstain;
pub mod calibration;
pub mod conformal;
pub mod decision;
pub mod dist;
pub mod linear;
pub mod metrics;
pub mod ood;
pub mod schema;
pub mod split;

pub use abstain::{AbstainReason, AbstainReport, PolicyReport};
pub use calibration::{expected_calibration_error, fit_temperature, EceBin, EceReport};
pub use conformal::{ConformalCalibrator, ConformalReport};
pub use decision::{
    DecisionError, DecisionHead, DecisionOutput, DecisionRequest, PredictionType, SCHEMA_VERSION,
};
pub use dist::{DistError, Distribution, SUM_TOLERANCE};
pub use linear::SoftmaxRegression;
pub use metrics::{accuracy, brier_multiclass, confusion_matrix, nll, MetricError};
pub use ood::{threshold_for_false_positive_rate, DetectionReport};
pub use schema::{validate as validate_against_schema, validate_decision_json};
pub use split::{SplitError, SplitManifest, SplitRole};
