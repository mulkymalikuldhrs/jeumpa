//! Minimal protobuf wire-format reader.
//!
//! ONNX files are protobuf messages. Jeumpa reads only the fields it
//! documents in `docs/model-artifact.md`; every other field is skipped by
//! wire type, which is what the protobuf format requires of readers.

use std::fmt;

/// Wire types defined by the protobuf encoding.
pub const WIRE_VARINT: u8 = 0;
pub const WIRE_FIXED64: u8 = 1;
pub const WIRE_LEN: u8 = 2;
pub const WIRE_FIXED32: u8 = 5;

/// Malformed protobuf input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    /// The buffer ended in the middle of a value.
    Truncated,
    /// A varint used more than ten bytes.
    VarintTooLong,
    /// A wire type this reader cannot skip.
    BadWireType(u8),
    /// A string field was not valid UTF-8.
    InvalidUtf8,
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "protobuf buffer ends mid-value"),
            Self::VarintTooLong => write!(f, "varint is longer than 64 bits"),
            Self::BadWireType(wire) => write!(f, "unsupported protobuf wire type {wire}"),
            Self::InvalidUtf8 => write!(f, "protobuf string is not valid UTF-8"),
        }
    }
}

impl std::error::Error for ProtoError {}

/// A cursor over one protobuf message body.
pub struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    /// Wraps a message body.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Bytes left to read.
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// True when every byte has been consumed.
    pub fn is_empty(&self) -> bool {
        self.pos >= self.data.len()
    }

    /// Reads a base-128 varint.
    pub fn varint(&mut self) -> Result<u64, ProtoError> {
        let mut result = 0u64;
        let mut shift = 0u32;
        loop {
            let byte = *self.data.get(self.pos).ok_or(ProtoError::Truncated)?;
            self.pos += 1;
            if shift >= 64 {
                return Err(ProtoError::VarintTooLong);
            }
            result |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
        }
    }

    /// Reads the next field tag, or `None` at the end of the message.
    pub fn tag(&mut self) -> Result<Option<(u32, u8)>, ProtoError> {
        if self.is_empty() {
            return Ok(None);
        }
        let key = self.varint()?;
        Ok(Some(((key >> 3) as u32, (key & 7) as u8)))
    }

    /// Reads a length-delimited field body.
    pub fn bytes(&mut self) -> Result<&'a [u8], ProtoError> {
        let len = usize::try_from(self.varint()?).map_err(|_| ProtoError::Truncated)?;
        let end = self.pos.checked_add(len).ok_or(ProtoError::Truncated)?;
        if end > self.data.len() {
            return Err(ProtoError::Truncated);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    /// Reads a fixed 32-bit little-endian value.
    pub fn fixed32(&mut self) -> Result<[u8; 4], ProtoError> {
        let end = self.pos.checked_add(4).ok_or(ProtoError::Truncated)?;
        let slice = self.data.get(self.pos..end).ok_or(ProtoError::Truncated)?;
        let mut out = [0u8; 4];
        out.copy_from_slice(slice);
        self.pos = end;
        Ok(out)
    }

    /// Reads one float32 value.
    pub fn float(&mut self) -> Result<f32, ProtoError> {
        Ok(f32::from_le_bytes(self.fixed32()?))
    }

    /// Skips a field body by wire type.
    pub fn skip(&mut self, wire: u8) -> Result<(), ProtoError> {
        match wire {
            WIRE_VARINT => {
                self.varint()?;
            }
            WIRE_FIXED64 => {
                let end = self.pos.checked_add(8).ok_or(ProtoError::Truncated)?;
                if end > self.data.len() {
                    return Err(ProtoError::Truncated);
                }
                self.pos = end;
            }
            WIRE_LEN => {
                self.bytes()?;
            }
            WIRE_FIXED32 => {
                self.fixed32()?;
            }
            other => return Err(ProtoError::BadWireType(other)),
        }
        Ok(())
    }
}

/// Reads a field body as UTF-8 text.
pub fn utf8(bytes: &[u8]) -> Result<&str, ProtoError> {
    std::str::from_utf8(bytes).map_err(|_| ProtoError::InvalidUtf8)
}

/// Appends a repeated `int64` field, packed or unpacked.
pub fn int64_field(
    decoder: &mut Decoder<'_>,
    wire: u8,
    out: &mut Vec<i64>,
) -> Result<(), ProtoError> {
    match wire {
        WIRE_VARINT => out.push(decoder.varint()? as i64),
        WIRE_LEN => {
            let mut packed = Decoder::new(decoder.bytes()?);
            while !packed.is_empty() {
                out.push(packed.varint()? as i64);
            }
        }
        other => return Err(ProtoError::BadWireType(other)),
    }
    Ok(())
}

/// Appends a repeated `float` field, packed or unpacked.
pub fn float_field(
    decoder: &mut Decoder<'_>,
    wire: u8,
    out: &mut Vec<f32>,
) -> Result<(), ProtoError> {
    match wire {
        WIRE_FIXED32 => out.push(decoder.float()?),
        WIRE_LEN => {
            let bytes = decoder.bytes()?;
            if bytes.len() % 4 != 0 {
                return Err(ProtoError::Truncated);
            }
            for chunk in bytes.as_chunks::<4>().0 {
                out.push(f32::from_le_bytes(*chunk));
            }
        }
        other => return Err(ProtoError::BadWireType(other)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{float_field, int64_field, Decoder, ProtoError, WIRE_LEN};

    #[test]
    fn reads_single_byte_varint() {
        let mut decoder = Decoder::new(&[0x96, 0x01]);
        assert_eq!(decoder.varint().unwrap(), 150);
        assert!(decoder.is_empty());
    }

    #[test]
    fn rejects_overlong_varint() {
        let mut decoder = Decoder::new(&[0xff; 12]);
        assert_eq!(decoder.varint(), Err(ProtoError::VarintTooLong));
    }

    #[test]
    fn rejects_truncated_length_delimited_field() {
        let mut decoder = Decoder::new(&[0x05, b'a']);
        assert_eq!(decoder.bytes(), Err(ProtoError::Truncated));
    }

    #[test]
    fn skips_unknown_fields_by_wire_type() {
        let mut decoder = Decoder::new(&[0x08, 0x2a, 0x12, 0x02, b'h', b'i', 0x1d, 1, 2, 3, 4]);
        while let Some((field, wire)) = decoder.tag().unwrap() {
            match field {
                1 => assert_eq!(decoder.varint().unwrap(), 42),
                2 => assert_eq!(decoder.bytes().unwrap(), b"hi"),
                _ => decoder.skip(wire).unwrap(),
            }
        }
    }

    #[test]
    fn reads_packed_and_unpacked_int64() {
        let mut decoder = Decoder::new(&[0x03, 0x01, 0x02, 0x03]);
        let mut values = Vec::new();
        int64_field(&mut decoder, WIRE_LEN, &mut values).unwrap();
        assert_eq!(values, vec![1, 2, 3]);

        let mut decoder = Decoder::new(&[0x07]);
        let mut single = Vec::new();
        int64_field(&mut decoder, 0, &mut single).unwrap();
        assert_eq!(single, vec![7]);
    }

    #[test]
    fn reads_packed_floats() {
        let mut body = vec![0x08];
        body.extend_from_slice(&1.5f32.to_le_bytes());
        body.extend_from_slice(&(-2.0f32).to_le_bytes());
        let mut decoder = Decoder::new(&body);
        let mut values = Vec::new();
        float_field(&mut decoder, WIRE_LEN, &mut values).unwrap();
        assert_eq!(values, vec![1.5, -2.0]);
    }
}
