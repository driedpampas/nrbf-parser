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

//! Binary decoder for MS-NRBF streams.

use crate::error::{Error, Result};
use crate::records::*;
use std::collections::HashMap;
use std::io::{self, Read};
use std::sync::Arc;

/// Default maximum nesting depth for recursive records.
pub const DEFAULT_MAX_DEPTH: usize = 128;

const MAX_PREALLOC_ELEMENTS: usize = 4_096;
const MAX_PREALLOC_BYTES: usize = 64 * 1024;
const BULK_BUF_BYTES: usize = 8 * 1024;

#[derive(Clone, Copy)]
enum MemberKind {
    Primitive(PrimitiveType),
    Record,
}

#[derive(Clone)]
enum ClassMetadata {
    Typed(Arc<[MemberKind]>),
    Untyped(usize),
}

/// Streaming decoder for MS-NRBF binary payloads.
pub struct Decoder<R: Read> {
    reader: R,
    metadata_registry: HashMap<i32, ClassMetadata>,
    library_registry: HashMap<i32, String>,
    offset: usize,
    depth: usize,
    max_depth: usize,
}

impl<R: Read> Decoder<R> {
    /// Creates a new decoder wrapping `reader` with [`DEFAULT_MAX_DEPTH`].
    pub fn new(reader: R) -> Self {
        Self::with_max_depth(reader, DEFAULT_MAX_DEPTH)
    }

    /// Creates a new decoder with a custom maximum nesting depth.
    pub fn with_max_depth(reader: R, max_depth: usize) -> Self {
        Self {
            reader,
            metadata_registry: HashMap::new(),
            library_registry: HashMap::new(),
            offset: 0,
            depth: 0,
            max_depth,
        }
    }

    /// Returns the number of bytes consumed from the underlying reader so far.
    pub fn position(&self) -> usize {
        self.offset
    }

    /// Returns all `BinaryLibrary` records seen so far, keyed by `library_id`.
    pub fn libraries(&self) -> &HashMap<i32, String> {
        &self.library_registry
    }

    /// Consumes the decoder and returns the underlying reader.
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// Decodes the next record from the stream.
    ///
    /// Returns `Ok(None)` only when the reader reaches clean EOF at a record boundary.
    /// Any other I/O failure is propagated as `Err(Error::Io(_))`.
    pub fn decode_next(&mut self) -> Result<Option<Record>> {
        let mut tag = [0u8; 1];
        match self.reader.read_exact(&mut tag) {
            Ok(()) => self.offset += 1,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(Error::Io(e)),
        }

        let record_type = RecordType::try_from(tag[0])?;
        let record = match record_type {
            RecordType::SerializedStreamHeader => {
                Record::SerializationHeader(self.read_serialization_header()?)
            }
            RecordType::BinaryLibrary => {
                let lib = self.read_binary_library()?;
                self.library_registry
                    .insert(lib.library_id, lib.library_name.clone());
                Record::BinaryLibrary(lib)
            }
            RecordType::ClassWithMembersAndTypes => {
                Record::ClassWithMembersAndTypes(self.read_class_with_members_and_types()?)
            }
            RecordType::SystemClassWithMembersAndTypes => Record::SystemClassWithMembersAndTypes(
                self.read_system_class_with_members_and_types()?,
            ),
            RecordType::SystemClassWithMembers => {
                Record::SystemClassWithMembers(self.read_system_class_with_members()?)
            }
            RecordType::ClassWithMembers => {
                Record::ClassWithMembers(self.read_class_with_members()?)
            }
            RecordType::ClassWithId => Record::ClassWithId(self.read_class_with_id()?),
            RecordType::BinaryObjectString => Record::BinaryObjectString {
                object_id: self.read_i32()?,
                value: self.read_length_prefixed_string()?,
            },
            RecordType::BinaryArray => Record::BinaryArray(self.read_binary_array()?),
            RecordType::MemberPrimitiveTyped => {
                let primitive_type_enum = PrimitiveType::try_from(self.read_u8()?)?;
                let value = self.read_primitive_value(primitive_type_enum)?;
                Record::MemberPrimitiveTyped {
                    primitive_type_enum,
                    value,
                }
            }
            RecordType::MemberReference => Record::MemberReference {
                id_ref: self.read_i32()?,
            },
            RecordType::ObjectNull => Record::ObjectNull,
            RecordType::ObjectNullMultiple256 => {
                Record::ObjectNullMultiple256(ObjectNullMultiple256 {
                    null_count: self.read_u8()?,
                })
            }
            RecordType::ObjectNullMultiple => Record::ObjectNullMultiple(ObjectNullMultiple {
                null_count: self.read_i32()?,
            }),
            RecordType::ArraySinglePrimitive => {
                Record::ArraySinglePrimitive(self.read_array_single_primitive()?)
            }
            RecordType::ArraySingleObject => {
                Record::ArraySingleObject(self.read_array_single_object()?)
            }
            RecordType::ArraySingleString => {
                Record::ArraySingleString(self.read_array_single_string()?)
            }
            RecordType::BinaryMethodCall => {
                Record::BinaryMethodCall(self.read_binary_method_call()?)
            }
            RecordType::BinaryMethodReturn => {
                Record::BinaryMethodReturn(self.read_binary_method_return()?)
            }
            RecordType::MessageEnd => Record::MessageEnd,
        };

        Ok(Some(record))
    }

    /// Decodes records until [`Record::MessageEnd`] (inclusive) or clean EOF.
    pub fn decode_all(&mut self) -> Result<Vec<Record>> {
        let mut records = Vec::new();
        while let Some(record) = self.decode_next()? {
            let is_end = matches!(record, Record::MessageEnd);
            records.push(record);
            if is_end {
                break;
            }
        }
        Ok(records)
    }

    #[inline]
    fn decode_nested(&mut self, context: &'static str) -> Result<Record> {
        if self.depth >= self.max_depth {
            return Err(Error::MaxDepthExceeded(self.max_depth));
        }
        self.depth += 1;
        let result = self.decode_next();
        self.depth -= 1;
        result?.ok_or(Error::UnexpectedEof(context))
    }

    // --- Primitive & length helpers ---

    #[inline]
    fn read_exact_bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut buf = [0u8; N];
        self.reader.read_exact(&mut buf)?;
        self.offset += N;
        Ok(buf)
    }

    #[inline]
    fn read_u8(&mut self) -> Result<u8> {
        Ok(self.read_exact_bytes::<1>()?[0])
    }

    #[inline]
    fn read_i8(&mut self) -> Result<i8> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    fn read_i16(&mut self) -> Result<i16> {
        Ok(i16::from_le_bytes(self.read_exact_bytes::<2>()?))
    }

    #[inline]
    fn read_u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read_exact_bytes::<2>()?))
    }

    #[inline]
    fn read_i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.read_exact_bytes::<4>()?))
    }

    #[inline]
    fn read_u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read_exact_bytes::<4>()?))
    }

    #[inline]
    fn read_i64(&mut self) -> Result<i64> {
        Ok(i64::from_le_bytes(self.read_exact_bytes::<8>()?))
    }

    #[inline]
    fn read_u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.read_exact_bytes::<8>()?))
    }

    #[inline]
    fn read_f32(&mut self) -> Result<f32> {
        Ok(f32::from_le_bytes(self.read_exact_bytes::<4>()?))
    }

    #[inline]
    fn read_f64(&mut self) -> Result<f64> {
        Ok(f64::from_le_bytes(self.read_exact_bytes::<8>()?))
    }

    fn read_utf8_char(&mut self) -> Result<char> {
        let first = self.read_u8()?;
        let width = match first {
            0x00..=0x7F => return Ok(first as char),
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => return Err(Error::InvalidChar),
        };

        let mut buf = [0u8; 4];
        buf[0] = first;
        self.reader.read_exact(&mut buf[1..width])?;
        self.offset += width - 1;

        let s = std::str::from_utf8(&buf[..width]).map_err(|_| Error::InvalidChar)?;
        s.chars().next().ok_or(Error::InvalidChar)
    }

    #[inline]
    fn read_variable_length_int(&mut self) -> Result<u32> {
        let first = self.read_u8()?;
        if (first & 0x80) == 0 {
            return Ok(u32::from(first));
        }

        let mut value = u32::from(first & 0x7F);
        let mut shift = 7;
        loop {
            let byte = self.read_u8()?;
            if shift == 28 && ((byte & 0x80) != 0 || byte > 0x07) {
                return Err(Error::InvalidVarInt);
            }
            value |= u32::from(byte & 0x7F) << shift;
            if (byte & 0x80) == 0 {
                return Ok(value);
            }
            shift += 7;
        }
    }

    fn read_byte_vec(&mut self, len: usize, eof_msg: &'static str) -> Result<Vec<u8>> {
        if len == 0 {
            return Ok(Vec::new());
        }
        if len <= MAX_PREALLOC_BYTES {
            let mut buf = vec![0u8; len];
            self.reader.read_exact(&mut buf)?;
            self.offset += len;
            return Ok(buf);
        }

        // Bound initial capacity so malformed length prefixes cannot force huge upfront allocations.
        let mut buf = Vec::with_capacity(MAX_PREALLOC_BYTES);
        let read = self
            .reader
            .by_ref()
            .take(len as u64)
            .read_to_end(&mut buf)?;
        self.offset += read;
        if read != len {
            return Err(Error::Io(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                eof_msg,
            )));
        }
        Ok(buf)
    }

    #[inline]
    fn read_length_prefixed_string(&mut self) -> Result<String> {
        let len = self.read_variable_length_int()? as usize;
        if len == 0 {
            return Ok(String::new());
        }
        let buf = self.read_byte_vec(len, "truncated length-prefixed string")?;
        Ok(String::from_utf8(buf)?)
    }

    #[inline(never)]
    fn read_fixed_array<T, const N: usize>(
        &mut self,
        count: usize,
        convert: impl Fn([u8; N]) -> T,
    ) -> Result<Vec<T>> {
        let mut out = Vec::with_capacity(count.min(MAX_PREALLOC_ELEMENTS));
        let mut buf = [0u8; BULK_BUF_BYTES];
        let max_per_chunk = BULK_BUF_BYTES / N;
        let mut remaining = count;

        while remaining > 0 {
            let take = remaining.min(max_per_chunk);
            let byte_len = take * N;
            self.reader.read_exact(&mut buf[..byte_len])?;
            self.offset += byte_len;

            out.extend(
                buf[..byte_len]
                    .chunks_exact(N)
                    .map(|chunk| convert(chunk.try_into().unwrap())),
            );
            remaining -= take;
        }
        Ok(out)
    }

    // --- Record decoders ---

    fn read_serialization_header(&mut self) -> Result<SerializationHeader> {
        Ok(SerializationHeader {
            root_id: self.read_i32()?,
            header_id: self.read_i32()?,
            major_version: self.read_i32()?,
            minor_version: self.read_i32()?,
        })
    }

    fn read_binary_library(&mut self) -> Result<BinaryLibrary> {
        Ok(BinaryLibrary {
            library_id: self.read_i32()?,
            library_name: self.read_length_prefixed_string()?,
        })
    }

    fn read_class_info(&mut self) -> Result<ClassInfo> {
        let object_id = self.read_i32()?;
        let name = self.read_length_prefixed_string()?;
        let member_count = validate_non_negative(self.read_i32()?, "class member count")?;
        let mut member_names = Vec::with_capacity(member_count.min(MAX_PREALLOC_ELEMENTS));
        for _ in 0..member_count {
            member_names.push(self.read_length_prefixed_string()?);
        }
        Ok(ClassInfo {
            object_id,
            name,
            member_names,
        })
    }

    fn read_additional_type_info(&mut self, binary_type: BinaryType) -> Result<AdditionalTypeInfo> {
        match binary_type {
            BinaryType::Primitive | BinaryType::PrimitiveArray => Ok(
                AdditionalTypeInfo::Primitive(PrimitiveType::try_from(self.read_u8()?)?),
            ),
            BinaryType::SystemClass => Ok(AdditionalTypeInfo::SystemClass(
                self.read_length_prefixed_string()?,
            )),
            BinaryType::Class => Ok(AdditionalTypeInfo::Class(ClassTypeInfo {
                type_name: self.read_length_prefixed_string()?,
                library_id: self.read_i32()?,
            })),
            BinaryType::String
            | BinaryType::Object
            | BinaryType::ObjectArray
            | BinaryType::StringArray => Ok(AdditionalTypeInfo::None),
        }
    }

    fn read_member_type_info(&mut self, count: usize) -> Result<MemberTypeInfo> {
        let cap = count.min(MAX_PREALLOC_ELEMENTS);
        let mut binary_type_enums = Vec::with_capacity(cap);
        for _ in 0..count {
            binary_type_enums.push(BinaryType::try_from(self.read_u8()?)?);
        }

        let mut additional_infos = Vec::with_capacity(cap);
        for &bt in &binary_type_enums {
            additional_infos.push(self.read_additional_type_info(bt)?);
        }

        Ok(MemberTypeInfo {
            binary_type_enums,
            additional_infos,
        })
    }

    fn read_class_with_members_and_types(&mut self) -> Result<ClassWithMembersAndTypes> {
        let class_info = self.read_class_info()?;
        let member_count = class_info.member_names.len();
        let member_type_info = self.read_member_type_info(member_count)?;
        let library_id = self.read_i32()?;

        let kinds = compile_member_kinds(&member_type_info)?;
        self.metadata_registry.insert(
            class_info.object_id,
            ClassMetadata::Typed(Arc::clone(&kinds)),
        );

        let member_values = self.read_typed_member_values(&kinds)?;
        Ok(ClassWithMembersAndTypes {
            class_info,
            member_type_info,
            library_id,
            member_values,
        })
    }

    fn read_system_class_with_members_and_types(
        &mut self,
    ) -> Result<SystemClassWithMembersAndTypes> {
        let class_info = self.read_class_info()?;
        let member_count = class_info.member_names.len();
        let member_type_info = self.read_member_type_info(member_count)?;

        let kinds = compile_member_kinds(&member_type_info)?;
        self.metadata_registry.insert(
            class_info.object_id,
            ClassMetadata::Typed(Arc::clone(&kinds)),
        );

        let member_values = self.read_typed_member_values(&kinds)?;
        Ok(SystemClassWithMembersAndTypes {
            class_info,
            member_type_info,
            member_values,
        })
    }

    fn read_system_class_with_members(&mut self) -> Result<SystemClassWithMembers> {
        let class_info = self.read_class_info()?;
        let member_count = class_info.member_names.len();

        self.metadata_registry
            .insert(class_info.object_id, ClassMetadata::Untyped(member_count));

        let member_values = self.read_untyped_member_values(member_count)?;
        Ok(SystemClassWithMembers {
            class_info,
            member_values,
        })
    }

    fn read_class_with_members(&mut self) -> Result<ClassWithMembers> {
        let class_info = self.read_class_info()?;
        let member_count = class_info.member_names.len();
        let library_id = self.read_i32()?;

        self.metadata_registry
            .insert(class_info.object_id, ClassMetadata::Untyped(member_count));

        let member_values = self.read_untyped_member_values(member_count)?;
        Ok(ClassWithMembers {
            class_info,
            library_id,
            member_values,
        })
    }

    fn read_class_with_id(&mut self) -> Result<ClassWithId> {
        let object_id = self.read_i32()?;
        let metadata_id = self.read_i32()?;

        let meta = self
            .metadata_registry
            .get(&metadata_id)
            .ok_or(Error::UnknownMetadataId(metadata_id))?
            .clone();

        let member_values = match meta {
            ClassMetadata::Typed(kinds) => self.read_typed_member_values(&kinds)?,
            ClassMetadata::Untyped(count) => self.read_untyped_member_values(count)?,
        };

        Ok(ClassWithId {
            object_id,
            metadata_id,
            member_values,
        })
    }

    fn read_binary_array(&mut self) -> Result<BinaryArray> {
        let object_id = self.read_i32()?;
        let binary_array_type = BinaryArrayType::try_from(self.read_u8()?)?;
        let rank = validate_positive(self.read_i32()?, "binary array rank")?;

        let mut lengths = Vec::with_capacity(rank.min(MAX_PREALLOC_ELEMENTS));
        let mut total_elements: usize = 1;
        for _ in 0..rank {
            let dim = self.read_i32()?;
            let dim_usize = validate_non_negative(dim, "binary array dimension length")?;
            total_elements = total_elements
                .checked_mul(dim_usize)
                .ok_or(Error::InvalidLength {
                    context: "binary array total element count",
                    value: i64::from(dim),
                })?;
            lengths.push(dim);
        }

        let lower_bounds = if binary_array_type.has_lower_bounds() {
            let mut bounds = Vec::with_capacity(rank.min(MAX_PREALLOC_ELEMENTS));
            for _ in 0..rank {
                bounds.push(self.read_i32()?);
            }
            Some(bounds)
        } else {
            None
        };

        let type_enum = BinaryType::try_from(self.read_u8()?)?;
        let additional_type_info = self.read_additional_type_info(type_enum)?;
        let element_values =
            self.read_array_elements(total_elements, type_enum, &additional_type_info)?;

        Ok(BinaryArray {
            object_id,
            binary_array_type,
            lengths,
            lower_bounds,
            type_enum,
            additional_type_info,
            element_values,
        })
    }

    fn read_array_single_primitive(&mut self) -> Result<ArraySinglePrimitive> {
        let object_id = self.read_i32()?;
        let length = validate_non_negative(self.read_i32()?, "ArraySinglePrimitive length")?;
        let primitive_type = PrimitiveType::try_from(self.read_u8()?)?;

        let values = match primitive_type {
            PrimitiveType::Boolean => {
                PrimitiveArray::Boolean(self.read_fixed_array::<bool, 1>(length, |b| b[0] != 0)?)
            }
            PrimitiveType::Byte => {
                PrimitiveArray::Byte(self.read_byte_vec(length, "truncated byte array")?)
            }
            PrimitiveType::SByte => {
                PrimitiveArray::SByte(self.read_fixed_array::<i8, 1>(length, |b| b[0] as i8)?)
            }
            PrimitiveType::Int16 => {
                PrimitiveArray::Int16(self.read_fixed_array(length, i16::from_le_bytes)?)
            }
            PrimitiveType::UInt16 => {
                PrimitiveArray::UInt16(self.read_fixed_array(length, u16::from_le_bytes)?)
            }
            PrimitiveType::Int32 => {
                PrimitiveArray::Int32(self.read_fixed_array(length, i32::from_le_bytes)?)
            }
            PrimitiveType::UInt32 => {
                PrimitiveArray::UInt32(self.read_fixed_array(length, u32::from_le_bytes)?)
            }
            PrimitiveType::Single => {
                PrimitiveArray::Single(self.read_fixed_array(length, f32::from_le_bytes)?)
            }
            PrimitiveType::Int64 => {
                PrimitiveArray::Int64(self.read_fixed_array(length, i64::from_le_bytes)?)
            }
            PrimitiveType::UInt64 => {
                PrimitiveArray::UInt64(self.read_fixed_array(length, u64::from_le_bytes)?)
            }
            PrimitiveType::Double => {
                PrimitiveArray::Double(self.read_fixed_array(length, f64::from_le_bytes)?)
            }
            PrimitiveType::TimeSpan => {
                PrimitiveArray::TimeSpan(self.read_fixed_array(length, i64::from_le_bytes)?)
            }
            PrimitiveType::DateTime => {
                PrimitiveArray::DateTime(self.read_fixed_array(length, u64::from_le_bytes)?)
            }
            PrimitiveType::Char => {
                let mut out = Vec::with_capacity(length.min(MAX_PREALLOC_ELEMENTS));
                for _ in 0..length {
                    out.push(self.read_utf8_char()?);
                }
                PrimitiveArray::Char(out)
            }
            PrimitiveType::Decimal => {
                let mut out = Vec::with_capacity(length.min(MAX_PREALLOC_ELEMENTS));
                for _ in 0..length {
                    out.push(self.read_length_prefixed_string()?);
                }
                PrimitiveArray::Decimal(out)
            }
            PrimitiveType::String => {
                let mut out = Vec::with_capacity(length.min(MAX_PREALLOC_ELEMENTS));
                for _ in 0..length {
                    out.push(self.read_length_prefixed_string()?);
                }
                PrimitiveArray::String(out)
            }
            PrimitiveType::Null => PrimitiveArray::Null(length),
        };

        Ok(ArraySinglePrimitive { object_id, values })
    }

    fn read_array_single_object(&mut self) -> Result<ArraySingleObject> {
        let object_id = self.read_i32()?;
        let length = self.read_i32()?;
        let count = validate_non_negative(length, "ArraySingleObject length")?;
        let element_values =
            self.read_array_elements(count, BinaryType::Object, &AdditionalTypeInfo::None)?;
        Ok(ArraySingleObject {
            object_id,
            length,
            element_values,
        })
    }

    fn read_array_single_string(&mut self) -> Result<ArraySingleString> {
        let object_id = self.read_i32()?;
        let length = self.read_i32()?;
        let count = validate_non_negative(length, "ArraySingleString length")?;
        let element_values =
            self.read_array_elements(count, BinaryType::String, &AdditionalTypeInfo::None)?;
        Ok(ArraySingleString {
            object_id,
            length,
            element_values,
        })
    }

    fn read_binary_method_call(&mut self) -> Result<BinaryMethodCall> {
        let message_flags = MessageFlags::new(self.read_u32()?);
        let method_name = self.read_string_value_with_code()?;
        let type_name = self.read_string_value_with_code()?;
        let call_context = if message_flags.contains(MessageFlags::CONTEXT_INLINE) {
            Some(self.read_string_value_with_code()?)
        } else {
            None
        };
        let args = if message_flags.contains(MessageFlags::ARGS_INLINE) {
            Some(self.read_array_of_value_with_code()?)
        } else {
            None
        };

        Ok(BinaryMethodCall {
            message_flags,
            method_name,
            type_name,
            call_context,
            args,
        })
    }

    fn read_binary_method_return(&mut self) -> Result<BinaryMethodReturn> {
        let message_flags = MessageFlags::new(self.read_u32()?);
        let return_value = if message_flags.contains(MessageFlags::RETURN_VALUE_INLINE) {
            Some(self.read_value_with_code()?)
        } else {
            None
        };
        let call_context = if message_flags.contains(MessageFlags::CONTEXT_INLINE) {
            Some(self.read_string_value_with_code()?)
        } else {
            None
        };
        let args = if message_flags.contains(MessageFlags::ARGS_INLINE) {
            Some(self.read_array_of_value_with_code()?)
        } else {
            None
        };

        Ok(BinaryMethodReturn {
            message_flags,
            return_value,
            call_context,
            args,
        })
    }

    fn read_value_with_code(&mut self) -> Result<ValueWithCode> {
        let primitive_type_enum = PrimitiveType::try_from(self.read_u8()?)?;
        let value = self.read_primitive_value(primitive_type_enum)?;
        Ok(ValueWithCode {
            primitive_type_enum,
            value,
        })
    }

    fn read_string_value_with_code(&mut self) -> Result<String> {
        let primitive_type_enum = PrimitiveType::try_from(self.read_u8()?)?;
        if primitive_type_enum != PrimitiveType::String {
            return Err(Error::ExpectedStringPrimitive(primitive_type_enum));
        }
        self.read_length_prefixed_string()
    }

    fn read_array_of_value_with_code(&mut self) -> Result<Vec<ValueWithCode>> {
        let len = validate_non_negative(self.read_i32()?, "ArrayOfValueWithCode length")?;
        let mut values = Vec::with_capacity(len.min(MAX_PREALLOC_ELEMENTS));
        for _ in 0..len {
            values.push(self.read_value_with_code()?);
        }
        Ok(values)
    }

    // --- Value decoders ---

    #[inline]
    fn read_primitive_value(&mut self, pt: PrimitiveType) -> Result<PrimitiveValue> {
        match pt {
            PrimitiveType::Boolean => Ok(PrimitiveValue::Boolean(self.read_u8()? != 0)),
            PrimitiveType::Byte => Ok(PrimitiveValue::Byte(self.read_u8()?)),
            PrimitiveType::Char => Ok(PrimitiveValue::Char(self.read_utf8_char()?)),
            PrimitiveType::Decimal => {
                Ok(PrimitiveValue::Decimal(self.read_length_prefixed_string()?))
            }
            PrimitiveType::Double => Ok(PrimitiveValue::Double(self.read_f64()?)),
            PrimitiveType::Int16 => Ok(PrimitiveValue::Int16(self.read_i16()?)),
            PrimitiveType::Int32 => Ok(PrimitiveValue::Int32(self.read_i32()?)),
            PrimitiveType::Int64 => Ok(PrimitiveValue::Int64(self.read_i64()?)),
            PrimitiveType::SByte => Ok(PrimitiveValue::SByte(self.read_i8()?)),
            PrimitiveType::Single => Ok(PrimitiveValue::Single(self.read_f32()?)),
            PrimitiveType::TimeSpan => Ok(PrimitiveValue::TimeSpan(self.read_i64()?)),
            PrimitiveType::DateTime => Ok(PrimitiveValue::DateTime(self.read_u64()?)),
            PrimitiveType::UInt16 => Ok(PrimitiveValue::UInt16(self.read_u16()?)),
            PrimitiveType::UInt32 => Ok(PrimitiveValue::UInt32(self.read_u32()?)),
            PrimitiveType::UInt64 => Ok(PrimitiveValue::UInt64(self.read_u64()?)),
            PrimitiveType::String => {
                Ok(PrimitiveValue::String(self.read_length_prefixed_string()?))
            }
            PrimitiveType::Null => Ok(PrimitiveValue::Null),
        }
    }

    #[inline]
    fn read_object_value(
        &mut self,
        bt: BinaryType,
        add_info: &AdditionalTypeInfo,
    ) -> Result<ObjectValue> {
        match bt {
            BinaryType::Primitive => match add_info {
                AdditionalTypeInfo::Primitive(pt) => {
                    Ok(ObjectValue::Primitive(self.read_primitive_value(*pt)?))
                }
                _ => Err(Error::MissingPrimitiveTypeInfo),
            },
            _ => {
                let record = self.decode_nested("nested object value")?;
                Ok(ObjectValue::Record(Box::new(record)))
            }
        }
    }

    fn read_typed_member_values(&mut self, kinds: &[MemberKind]) -> Result<Vec<ObjectValue>> {
        let mut values = Vec::with_capacity(kinds.len().min(MAX_PREALLOC_ELEMENTS));
        for &kind in kinds {
            let value = match kind {
                MemberKind::Primitive(pt) => ObjectValue::Primitive(self.read_primitive_value(pt)?),
                MemberKind::Record => {
                    let record = self.decode_nested("class member value")?;
                    ObjectValue::Record(Box::new(record))
                }
            };
            values.push(value);
        }
        Ok(values)
    }

    fn read_untyped_member_values(&mut self, count: usize) -> Result<Vec<ObjectValue>> {
        let mut values = Vec::with_capacity(count.min(MAX_PREALLOC_ELEMENTS));
        for _ in 0..count {
            let record = self.decode_nested("untyped class member value")?;
            values.push(ObjectValue::Record(Box::new(record)));
        }
        Ok(values)
    }

    fn read_array_elements(
        &mut self,
        total_elements: usize,
        bt: BinaryType,
        add_info: &AdditionalTypeInfo,
    ) -> Result<Vec<ObjectValue>> {
        let mut values = Vec::with_capacity(total_elements.min(MAX_PREALLOC_ELEMENTS));
        let mut seen: usize = 0;

        while seen < total_elements {
            let val = self.read_object_value(bt, add_info)?;
            let advance = match &val {
                ObjectValue::Record(r) => match r.as_ref() {
                    Record::ObjectNullMultiple(n) => {
                        validate_positive(n.null_count, "ObjectNullMultiple null_count")?
                    }
                    Record::ObjectNullMultiple256(n) => validate_positive(
                        i32::from(n.null_count),
                        "ObjectNullMultiple256 null_count",
                    )?,
                    _ => 1,
                },
                ObjectValue::Primitive(_) => 1,
            };

            seen = seen.checked_add(advance).ok_or(Error::InvalidLength {
                context: "array element count",
                value: advance as i64,
            })?;
            if seen > total_elements {
                return Err(Error::InvalidLength {
                    context: "null run exceeds array length",
                    value: seen as i64,
                });
            }

            values.push(val);
        }

        Ok(values)
    }
}

fn compile_member_kinds(mti: &MemberTypeInfo) -> Result<Arc<[MemberKind]>> {
    let mut kinds = Vec::with_capacity(mti.binary_type_enums.len());
    for (&bt, add_info) in mti.binary_type_enums.iter().zip(&mti.additional_infos) {
        let kind = match bt {
            BinaryType::Primitive => match add_info {
                AdditionalTypeInfo::Primitive(pt) => MemberKind::Primitive(*pt),
                _ => return Err(Error::MissingPrimitiveTypeInfo),
            },
            _ => MemberKind::Record,
        };
        kinds.push(kind);
    }
    Ok(Arc::from(kinds))
}

#[inline]
fn validate_non_negative(value: i32, context: &'static str) -> Result<usize> {
    usize::try_from(value).map_err(|_| Error::InvalidLength {
        context,
        value: i64::from(value),
    })
}

#[inline]
fn validate_positive(value: i32, context: &'static str) -> Result<usize> {
    if value <= 0 {
        return Err(Error::InvalidLength {
            context,
            value: i64::from(value),
        });
    }
    Ok(value as usize)
}
