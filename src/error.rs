// nrbf-parser - A MS-NRBF binary parser and encoder.
// Copyright (C) 2026  driedpampas@proton.me
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Error types for MS-NRBF decoding, encoding, and interleaved conversion.

use crate::records::PrimitiveType;
use std::io;
use thiserror::Error;

/// Convenience result alias for NRBF operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned while decoding, encoding, or converting MS-NRBF streams.
#[derive(Error, Debug)]
pub enum Error {
    /// Underlying I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// Encountered an unrecognized `RecordTypeEnumeration` tag byte.
    #[error("invalid record type tag: 0x{0:02x}")]
    InvalidRecordType(u8),

    /// Encountered an unrecognized `BinaryTypeEnumeration` byte.
    #[error("invalid binary type: {0}")]
    InvalidBinaryType(u8),

    /// Encountered an unrecognized `BinaryArrayTypeEnumeration` byte.
    #[error("invalid binary array type: {0}")]
    InvalidBinaryArrayType(u8),

    /// Encountered an unrecognized `PrimitiveTypeEnumeration` byte.
    #[error("invalid primitive type: {0}")]
    InvalidPrimitiveType(u8),

    /// String bytes were not valid UTF-8.
    #[error("invalid UTF-8 string: {0}")]
    InvalidUtf8(#[from] std::string::FromUtf8Error),

    /// A `Char` primitive did not form a valid UTF-8 character sequence.
    #[error("invalid UTF-8 character sequence")]
    InvalidChar,

    /// A 7-bit length-prefixed integer overflowed or exceeded 5 bytes.
    #[error("invalid 7-bit variable-length integer")]
    InvalidVarInt,

    /// A length, rank, member count, or null count was negative, zero where forbidden, or overflowed.
    #[error("invalid {context}: {value}")]
    InvalidLength { context: &'static str, value: i64 },

    /// `ClassWithId` referenced a `metadata_id` that was not previously defined.
    #[error("unknown metadata ID: {0}")]
    UnknownMetadataId(i32),

    /// Stream ended in the middle of a record where another nested record was required.
    #[error("unexpected end of stream while reading {0}")]
    UnexpectedEof(&'static str),

    /// A `BinaryType::Primitive` field was not paired with `AdditionalTypeInfo::Primitive`.
    #[error("expected primitive additional type info")]
    MissingPrimitiveTypeInfo,

    /// A `StringValueWithCode` had a primitive type tag other than `PrimitiveType::String`.
    #[error("expected PrimitiveType::String in StringValueWithCode, got {0:?}")]
    ExpectedStringPrimitive(PrimitiveType),

    /// A record contained inconsistent counts or dimensions during encoding or conversion.
    #[error("{context} length mismatch: expected {expected}, got {actual}")]
    LengthMismatch {
        context: &'static str,
        expected: usize,
        actual: usize,
    },

    /// `MessageFlags` on a method record disagreed with its optional inline fields.
    #[error("inconsistent MessageFlags: {0}")]
    InconsistentMessageFlags(&'static str),

    /// A typed primitive record's discriminant did not match its value variant.
    #[error("primitive type mismatch: expected {expected:?}, got {actual:?}")]
    PrimitiveTypeMismatch {
        expected: PrimitiveType,
        actual: PrimitiveType,
    },

    /// Nesting depth exceeded the configured decoder limit.
    #[error("maximum nesting depth exceeded ({0})")]
    MaxDepthExceeded(usize),

    /// Interleaved JSON payload did not match the expected structure.
    #[error("invalid interleaved JSON: {0}")]
    InvalidInterleaved(String),
}
