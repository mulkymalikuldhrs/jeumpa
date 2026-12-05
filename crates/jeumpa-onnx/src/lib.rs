//! jeumpa-onnx — restricted ONNX reader and executor, no dependencies.
//!
//! Jeumpa does not bundle a general ONNX runtime. This crate reads the
//! small graph subset that `train/export_onnx.py` emits (ADR-0004) and
//! executes it with plain Rust, so the offline inference path stays
//! auditable, deterministic, and free of C/C++ shared libraries.
//!
//! Supported operators: `MatMul`, `Add`, `Div`, `Relu`, `Tanh`, `Softmax`,
//! `Identity`. Anything else is rejected with [`OnnxError::UnsupportedOp`]
//! instead of being silently approximated.

#![forbid(unsafe_code)]

pub mod json;
pub mod model;
pub mod proto;

pub use json::{parse as parse_json, Json, JsonError};
pub use model::{OnnxError, OnnxModel, Tensor, DATA_TYPE_FLOAT};
pub use proto::ProtoError;
