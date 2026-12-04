//! ONNX model reader and executor for the documented Jeumpa subset.
//!
//! The reader parses `ModelProto` -> `GraphProto` -> `NodeProto` and
//! `TensorProto` initializers (protobuf fields listed in
//! `docs/model-artifact.md`), then executes the graph in listed order.
//! A graph that uses any operator or tensor shape outside the subset is
//! rejected; nothing is approximated silently.

use crate::json::JsonError;
use crate::proto::{self, Decoder, ProtoError};
use std::collections::BTreeMap;
use std::fmt;

/// ONNX `TensorProto.data_type` value for float32.
pub const DATA_TYPE_FLOAT: i64 = 1;

/// A dense float32 tensor.
#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    /// Tensor name as written in the graph.
    pub name: String,
    /// Dimensions, outermost first.
    pub dims: Vec<usize>,
    /// Row-major data.
    pub data: Vec<f32>,
}

impl Tensor {
    /// Number of float elements.
    pub fn element_count(&self) -> usize {
        self.dims.iter().product()
    }
}

/// Reasons a model cannot be loaded or executed.
#[derive(Debug)]
pub enum OnnxError {
    /// The protobuf body was malformed.
    Proto(ProtoError),
    /// A JSON contract file was malformed.
    Json(JsonError),
    /// The model has no graph.
    MissingGraph,
    /// The graph input or output is absent.
    MissingTensor(String),
    /// An operator outside the supported subset.
    UnsupportedOp(String),
    /// A node referenced a tensor that was never produced.
    UnknownTensor(String),
    /// A tensor used a numeric type other than float32.
    UnsupportedDataType(i64),
    /// An operator received the wrong number of inputs.
    Arity {
        op: String,
        expected: usize,
        found: usize,
    },
    /// A shape rule was violated.
    Shape {
        op: String,
        expected: String,
        found: String,
    },
    /// Empty input batch.
    EmptyInput,
    /// The model exceeds the 40M parameter ceiling.
    ParameterCeiling { params: usize },
}

impl fmt::Display for OnnxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Proto(error) => write!(f, "ONNX protobuf: {error}"),
            Self::Json(error) => write!(f, "JSON: {error}"),
            Self::MissingGraph => write!(f, "ONNX model has no graph"),
            Self::MissingTensor(name) => write!(f, "ONNX tensor {name:?} is missing"),
            Self::UnsupportedOp(op) => write!(
                f,
                "ONNX operator {op:?} is outside the Jeumpa subset (MatMul, Add, Div, Relu, Tanh, Softmax, Identity)"
            ),
            Self::UnknownTensor(name) => write!(f, "ONNX tensor {name:?} is never produced"),
            Self::UnsupportedDataType(code) => {
                write!(f, "ONNX tensor data type {code} is not float32")
            }
            Self::Arity {
                op,
                expected,
                found,
            } => write!(f, "{op} expects {expected} inputs, found {found}"),
            Self::Shape {
                op,
                expected,
                found,
            } => write!(f, "{op} shape mismatch: expected {expected}, found {found}"),
            Self::EmptyInput => write!(f, "ONNX execution needs at least one input row"),
            Self::ParameterCeiling { params } => write!(
                f,
                "model has {params} initializer elements, above the 40,000,000 ceiling"
            ),
        }
    }
}

impl std::error::Error for OnnxError {}

impl From<ProtoError> for OnnxError {
    fn from(error: ProtoError) -> Self {
        Self::Proto(error)
    }
}

impl From<JsonError> for OnnxError {
    fn from(error: JsonError) -> Self {
        Self::Json(error)
    }
}

#[derive(Debug, Clone)]
struct Node {
    op: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    axis: Option<i64>,
}

#[derive(Debug, Clone)]
struct Value {
    dims: Vec<usize>,
    data: Vec<f32>,
}

/// A loaded ONNX graph restricted to the Jeumpa subset.
#[derive(Debug, Clone)]
pub struct OnnxModel {
    input_name: String,
    input_shape: Vec<Option<usize>>,
    output_name: String,
    nodes: Vec<Node>,
    initializers: BTreeMap<String, Tensor>,
    opset: i64,
}

impl OnnxModel {
    /// Parses an ONNX `ModelProto`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, OnnxError> {
        let graph = model_graph(bytes)?;
        let mut initializers = BTreeMap::new();
        let mut graph_inputs = Vec::new();
        let mut graph_outputs = Vec::new();
        let mut nodes = Vec::new();
        let mut decoder = Decoder::new(graph);
        while let Some((field, wire)) = decoder.tag()? {
            match (field, wire) {
                (1, proto::WIRE_LEN) => nodes.push(parse_node(decoder.bytes()?)?),
                (5, proto::WIRE_LEN) => {
                    let tensor = parse_tensor(decoder.bytes()?)?;
                    initializers.insert(tensor.name.clone(), tensor);
                }
                (11, proto::WIRE_LEN) => graph_inputs.push(parse_value_info(decoder.bytes()?)?),
                (12, proto::WIRE_LEN) => graph_outputs.push(parse_value_info(decoder.bytes()?)?),
                (_, wire) => decoder.skip(wire)?,
            }
        }

        let (input_name, input_shape) = graph_inputs
            .into_iter()
            .find(|(name, _)| !initializers.contains_key(name))
            .ok_or(OnnxError::MissingGraph)?;
        let (output_name, _) = graph_outputs
            .into_iter()
            .next()
            .ok_or(OnnxError::MissingGraph)?;

        let model = Self {
            input_name,
            input_shape,
            output_name,
            nodes,
            initializers,
            opset: parse_opset(bytes)?,
        };
        if model.parameter_count() > jeumpa_core::MAX_NEURAL_PARAMS {
            return Err(OnnxError::ParameterCeiling {
                params: model.parameter_count(),
            });
        }
        Ok(model)
    }

    /// ONNX opset version declared by the model.
    pub fn opset(&self) -> i64 {
        self.opset
    }

    /// Graph input name.
    pub fn input_name(&self) -> &str {
        &self.input_name
    }

    /// Declared input shape; `None` entries are symbolic dimensions.
    pub fn input_shape(&self) -> &[Option<usize>] {
        &self.input_shape
    }

    /// Graph output name.
    pub fn output_name(&self) -> &str {
        &self.output_name
    }

    /// Operator names in graph order.
    pub fn ops(&self) -> Vec<&str> {
        self.nodes.iter().map(|node| node.op.as_str()).collect()
    }

    /// Initializer by name.
    pub fn initializer(&self, name: &str) -> Option<&Tensor> {
        self.initializers.get(name)
    }

    /// Sum of initializer elements: the cost this graph actually loads.
    pub fn parameter_count(&self) -> usize {
        self.initializers.values().map(Tensor::element_count).sum()
    }

    /// Executes the graph for `rows` of input features.
    ///
    /// Returns one output row per input row. Rows must all have the width
    /// declared by the graph input.
    pub fn run(&self, rows: &[Vec<f32>]) -> Result<Vec<Vec<f32>>, OnnxError> {
        if rows.is_empty() {
            return Err(OnnxError::EmptyInput);
        }
        let width = self
            .input_shape
            .last()
            .copied()
            .flatten()
            .ok_or_else(|| OnnxError::Shape {
                op: "input".to_string(),
                expected: "a concrete feature width".to_string(),
                found: format!("{:?}", self.input_shape),
            })?;
        for (index, row) in rows.iter().enumerate() {
            if row.len() != width {
                return Err(OnnxError::Shape {
                    op: "input".to_string(),
                    expected: format!("[* , {width}]"),
                    found: format!("row {index} has [{}]", row.len()),
                });
            }
        }

        let mut env: BTreeMap<String, Value> = self
            .initializers
            .iter()
            .map(|(name, tensor)| {
                (
                    name.clone(),
                    Value {
                        dims: tensor.dims.clone(),
                        data: tensor.data.clone(),
                    },
                )
            })
            .collect();
        env.insert(
            self.input_name.clone(),
            Value {
                dims: vec![rows.len(), width],
                data: rows.iter().flat_map(|row| row.iter().copied()).collect(),
            },
        );

        for node in &self.nodes {
            let mut inputs = Vec::with_capacity(node.inputs.len());
            for name in &node.inputs {
                let value = env
                    .get(name)
                    .cloned()
                    .ok_or_else(|| OnnxError::UnknownTensor(name.clone()))?;
                inputs.push(value);
            }
            let output = execute(node, &inputs)?;
            if let Some(name) = node.outputs.first() {
                env.insert(name.clone(), output);
            }
        }

        let out = env
            .get(&self.output_name)
            .ok_or_else(|| OnnxError::MissingTensor(self.output_name.clone()))?;
        if out.dims.len() != 2 || out.dims[0] != rows.len() {
            return Err(OnnxError::Shape {
                op: "output".to_string(),
                expected: format!("[{}, classes]", rows.len()),
                found: format!("{:?}", out.dims),
            });
        }
        let classes = out.dims[1];
        Ok(out
            .data
            .chunks(classes)
            .map(|chunk| chunk.to_vec())
            .collect())
    }
}

fn model_graph(bytes: &[u8]) -> Result<&[u8], OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut graph = None;
    while let Some((field, wire)) = decoder.tag()? {
        if field == 7 && wire == proto::WIRE_LEN {
            graph = Some(decoder.bytes()?);
        } else {
            decoder.skip(wire)?;
        }
    }
    graph.ok_or(OnnxError::MissingGraph)
}

fn parse_opset(bytes: &[u8]) -> Result<i64, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut version = 0i64;
    while let Some((field, wire)) = decoder.tag()? {
        if field == 8 && wire == proto::WIRE_LEN {
            let body = decoder.bytes()?;
            let mut inner = Decoder::new(body);
            while let Some((field, wire)) = inner.tag()? {
                if field == 2 && wire == proto::WIRE_VARINT {
                    version = inner.varint()? as i64;
                } else {
                    inner.skip(wire)?;
                }
            }
        } else {
            decoder.skip(wire)?;
        }
    }
    Ok(version)
}

fn parse_node(bytes: &[u8]) -> Result<Node, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut op = String::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut axis = None;
    while let Some((field, wire)) = decoder.tag()? {
        match (field, wire) {
            (1, proto::WIRE_LEN) => inputs.push(proto::utf8(decoder.bytes()?)?.to_string()),
            (2, proto::WIRE_LEN) => outputs.push(proto::utf8(decoder.bytes()?)?.to_string()),
            (4, proto::WIRE_LEN) => op = proto::utf8(decoder.bytes()?)?.to_string(),
            (5, proto::WIRE_LEN) => {
                if let Some(found) = parse_attribute_axis(decoder.bytes()?)? {
                    axis = Some(found);
                }
            }
            (_, wire) => decoder.skip(wire)?,
        }
    }
    Ok(Node {
        op,
        inputs,
        outputs,
        axis,
    })
}

fn parse_attribute_axis(bytes: &[u8]) -> Result<Option<i64>, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut name = String::new();
    let mut value = None;
    while let Some((field, wire)) = decoder.tag()? {
        match (field, wire) {
            (1, proto::WIRE_LEN) => name = proto::utf8(decoder.bytes()?)?.to_string(),
            (3, proto::WIRE_VARINT) => value = Some(decoder.varint()? as i64),
            (_, wire) => decoder.skip(wire)?,
        }
    }
    Ok(if name == "axis" { value } else { None })
}

fn parse_tensor(bytes: &[u8]) -> Result<Tensor, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut name = String::new();
    let mut dims: Vec<i64> = Vec::new();
    let mut data_type = DATA_TYPE_FLOAT;
    let mut float_data = Vec::new();
    let mut raw_data: Option<&[u8]> = None;
    while let Some((field, wire)) = decoder.tag()? {
        match field {
            1 => proto::int64_field(&mut decoder, wire, &mut dims)?,
            2 => data_type = decoder.varint()? as i64,
            4 => proto::float_field(&mut decoder, wire, &mut float_data)?,
            8 => name = proto::utf8(decoder.bytes()?)?.to_string(),
            9 => raw_data = Some(decoder.bytes()?),
            _ => decoder.skip(wire)?,
        }
    }
    if data_type != DATA_TYPE_FLOAT {
        return Err(OnnxError::UnsupportedDataType(data_type));
    }
    let mut shape = Vec::with_capacity(dims.len());
    for dim in dims {
        shape.push(usize::try_from(dim).map_err(|_| OnnxError::Shape {
            op: "initializer".to_string(),
            expected: "non-negative dimensions".to_string(),
            found: format!("{dim}"),
        })?);
    }
    let expected: usize = shape.iter().product();
    let mut data = Vec::with_capacity(expected);
    if let Some(raw) = raw_data {
        if raw.len() % 4 != 0 {
            return Err(OnnxError::Shape {
                op: "initializer".to_string(),
                expected: "float32 raw data divisible by 4".to_string(),
                found: format!("{} bytes", raw.len()),
            });
        }
        for chunk in raw.as_chunks::<4>().0 {
            data.push(f32::from_le_bytes(*chunk));
        }
    } else {
        data = float_data;
    }
    if data.len() != expected {
        return Err(OnnxError::Shape {
            op: "initializer".to_string(),
            expected: format!("{expected} elements"),
            found: format!("{} elements", data.len()),
        });
    }
    Ok(Tensor {
        name,
        dims: shape,
        data,
    })
}

fn parse_value_info(bytes: &[u8]) -> Result<(String, Vec<Option<usize>>), OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut name = String::new();
    let mut shape = Vec::new();
    while let Some((field, wire)) = decoder.tag()? {
        match (field, wire) {
            (1, proto::WIRE_LEN) => name = proto::utf8(decoder.bytes()?)?.to_string(),
            (2, proto::WIRE_LEN) => shape = parse_type_shape(decoder.bytes()?)?,
            (_, wire) => decoder.skip(wire)?,
        }
    }
    Ok((name, shape))
}

fn parse_type_shape(bytes: &[u8]) -> Result<Vec<Option<usize>>, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut shape = Vec::new();
    while let Some((field, wire)) = decoder.tag()? {
        if field == 1 && wire == proto::WIRE_LEN {
            shape = parse_tensor_type(decoder.bytes()?)?;
        } else {
            decoder.skip(wire)?;
        }
    }
    Ok(shape)
}

fn parse_tensor_type(bytes: &[u8]) -> Result<Vec<Option<usize>>, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut shape = Vec::new();
    while let Some((field, wire)) = decoder.tag()? {
        if field == 2 && wire == proto::WIRE_LEN {
            shape = parse_shape(decoder.bytes()?)?;
        } else {
            decoder.skip(wire)?;
        }
    }
    Ok(shape)
}

fn parse_shape(bytes: &[u8]) -> Result<Vec<Option<usize>>, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut dims = Vec::new();
    while let Some((field, wire)) = decoder.tag()? {
        if field == 1 && wire == proto::WIRE_LEN {
            dims.push(parse_dimension(decoder.bytes()?)?);
        } else {
            decoder.skip(wire)?;
        }
    }
    Ok(dims)
}

fn parse_dimension(bytes: &[u8]) -> Result<Option<usize>, OnnxError> {
    let mut decoder = Decoder::new(bytes);
    let mut size = None;
    while let Some((field, wire)) = decoder.tag()? {
        if field == 1 && wire == proto::WIRE_VARINT {
            size = Some(usize::try_from(decoder.varint()?).unwrap_or(0));
        } else {
            decoder.skip(wire)?;
        }
    }
    Ok(size)
}

fn arity(node: &Node, expected: usize, found: usize) -> Result<(), OnnxError> {
    if found != expected {
        return Err(OnnxError::Arity {
            op: node.op.clone(),
            expected,
            found,
        });
    }
    Ok(())
}

fn execute(node: &Node, inputs: &[Value]) -> Result<Value, OnnxError> {
    match node.op.as_str() {
        "MatMul" => {
            arity(node, 2, inputs.len())?;
            matmul(node, &inputs[0], &inputs[1])
        }
        "Add" => {
            arity(node, 2, inputs.len())?;
            broadcast(node, &inputs[0], &inputs[1], |a, b| a + b)
        }
        "Div" => {
            arity(node, 2, inputs.len())?;
            broadcast(node, &inputs[0], &inputs[1], |a, b| a / b)
        }
        "Relu" => {
            arity(node, 1, inputs.len())?;
            map_elements(&inputs[0], |value| value.max(0.0))
        }
        "Tanh" => {
            arity(node, 1, inputs.len())?;
            map_elements(&inputs[0], f32::tanh)
        }
        "Softmax" => {
            arity(node, 1, inputs.len())?;
            softmax(node, &inputs[0])
        }
        "Identity" => {
            arity(node, 1, inputs.len())?;
            Ok(inputs[0].clone())
        }
        other => Err(OnnxError::UnsupportedOp(other.to_string())),
    }
}

fn matmul(node: &Node, left: &Value, right: &Value) -> Result<Value, OnnxError> {
    if left.dims.len() != 2 || right.dims.len() != 2 {
        return Err(OnnxError::Shape {
            op: node.op.clone(),
            expected: "two rank-2 operands".to_string(),
            found: format!("{:?} x {:?}", left.dims, right.dims),
        });
    }
    let (rows, inner) = (left.dims[0], left.dims[1]);
    let (inner_right, cols) = (right.dims[0], right.dims[1]);
    if inner != inner_right {
        return Err(OnnxError::Shape {
            op: node.op.clone(),
            expected: format!("[{rows}, {inner}] x [{inner}, cols]"),
            found: format!("{:?} x {:?}", left.dims, right.dims),
        });
    }
    let mut data = vec![0.0f32; rows * cols];
    for (index, output) in data.iter_mut().enumerate() {
        let row = index / cols;
        let col = index % cols;
        let left_row = &left.data[row * inner..(row + 1) * inner];
        *output = left_row
            .iter()
            .zip(right.data.iter().skip(col).step_by(cols))
            .map(|(a, b)| a * b)
            .sum();
    }
    Ok(Value {
        dims: vec![rows, cols],
        data,
    })
}

/// Elementwise op with the broadcasting the contract allows: same shape,
/// a scalar, or a vector over the last dimension.
fn broadcast<F>(node: &Node, left: &Value, right: &Value, op: F) -> Result<Value, OnnxError>
where
    F: Fn(f32, f32) -> f32,
{
    let (wide, narrow) = if left.data.len() >= right.data.len() {
        (left, right)
    } else {
        (right, left)
    };
    let swapped = !std::ptr::eq(wide, left);
    let combine = |a: f32, b: f32| if swapped { op(b, a) } else { op(a, b) };

    if left.dims == right.dims {
        let data = left
            .data
            .iter()
            .zip(right.data.iter())
            .map(|(a, b)| combine(*a, *b))
            .collect();
        return Ok(Value {
            dims: left.dims.clone(),
            data,
        });
    }
    if narrow.data.len() == 1 {
        let scalar = narrow.data[0];
        let data = wide
            .data
            .iter()
            .map(|value| combine(*value, scalar))
            .collect();
        return Ok(Value {
            dims: wide.dims.clone(),
            data,
        });
    }
    if narrow.dims.len() == 1 && wide.dims.len() == 2 && narrow.dims[0] == wide.dims[1] {
        let cols = wide.dims[1];
        let data = wide
            .data
            .iter()
            .enumerate()
            .map(|(index, value)| combine(*value, narrow.data[index % cols]))
            .collect();
        return Ok(Value {
            dims: wide.dims.clone(),
            data,
        });
    }
    Err(OnnxError::Shape {
        op: node.op.clone(),
        expected: "equal shapes, scalar, or last-dimension vector".to_string(),
        found: format!("{:?} vs {:?}", left.dims, right.dims),
    })
}

/// Element-wise unary op that keeps the input shape.
fn map_elements(input: &Value, op: impl Fn(f32) -> f32) -> Result<Value, OnnxError> {
    Ok(Value {
        dims: input.dims.clone(),
        data: input.data.iter().map(|value| op(*value)).collect(),
    })
}

fn softmax(node: &Node, input: &Value) -> Result<Value, OnnxError> {
    if input.dims.len() != 2 {
        return Err(OnnxError::Shape {
            op: node.op.clone(),
            expected: "rank-2 input".to_string(),
            found: format!("{:?}", input.dims),
        });
    }
    let axis = node.axis.unwrap_or(1);
    if axis != 1 && axis != -1 {
        return Err(OnnxError::Shape {
            op: node.op.clone(),
            expected: "axis 1 or -1".to_string(),
            found: format!("axis {axis}"),
        });
    }
    let cols = input.dims[1];
    let mut data = input.data.clone();
    for row in data.chunks_mut(cols) {
        let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut sum = 0.0f32;
        for value in row.iter_mut() {
            *value = (*value - max).exp();
            sum += *value;
        }
        if sum > 0.0 && sum.is_finite() {
            for value in row.iter_mut() {
                *value /= sum;
            }
        }
    }
    Ok(Value {
        dims: input.dims.clone(),
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::{OnnxError, OnnxModel};

    fn field(number: u32, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![((number << 3) | 2) as u8];
        let mut len = payload.len();
        while len >= 0x80 {
            out.push(((len & 0x7f) | 0x80) as u8);
            len >>= 7;
        }
        out.push(len as u8);
        out.extend_from_slice(payload);
        out
    }

    fn scalar_field(number: u32, value: u64) -> Vec<u8> {
        let mut out = vec![(number << 3) as u8];
        let mut remaining = value;
        loop {
            let byte = (remaining & 0x7f) as u8;
            remaining >>= 7;
            if remaining == 0 {
                out.push(byte);
                break;
            }
            out.push(byte | 0x80);
        }
        out
    }

    fn value_info(name: &str, dims: &[Option<u64>]) -> Vec<u8> {
        let shape = dims
            .iter()
            .map(|dim| match dim {
                Some(size) => field(1, &scalar_field(1, *size)),
                None => field(1, &[]),
            })
            .collect::<Vec<_>>()
            .concat();
        let tensor = [scalar_field(1, 1), field(2, &shape)].concat();
        let tensor_type = field(1, &tensor);
        [field(1, name.as_bytes()), field(2, &tensor_type)].concat()
    }

    /// Builds a minimal graph with declared input/output around one node.
    fn build(op: &str, inputs: &[&str]) -> Vec<u8> {
        let mut node = Vec::new();
        for input in inputs {
            node.extend(field(1, input.as_bytes()));
        }
        node.extend(field(2, b"y"));
        node.extend(field(4, op.as_bytes()));

        let mut graph = field(1, &node);
        graph.extend(field(11, &value_info("x", &[None, Some(30)])));
        graph.extend(field(12, &value_info("y", &[None, Some(2)])));
        field(7, &graph)
    }

    #[test]
    fn empty_bytes_are_rejected() {
        assert!(matches!(
            OnnxModel::from_bytes(&[]),
            Err(OnnxError::MissingGraph)
        ));
    }

    #[test]
    fn unknown_operator_is_rejected_by_name() {
        let bytes = build("Sigmoid", &["x"]);
        let model = OnnxModel::from_bytes(&bytes).unwrap();
        let error = model.run(&[vec![1.0; 30]]).unwrap_err();
        assert!(matches!(error, OnnxError::UnsupportedOp(ref op) if op == "Sigmoid"));
    }

    #[test]
    fn relu_and_tanh_preserve_shape_and_value() {
        let input = vec![-2.0f32, -0.5, 0.0, 0.25, 3.0];
        let mut row = input.clone();
        row.resize(30, 0.0);

        let relu = build("Relu", &["x"]);
        let relu = OnnxModel::from_bytes(&relu).unwrap();
        let out = relu.run(&[row.clone()]).unwrap();
        assert_eq!(out[0].len(), 30);
        assert_eq!(out[0][0], 0.0);
        assert_eq!(out[0][4], 3.0);

        let tanh = build("Tanh", &["x"]);
        let tanh = OnnxModel::from_bytes(&tanh).unwrap();
        let out = tanh.run(&[row]).unwrap();
        for (value, input) in out[0].iter().zip(input.iter()) {
            assert!((value - input.tanh()).abs() < 1e-7, "{value} vs {input}");
        }
    }

    #[test]
    fn missing_graph_input_is_rejected() {
        // A graph with a node but no declared input or output.
        let node = field(4, b"Softmax");
        let graph = field(1, &node);
        let model = field(7, &graph);
        assert!(matches!(
            OnnxModel::from_bytes(&model),
            Err(OnnxError::MissingGraph)
        ));
    }
}
