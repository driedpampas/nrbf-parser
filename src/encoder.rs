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

//! Binary encoder for MS-NRBF streams.

use crate::error::{Error, Result};
use crate::records::*;
use std::io::Write;

const BULK_BUF_BYTES: usize = 8 * 1024;

/// Streaming encoder for MS-NRBF binary payloads.
pub struct Encoder<W: Write> {
    writer: W,
}

impl<W: Write> Encoder<W> {
    /// Creates a new encoder wrapping `writer`.
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    /// Flushes the underlying writer.
    pub fn flush(&mut self) -> Result<()> {
        self.writer.flush()?;
        Ok(())
    }

    /// Consumes the encoder and returns the underlying writer.
    pub fn into_inner(self) -> W {
        self.writer
    }

    /// Encodes a single record and writes it to the stream.
    pub fn encode(&mut self, record: &Record) -> Result<()> {
        self.write_u8(record.record_type() as u8)?;

        match record {
            Record::SerializationHeader(rec) => self.write_serialization_header(rec),
            Record::BinaryLibrary(rec) => self.write_binary_library(rec),
            Record::ClassWithMembersAndTypes(rec) => self.write_class_with_members_and_types(rec),
            Record::SystemClassWithMembersAndTypes(rec) => {
                self.write_system_class_with_members_and_types(rec)
            }
            Record::SystemClassWithMembers(rec) => self.write_system_class_with_members(rec),
            Record::ClassWithMembers(rec) => self.write_class_with_members(rec),
            Record::ClassWithId(rec) => self.write_class_with_id(rec),
            Record::BinaryObjectString { object_id, value } => {
                self.write_i32(*object_id)?;
                self.write_length_prefixed_string(value)
            }
            Record::BinaryArray(rec) => self.write_binary_array(rec),
            Record::ArraySingleObject(rec) => self.write_array_single_object(rec),
            Record::ArraySinglePrimitive(rec) => self.write_array_single_primitive(rec),
            Record::ArraySingleString(rec) => self.write_array_single_string(rec),
            Record::MemberPrimitiveTyped {
                primitive_type_enum,
                value,
            } => {
                check_primitive_type(*primitive_type_enum, value)?;
                self.write_u8(*primitive_type_enum as u8)?;
                self.write_primitive_value(value)
            }
            Record::MemberReference { id_ref } => self.write_i32(*id_ref),
            Record::ObjectNull | Record::MessageEnd => Ok(()),
            Record::ObjectNullMultiple(rec) => self.write_i32(rec.null_count),
            Record::ObjectNullMultiple256(rec) => self.write_u8(rec.null_count),
            Record::BinaryMethodCall(rec) => self.write_binary_method_call(rec),
            Record::BinaryMethodReturn(rec) => self.write_binary_method_return(rec),
        }
    }

    /// Encodes every record in `records` sequentially.
    pub fn encode_all<'a>(&mut self, records: impl IntoIterator<Item = &'a Record>) -> Result<()> {
        for record in records {
            self.encode(record)?;
        }
        Ok(())
    }

    // --- Primitive & length helpers ---

    #[inline]
    fn write_u8(&mut self, val: u8) -> Result<()> {
        self.writer.write_all(&[val])?;
        Ok(())
    }

    #[inline]
    fn write_i16(&mut self, val: i16) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_u16(&mut self, val: u16) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_i32(&mut self, val: i32) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_u32(&mut self, val: u32) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_i64(&mut self, val: i64) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_u64(&mut self, val: u64) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_f32(&mut self, val: f32) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_f64(&mut self, val: f64) -> Result<()> {
        self.writer.write_all(&val.to_le_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_utf8_char(&mut self, c: char) -> Result<()> {
        let mut buf = [0u8; 4];
        let encoded = c.encode_utf8(&mut buf);
        self.writer.write_all(encoded.as_bytes())?;
        Ok(())
    }

    #[inline]
    fn write_variable_length_int(&mut self, value: u32) -> Result<()> {
        if value < 0x80 {
            return self.write_u8(value as u8);
        }
        self.write_variable_length_int_multi(value)
    }

    #[cold]
    #[inline(never)]
    fn write_variable_length_int_multi(&mut self, mut value: u32) -> Result<()> {
        if value > i32::MAX as u32 {
            return Err(Error::InvalidLength {
                context: "7-bit variable-length integer",
                value: i64::from(value),
            });
        }
        let mut buf = [0u8; 5];
        let mut len = 0;
        loop {
            let mut byte = (value & 0x7F) as u8;
            value >>= 7;
            if value != 0 {
                byte |= 0x80;
                buf[len] = byte;
                len += 1;
            } else {
                buf[len] = byte;
                len += 1;
                self.writer.write_all(&buf[..len])?;
                return Ok(());
            }
        }
    }

    #[inline]
    fn write_length_prefixed_string(&mut self, s: &str) -> Result<()> {
        let len = usize_to_i32(s.len(), "string byte length")? as u32;
        self.write_variable_length_int(len)?;
        self.writer.write_all(s.as_bytes())?;
        Ok(())
    }

    #[inline(never)]
    fn write_fixed_array<T: Copy, const N: usize>(
        &mut self,
        values: &[T],
        to_bytes: impl Fn(T) -> [u8; N],
    ) -> Result<()> {
        let mut buf = [0u8; BULK_BUF_BYTES];
        let max_per_chunk = BULK_BUF_BYTES / N;

        for chunk in values.chunks(max_per_chunk) {
            let byte_len = chunk.len() * N;
            let (dst_chunks, _) = buf[..byte_len].as_chunks_mut::<N>();
            for (dst, &val) in dst_chunks.iter_mut().zip(chunk) {
                *dst = to_bytes(val);
            }
            self.writer.write_all(&buf[..byte_len])?;
        }
        Ok(())
    }

    // --- Record encoders ---

    fn write_serialization_header(&mut self, rec: &SerializationHeader) -> Result<()> {
        self.write_i32(rec.root_id)?;
        self.write_i32(rec.header_id)?;
        self.write_i32(rec.major_version)?;
        self.write_i32(rec.minor_version)
    }

    fn write_binary_library(&mut self, rec: &BinaryLibrary) -> Result<()> {
        self.write_i32(rec.library_id)?;
        self.write_length_prefixed_string(&rec.library_name)
    }

    fn write_class_info(&mut self, info: &ClassInfo) -> Result<()> {
        let member_count = usize_to_i32(info.member_names.len(), "class member count")?;
        self.write_i32(info.object_id)?;
        self.write_length_prefixed_string(&info.name)?;
        self.write_i32(member_count)?;
        for name in &info.member_names {
            self.write_length_prefixed_string(name)?;
        }
        Ok(())
    }

    fn write_additional_type_info(&mut self, info: &AdditionalTypeInfo) -> Result<()> {
        match info {
            AdditionalTypeInfo::Primitive(pt) => self.write_u8(*pt as u8),
            AdditionalTypeInfo::SystemClass(s) => self.write_length_prefixed_string(s),
            AdditionalTypeInfo::Class(c) => {
                self.write_length_prefixed_string(&c.type_name)?;
                self.write_i32(c.library_id)
            }
            AdditionalTypeInfo::None => Ok(()),
        }
    }

    fn write_member_type_info(&mut self, info: &MemberTypeInfo) -> Result<()> {
        if info.binary_type_enums.len() != info.additional_infos.len() {
            return Err(Error::LengthMismatch {
                context: "MemberTypeInfo additional_infos",
                expected: info.binary_type_enums.len(),
                actual: info.additional_infos.len(),
            });
        }
        for &bt in &info.binary_type_enums {
            self.write_u8(bt as u8)?;
        }
        for add in &info.additional_infos {
            self.write_additional_type_info(add)?;
        }
        Ok(())
    }

    fn write_class_with_members_and_types(&mut self, rec: &ClassWithMembersAndTypes) -> Result<()> {
        validate_member_counts(
            rec.class_info.member_names.len(),
            rec.member_values.len(),
            Some(rec.member_type_info.binary_type_enums.len()),
        )?;
        self.write_class_info(&rec.class_info)?;
        self.write_member_type_info(&rec.member_type_info)?;
        self.write_i32(rec.library_id)?;
        self.write_object_values(&rec.member_values)
    }

    fn write_system_class_with_members_and_types(
        &mut self,
        rec: &SystemClassWithMembersAndTypes,
    ) -> Result<()> {
        validate_member_counts(
            rec.class_info.member_names.len(),
            rec.member_values.len(),
            Some(rec.member_type_info.binary_type_enums.len()),
        )?;
        self.write_class_info(&rec.class_info)?;
        self.write_member_type_info(&rec.member_type_info)?;
        self.write_object_values(&rec.member_values)
    }

    fn write_system_class_with_members(&mut self, rec: &SystemClassWithMembers) -> Result<()> {
        validate_member_counts(
            rec.class_info.member_names.len(),
            rec.member_values.len(),
            None,
        )?;
        self.write_class_info(&rec.class_info)?;
        self.write_object_values(&rec.member_values)
    }

    fn write_class_with_members(&mut self, rec: &ClassWithMembers) -> Result<()> {
        validate_member_counts(
            rec.class_info.member_names.len(),
            rec.member_values.len(),
            None,
        )?;
        self.write_class_info(&rec.class_info)?;
        self.write_i32(rec.library_id)?;
        self.write_object_values(&rec.member_values)
    }

    fn write_class_with_id(&mut self, rec: &ClassWithId) -> Result<()> {
        self.write_i32(rec.object_id)?;
        self.write_i32(rec.metadata_id)?;
        self.write_object_values(&rec.member_values)
    }

    fn write_binary_array(&mut self, rec: &BinaryArray) -> Result<()> {
        if rec.lengths.is_empty() {
            return Err(Error::InvalidLength {
                context: "binary array rank",
                value: 0,
            });
        }
        let rank = usize_to_i32(rec.lengths.len(), "binary array rank")?;

        if rec.binary_array_type.has_lower_bounds() {
            match &rec.lower_bounds {
                Some(bounds) if bounds.len() == rec.lengths.len() => {}
                Some(bounds) => {
                    return Err(Error::LengthMismatch {
                        context: "BinaryArray lower_bounds",
                        expected: rec.lengths.len(),
                        actual: bounds.len(),
                    });
                }
                None => {
                    return Err(Error::LengthMismatch {
                        context: "BinaryArray lower_bounds",
                        expected: rec.lengths.len(),
                        actual: 0,
                    });
                }
            }
        } else if let Some(bounds) = &rec.lower_bounds {
            return Err(Error::LengthMismatch {
                context: "BinaryArray lower_bounds",
                expected: 0,
                actual: bounds.len(),
            });
        }

        self.write_i32(rec.object_id)?;
        self.write_u8(rec.binary_array_type as u8)?;
        self.write_i32(rank)?;
        for &len in &rec.lengths {
            self.write_i32(len)?;
        }
        if let Some(bounds) = &rec.lower_bounds {
            for &bound in bounds {
                self.write_i32(bound)?;
            }
        }
        self.write_u8(rec.type_enum as u8)?;
        self.write_additional_type_info(&rec.additional_type_info)?;
        self.write_object_values(&rec.element_values)
    }

    fn write_array_single_object(&mut self, rec: &ArraySingleObject) -> Result<()> {
        self.write_i32(rec.object_id)?;
        self.write_i32(rec.length)?;
        self.write_object_values(&rec.element_values)
    }

    fn write_array_single_primitive(&mut self, rec: &ArraySinglePrimitive) -> Result<()> {
        let length = usize_to_i32(rec.values.len(), "ArraySinglePrimitive length")?;
        self.write_i32(rec.object_id)?;
        self.write_i32(length)?;
        self.write_u8(rec.values.primitive_type() as u8)?;

        match &rec.values {
            PrimitiveArray::Boolean(v) => self.write_fixed_array(v, |b| [u8::from(b)]),
            PrimitiveArray::Byte(v) => {
                self.writer.write_all(v)?;
                Ok(())
            }
            PrimitiveArray::SByte(v) => self.write_fixed_array(v, |b| [b as u8]),
            PrimitiveArray::Int16(v) => self.write_fixed_array(v, i16::to_le_bytes),
            PrimitiveArray::UInt16(v) => self.write_fixed_array(v, u16::to_le_bytes),
            PrimitiveArray::Int32(v) => self.write_fixed_array(v, i32::to_le_bytes),
            PrimitiveArray::UInt32(v) => self.write_fixed_array(v, u32::to_le_bytes),
            PrimitiveArray::Single(v) => self.write_fixed_array(v, f32::to_le_bytes),
            PrimitiveArray::Int64(v) => self.write_fixed_array(v, i64::to_le_bytes),
            PrimitiveArray::UInt64(v) => self.write_fixed_array(v, u64::to_le_bytes),
            PrimitiveArray::Double(v) => self.write_fixed_array(v, f64::to_le_bytes),
            PrimitiveArray::TimeSpan(v) => self.write_fixed_array(v, i64::to_le_bytes),
            PrimitiveArray::DateTime(v) => self.write_fixed_array(v, u64::to_le_bytes),
            PrimitiveArray::Char(v) => {
                for &c in v {
                    self.write_utf8_char(c)?;
                }
                Ok(())
            }
            PrimitiveArray::Decimal(v) | PrimitiveArray::String(v) => {
                for s in v {
                    self.write_length_prefixed_string(s)?;
                }
                Ok(())
            }
            PrimitiveArray::Null(_) => Ok(()),
        }
    }

    fn write_array_single_string(&mut self, rec: &ArraySingleString) -> Result<()> {
        self.write_i32(rec.object_id)?;
        self.write_i32(rec.length)?;
        self.write_object_values(&rec.element_values)
    }

    fn write_binary_method_call(&mut self, rec: &BinaryMethodCall) -> Result<()> {
        if rec.message_flags.contains(MessageFlags::CONTEXT_INLINE) != rec.call_context.is_some() {
            return Err(Error::InconsistentMessageFlags(
                "CONTEXT_INLINE does not match call_context presence",
            ));
        }
        if rec.message_flags.contains(MessageFlags::ARGS_INLINE) != rec.args.is_some() {
            return Err(Error::InconsistentMessageFlags(
                "ARGS_INLINE does not match args presence",
            ));
        }

        self.write_u32(rec.message_flags.bits())?;
        self.write_string_value_with_code(&rec.method_name)?;
        self.write_string_value_with_code(&rec.type_name)?;
        if let Some(ctx) = &rec.call_context {
            self.write_string_value_with_code(ctx)?;
        }
        if let Some(args) = &rec.args {
            self.write_array_of_value_with_code(args)?;
        }
        Ok(())
    }

    fn write_binary_method_return(&mut self, rec: &BinaryMethodReturn) -> Result<()> {
        if rec
            .message_flags
            .contains(MessageFlags::RETURN_VALUE_INLINE)
            != rec.return_value.is_some()
        {
            return Err(Error::InconsistentMessageFlags(
                "RETURN_VALUE_INLINE does not match return_value presence",
            ));
        }
        if rec.message_flags.contains(MessageFlags::CONTEXT_INLINE) != rec.call_context.is_some() {
            return Err(Error::InconsistentMessageFlags(
                "CONTEXT_INLINE does not match call_context presence",
            ));
        }
        if rec.message_flags.contains(MessageFlags::ARGS_INLINE) != rec.args.is_some() {
            return Err(Error::InconsistentMessageFlags(
                "ARGS_INLINE does not match args presence",
            ));
        }

        self.write_u32(rec.message_flags.bits())?;
        if let Some(ret) = &rec.return_value {
            self.write_value_with_code(ret)?;
        }
        if let Some(ctx) = &rec.call_context {
            self.write_string_value_with_code(ctx)?;
        }
        if let Some(args) = &rec.args {
            self.write_array_of_value_with_code(args)?;
        }
        Ok(())
    }

    fn write_value_with_code(&mut self, vwc: &ValueWithCode) -> Result<()> {
        check_primitive_type(vwc.primitive_type_enum, &vwc.value)?;
        self.write_u8(vwc.primitive_type_enum as u8)?;
        self.write_primitive_value(&vwc.value)
    }

    fn write_string_value_with_code(&mut self, s: &str) -> Result<()> {
        self.write_u8(PrimitiveType::String as u8)?;
        self.write_length_prefixed_string(s)
    }

    fn write_array_of_value_with_code(&mut self, values: &[ValueWithCode]) -> Result<()> {
        let len = usize_to_i32(values.len(), "ArrayOfValueWithCode length")?;
        self.write_i32(len)?;
        for vwc in values {
            self.write_value_with_code(vwc)?;
        }
        Ok(())
    }

    // --- Value encoders ---

    #[inline]
    fn write_primitive_value(&mut self, val: &PrimitiveValue) -> Result<()> {
        match val {
            PrimitiveValue::Boolean(b) => self.write_u8(u8::from(*b)),
            PrimitiveValue::Byte(b) => self.write_u8(*b),
            PrimitiveValue::Char(c) => self.write_utf8_char(*c),
            PrimitiveValue::Decimal(s) => self.write_length_prefixed_string(s),
            PrimitiveValue::Double(v) => self.write_f64(*v),
            PrimitiveValue::Int16(v) => self.write_i16(*v),
            PrimitiveValue::Int32(v) => self.write_i32(*v),
            PrimitiveValue::Int64(v) => self.write_i64(*v),
            PrimitiveValue::SByte(v) => self.write_u8(*v as u8),
            PrimitiveValue::Single(v) => self.write_f32(*v),
            PrimitiveValue::TimeSpan(v) => self.write_i64(*v),
            PrimitiveValue::DateTime(v) => self.write_u64(*v),
            PrimitiveValue::UInt16(v) => self.write_u16(*v),
            PrimitiveValue::UInt32(v) => self.write_u32(*v),
            PrimitiveValue::UInt64(v) => self.write_u64(*v),
            PrimitiveValue::String(s) => self.write_length_prefixed_string(s),
            PrimitiveValue::Null => Ok(()),
        }
    }

    fn write_object_values(&mut self, values: &[ObjectValue]) -> Result<()> {
        for val in values {
            self.write_object_value(val)?;
        }
        Ok(())
    }

    fn write_object_value(&mut self, val: &ObjectValue) -> Result<()> {
        match val {
            ObjectValue::Primitive(p) => self.write_primitive_value(p),
            ObjectValue::Record(r) => self.encode(r),
        }
    }
}

fn check_primitive_type(expected: PrimitiveType, value: &PrimitiveValue) -> Result<()> {
    let actual = value.primitive_type();
    if actual != expected {
        return Err(Error::PrimitiveTypeMismatch { expected, actual });
    }
    Ok(())
}

#[inline]
fn usize_to_i32(len: usize, context: &'static str) -> Result<i32> {
    i32::try_from(len).map_err(|_| Error::InvalidLength {
        context,
        value: i64::try_from(len).unwrap_or(i64::MAX),
    })
}

fn validate_member_counts(
    names_len: usize,
    values_len: usize,
    types_len: Option<usize>,
) -> Result<()> {
    if values_len != names_len {
        return Err(Error::LengthMismatch {
            context: "class member_values",
            expected: names_len,
            actual: values_len,
        });
    }
    if let Some(tlen) = types_len
        && tlen != names_len
    {
        return Err(Error::LengthMismatch {
            context: "class member_type_info",
            expected: names_len,
            actual: tlen,
        });
    }
    Ok(())
}
