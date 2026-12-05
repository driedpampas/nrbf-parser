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

//! Data types representing MS-NRBF records and enumerations.

use crate::error::{Error, Result};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// MS-NRBF `RecordTypeEnumeration` (section 2.1.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum RecordType {
    SerializedStreamHeader = 0,
    ClassWithId = 1,
    SystemClassWithMembers = 2,
    ClassWithMembers = 3,
    SystemClassWithMembersAndTypes = 4,
    ClassWithMembersAndTypes = 5,
    BinaryObjectString = 6,
    BinaryArray = 7,
    MemberPrimitiveTyped = 8,
    MemberReference = 9,
    ObjectNull = 10,
    MessageEnd = 11,
    BinaryLibrary = 12,
    ObjectNullMultiple256 = 13,
    ObjectNullMultiple = 14,
    ArraySinglePrimitive = 15,
    ArraySingleObject = 16,
    ArraySingleString = 17,
    BinaryMethodCall = 21,
    BinaryMethodReturn = 22,
}

impl TryFrom<u8> for RecordType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0 => Ok(Self::SerializedStreamHeader),
            1 => Ok(Self::ClassWithId),
            2 => Ok(Self::SystemClassWithMembers),
            3 => Ok(Self::ClassWithMembers),
            4 => Ok(Self::SystemClassWithMembersAndTypes),
            5 => Ok(Self::ClassWithMembersAndTypes),
            6 => Ok(Self::BinaryObjectString),
            7 => Ok(Self::BinaryArray),
            8 => Ok(Self::MemberPrimitiveTyped),
            9 => Ok(Self::MemberReference),
            10 => Ok(Self::ObjectNull),
            11 => Ok(Self::MessageEnd),
            12 => Ok(Self::BinaryLibrary),
            13 => Ok(Self::ObjectNullMultiple256),
            14 => Ok(Self::ObjectNullMultiple),
            15 => Ok(Self::ArraySinglePrimitive),
            16 => Ok(Self::ArraySingleObject),
            17 => Ok(Self::ArraySingleString),
            21 => Ok(Self::BinaryMethodCall),
            22 => Ok(Self::BinaryMethodReturn),
            _ => Err(Error::InvalidRecordType(value)),
        }
    }
}

/// MS-NRBF `BinaryTypeEnumeration` (section 2.1.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum BinaryType {
    Primitive = 0,
    String = 1,
    Object = 2,
    SystemClass = 3,
    Class = 4,
    ObjectArray = 5,
    StringArray = 6,
    PrimitiveArray = 7,
}

impl TryFrom<u8> for BinaryType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0 => Ok(Self::Primitive),
            1 => Ok(Self::String),
            2 => Ok(Self::Object),
            3 => Ok(Self::SystemClass),
            4 => Ok(Self::Class),
            5 => Ok(Self::ObjectArray),
            6 => Ok(Self::StringArray),
            7 => Ok(Self::PrimitiveArray),
            _ => Err(Error::InvalidBinaryType(value)),
        }
    }
}

/// MS-NRBF `BinaryArrayTypeEnumeration` (section 2.4.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum BinaryArrayType {
    Single = 0,
    Jagged = 1,
    Rectangular = 2,
    SingleOffset = 3,
    JaggedOffset = 4,
    RectangularOffset = 5,
}

impl BinaryArrayType {
    /// Returns `true` if this array layout includes explicit lower bounds.
    pub const fn has_lower_bounds(self) -> bool {
        matches!(
            self,
            Self::SingleOffset | Self::JaggedOffset | Self::RectangularOffset
        )
    }
}

impl TryFrom<u8> for BinaryArrayType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            0 => Ok(Self::Single),
            1 => Ok(Self::Jagged),
            2 => Ok(Self::Rectangular),
            3 => Ok(Self::SingleOffset),
            4 => Ok(Self::JaggedOffset),
            5 => Ok(Self::RectangularOffset),
            _ => Err(Error::InvalidBinaryArrayType(value)),
        }
    }
}

/// MS-NRBF `PrimitiveTypeEnumeration` (section 2.1.2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[repr(u8)]
pub enum PrimitiveType {
    Boolean = 1,
    Byte = 2,
    Char = 3,
    Decimal = 5,
    Double = 6,
    Int16 = 7,
    Int32 = 8,
    Int64 = 9,
    SByte = 10,
    Single = 11,
    TimeSpan = 12,
    DateTime = 13,
    UInt16 = 14,
    UInt32 = 15,
    UInt64 = 16,
    Null = 17,
    String = 18,
}

impl TryFrom<u8> for PrimitiveType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            1 => Ok(Self::Boolean),
            2 => Ok(Self::Byte),
            3 => Ok(Self::Char),
            5 => Ok(Self::Decimal),
            6 => Ok(Self::Double),
            7 => Ok(Self::Int16),
            8 => Ok(Self::Int32),
            9 => Ok(Self::Int64),
            10 => Ok(Self::SByte),
            11 => Ok(Self::Single),
            12 => Ok(Self::TimeSpan),
            13 => Ok(Self::DateTime),
            14 => Ok(Self::UInt16),
            15 => Ok(Self::UInt32),
            16 => Ok(Self::UInt64),
            17 => Ok(Self::Null),
            18 => Ok(Self::String),
            _ => Err(Error::InvalidPrimitiveType(value)),
        }
    }
}

/// MS-NRBF `MessageFlags` bitfield (section 2.2.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MessageFlags(pub u32);

impl MessageFlags {
    pub const NO_ARGS: u32 = 0x0000_0001;
    pub const ARGS_INLINE: u32 = 0x0000_0002;
    pub const ARGS_IS_ARRAY: u32 = 0x0000_0004;
    pub const ARGS_IN_ARRAY: u32 = 0x0000_0008;
    pub const NO_CONTEXT: u32 = 0x0000_0010;
    pub const CONTEXT_INLINE: u32 = 0x0000_0020;
    pub const CONTEXT_IN_ARRAY: u32 = 0x0000_0040;
    pub const METHOD_SIGNATURE_IN_ARRAY: u32 = 0x0000_0080;
    pub const PROPERTIES_IN_ARRAY: u32 = 0x0000_0100;
    pub const NO_RETURN_VALUE: u32 = 0x0000_0200;
    pub const RETURN_VALUE_VOID: u32 = 0x0000_0400;
    pub const RETURN_VALUE_INLINE: u32 = 0x0000_0800;
    pub const RETURN_VALUE_IN_ARRAY: u32 = 0x0000_1000;
    pub const EXCEPTION_IN_ARRAY: u32 = 0x0000_2000;
    pub const GENERIC_METHOD: u32 = 0x0000_8000;

    /// Creates a `MessageFlags` value from raw bits.
    pub const fn new(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw `u32` bitmask.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `flag` are set.
    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    /// Returns a copy with `flag` bits set.
    pub const fn with(self, flag: u32) -> Self {
        Self(self.0 | flag)
    }
}

/// MS-NRBF `SerializationHeaderRecord` (section 2.6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SerializationHeader {
    pub root_id: i32,
    pub header_id: i32,
    pub major_version: i32,
    pub minor_version: i32,
}

/// MS-NRBF `BinaryLibrary` record (section 2.6.2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BinaryLibrary {
    pub library_id: i32,
    pub library_name: String,
}

/// MS-NRBF `ClassInfo` structure (section 2.3.1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ClassInfo {
    pub object_id: i32,
    pub name: String,
    pub member_names: Vec<String>,
}

/// MS-NRBF `MemberTypeInfo` structure (section 2.3.1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MemberTypeInfo {
    pub binary_type_enums: Vec<BinaryType>,
    pub additional_infos: Vec<AdditionalTypeInfo>,
}

/// Additional type metadata accompanying certain `BinaryType` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum AdditionalTypeInfo {
    /// Element or field primitive type (for `BinaryType::Primitive` and `BinaryType::PrimitiveArray`).
    Primitive(PrimitiveType),
    /// System class type name (for `BinaryType::SystemClass`).
    SystemClass(String),
    /// Non-system class name and library ID (for `BinaryType::Class`).
    Class(ClassTypeInfo),
    /// No additional metadata present.
    None,
}

/// MS-NRBF `ClassTypeInfo` structure (section 2.1.1.8).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ClassTypeInfo {
    pub type_name: String,
    pub library_id: i32,
}

/// A class member or array element value.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ObjectValue {
    /// Inline primitive value (for `BinaryType::Primitive`).
    Primitive(PrimitiveValue),
    /// Nested record (object reference, string, null, nested class, array, etc.).
    Record(Box<Record>),
}

/// Decoded MS-NRBF primitive values (section 2.1.1 / 2.1.2.3).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PrimitiveValue {
    Boolean(bool),
    Byte(u8),
    Char(char),
    /// Decimal value stored as its MS-NRBF string representation (section 2.1.1.7).
    Decimal(String),
    Double(f64),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    SByte(i8),
    Single(f32),
    /// Duration in 100-nanosecond ticks (section 2.1.1.4).
    TimeSpan(i64),
    /// Raw 64-bit .NET `DateTime` representation (62-bit ticks + 2-bit kind, section 2.1.1.5).
    DateTime(u64),
    UInt16(u16),
    UInt32(u32),
    UInt64(u64),
    String(String),
    Null,
}

impl PrimitiveValue {
    /// Returns the matching [`PrimitiveType`] discriminant for this value.
    pub const fn primitive_type(&self) -> PrimitiveType {
        match self {
            Self::Boolean(_) => PrimitiveType::Boolean,
            Self::Byte(_) => PrimitiveType::Byte,
            Self::Char(_) => PrimitiveType::Char,
            Self::Decimal(_) => PrimitiveType::Decimal,
            Self::Double(_) => PrimitiveType::Double,
            Self::Int16(_) => PrimitiveType::Int16,
            Self::Int32(_) => PrimitiveType::Int32,
            Self::Int64(_) => PrimitiveType::Int64,
            Self::SByte(_) => PrimitiveType::SByte,
            Self::Single(_) => PrimitiveType::Single,
            Self::TimeSpan(_) => PrimitiveType::TimeSpan,
            Self::DateTime(_) => PrimitiveType::DateTime,
            Self::UInt16(_) => PrimitiveType::UInt16,
            Self::UInt32(_) => PrimitiveType::UInt32,
            Self::UInt64(_) => PrimitiveType::UInt64,
            Self::String(_) => PrimitiveType::String,
            Self::Null => PrimitiveType::Null,
        }
    }
}

/// MS-NRBF `ValueWithCode` structure (section 2.2.2.1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ValueWithCode {
    pub primitive_type_enum: PrimitiveType,
    pub value: PrimitiveValue,
}

/// MS-NRBF `ClassWithMembersAndTypes` record (section 2.3.2.1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ClassWithMembersAndTypes {
    pub class_info: ClassInfo,
    pub member_type_info: MemberTypeInfo,
    pub library_id: i32,
    pub member_values: Vec<ObjectValue>,
}

/// MS-NRBF `SystemClassWithMembersAndTypes` record (section 2.3.2.3).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SystemClassWithMembersAndTypes {
    pub class_info: ClassInfo,
    pub member_type_info: MemberTypeInfo,
    pub member_values: Vec<ObjectValue>,
}

/// MS-NRBF `ClassWithMembers` record (section 2.3.2.2).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ClassWithMembers {
    pub class_info: ClassInfo,
    pub library_id: i32,
    pub member_values: Vec<ObjectValue>,
}

/// MS-NRBF `SystemClassWithMembers` record (section 2.3.2.4).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct SystemClassWithMembers {
    pub class_info: ClassInfo,
    pub member_values: Vec<ObjectValue>,
}

/// MS-NRBF `ClassWithId` record (section 2.3.2.5).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ClassWithId {
    pub object_id: i32,
    pub metadata_id: i32,
    pub member_values: Vec<ObjectValue>,
}

/// MS-NRBF `BinaryArray` record (section 2.4.3.1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BinaryArray {
    pub object_id: i32,
    pub binary_array_type: BinaryArrayType,
    pub lengths: Vec<i32>,
    pub lower_bounds: Option<Vec<i32>>,
    pub type_enum: BinaryType,
    pub additional_type_info: AdditionalTypeInfo,
    pub element_values: Vec<ObjectValue>,
}

/// MS-NRBF `ArraySingleObject` record (section 2.4.3.2).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ArraySingleObject {
    pub object_id: i32,
    pub length: i32,
    pub element_values: Vec<ObjectValue>,
}

/// Packed homogeneous primitive array backing [`ArraySinglePrimitive`].
///
/// Storing a typed `Vec<T>` per discriminant guarantees element homogeneity at
/// compile time, avoids per-element enum padding overhead, and enables bulk I/O.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum PrimitiveArray {
    Boolean(Vec<bool>),
    Byte(Vec<u8>),
    Char(Vec<char>),
    Decimal(Vec<String>),
    Double(Vec<f64>),
    Int16(Vec<i16>),
    Int32(Vec<i32>),
    Int64(Vec<i64>),
    SByte(Vec<i8>),
    Single(Vec<f32>),
    TimeSpan(Vec<i64>),
    DateTime(Vec<u64>),
    UInt16(Vec<u16>),
    UInt32(Vec<u32>),
    UInt64(Vec<u64>),
    String(Vec<String>),
    Null(usize),
}

impl PrimitiveArray {
    /// Returns the matching [`PrimitiveType`] tag for this array.
    pub const fn primitive_type(&self) -> PrimitiveType {
        match self {
            Self::Boolean(_) => PrimitiveType::Boolean,
            Self::Byte(_) => PrimitiveType::Byte,
            Self::Char(_) => PrimitiveType::Char,
            Self::Decimal(_) => PrimitiveType::Decimal,
            Self::Double(_) => PrimitiveType::Double,
            Self::Int16(_) => PrimitiveType::Int16,
            Self::Int32(_) => PrimitiveType::Int32,
            Self::Int64(_) => PrimitiveType::Int64,
            Self::SByte(_) => PrimitiveType::SByte,
            Self::Single(_) => PrimitiveType::Single,
            Self::TimeSpan(_) => PrimitiveType::TimeSpan,
            Self::DateTime(_) => PrimitiveType::DateTime,
            Self::UInt16(_) => PrimitiveType::UInt16,
            Self::UInt32(_) => PrimitiveType::UInt32,
            Self::UInt64(_) => PrimitiveType::UInt64,
            Self::String(_) => PrimitiveType::String,
            Self::Null(_) => PrimitiveType::Null,
        }
    }

    /// Returns the number of elements in this array.
    pub fn len(&self) -> usize {
        match self {
            Self::Boolean(v) => v.len(),
            Self::Byte(v) => v.len(),
            Self::Char(v) => v.len(),
            Self::Decimal(v) => v.len(),
            Self::Double(v) => v.len(),
            Self::Int16(v) => v.len(),
            Self::Int32(v) => v.len(),
            Self::Int64(v) => v.len(),
            Self::SByte(v) => v.len(),
            Self::Single(v) => v.len(),
            Self::TimeSpan(v) => v.len(),
            Self::DateTime(v) => v.len(),
            Self::UInt16(v) => v.len(),
            Self::UInt32(v) => v.len(),
            Self::UInt64(v) => v.len(),
            Self::String(v) => v.len(),
            Self::Null(n) => *n,
        }
    }

    /// Returns `true` if this array contains no elements.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// MS-NRBF `ArraySinglePrimitive` record (section 2.4.3.3).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ArraySinglePrimitive {
    pub object_id: i32,
    pub values: PrimitiveArray,
}

/// MS-NRBF `ArraySingleString` record (section 2.4.3.4).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ArraySingleString {
    pub object_id: i32,
    pub length: i32,
    pub element_values: Vec<ObjectValue>,
}

/// MS-NRBF `ObjectNullMultiple` record (section 2.5.5).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ObjectNullMultiple {
    pub null_count: i32,
}

/// MS-NRBF `ObjectNullMultiple256` record (section 2.5.6).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ObjectNullMultiple256 {
    pub null_count: u8,
}

/// MS-NRBF `BinaryMethodCall` record (section 2.2.3.1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BinaryMethodCall {
    pub message_flags: MessageFlags,
    pub method_name: String,
    pub type_name: String,
    pub call_context: Option<String>,
    pub args: Option<Vec<ValueWithCode>>,
}

/// MS-NRBF `BinaryMethodReturn` record (section 2.2.3.3).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct BinaryMethodReturn {
    pub message_flags: MessageFlags,
    pub return_value: Option<ValueWithCode>,
    pub call_context: Option<String>,
    pub args: Option<Vec<ValueWithCode>>,
}

/// A decoded MS-NRBF stream record.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Record {
    SerializationHeader(SerializationHeader),
    BinaryLibrary(BinaryLibrary),
    ClassWithMembersAndTypes(ClassWithMembersAndTypes),
    SystemClassWithMembersAndTypes(SystemClassWithMembersAndTypes),
    SystemClassWithMembers(SystemClassWithMembers),
    ClassWithMembers(ClassWithMembers),
    ClassWithId(ClassWithId),
    BinaryObjectString {
        object_id: i32,
        value: String,
    },
    BinaryArray(BinaryArray),
    ArraySingleObject(ArraySingleObject),
    ArraySinglePrimitive(ArraySinglePrimitive),
    ArraySingleString(ArraySingleString),
    MemberPrimitiveTyped {
        primitive_type_enum: PrimitiveType,
        value: PrimitiveValue,
    },
    MemberReference {
        id_ref: i32,
    },
    ObjectNull,
    ObjectNullMultiple(ObjectNullMultiple),
    ObjectNullMultiple256(ObjectNullMultiple256),
    BinaryMethodCall(BinaryMethodCall),
    BinaryMethodReturn(BinaryMethodReturn),
    MessageEnd,
}

impl Record {
    /// Returns the wire [`RecordType`] tag corresponding to this record.
    pub const fn record_type(&self) -> RecordType {
        match self {
            Self::SerializationHeader(_) => RecordType::SerializedStreamHeader,
            Self::BinaryLibrary(_) => RecordType::BinaryLibrary,
            Self::ClassWithMembersAndTypes(_) => RecordType::ClassWithMembersAndTypes,
            Self::SystemClassWithMembersAndTypes(_) => RecordType::SystemClassWithMembersAndTypes,
            Self::SystemClassWithMembers(_) => RecordType::SystemClassWithMembers,
            Self::ClassWithMembers(_) => RecordType::ClassWithMembers,
            Self::ClassWithId(_) => RecordType::ClassWithId,
            Self::BinaryObjectString { .. } => RecordType::BinaryObjectString,
            Self::BinaryArray(_) => RecordType::BinaryArray,
            Self::ArraySingleObject(_) => RecordType::ArraySingleObject,
            Self::ArraySinglePrimitive(_) => RecordType::ArraySinglePrimitive,
            Self::ArraySingleString(_) => RecordType::ArraySingleString,
            Self::MemberPrimitiveTyped { .. } => RecordType::MemberPrimitiveTyped,
            Self::MemberReference { .. } => RecordType::MemberReference,
            Self::ObjectNull => RecordType::ObjectNull,
            Self::ObjectNullMultiple(_) => RecordType::ObjectNullMultiple,
            Self::ObjectNullMultiple256(_) => RecordType::ObjectNullMultiple256,
            Self::BinaryMethodCall(_) => RecordType::BinaryMethodCall,
            Self::BinaryMethodReturn(_) => RecordType::BinaryMethodReturn,
            Self::MessageEnd => RecordType::MessageEnd,
        }
    }
}
