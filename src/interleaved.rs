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

//! Human-readable interleaved JSON representation of MS-NRBF records.
//!
//! Standard `serde` serialization mirrors the raw MS-NRBF layout where class
//! field names (`class_info.member_names`) and values (`member_values`) live in
//! separate parallel arrays. The interleaved representation pairs each class
//! field name directly with its value on the JSON object, while storing record
//! metadata under `$`-prefixed keys (`$record`, `$type`, `$id`, `$library_id`,
//! `$member_type_info`, `$values`).

use crate::error::{Error, Result};
use crate::records::*;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;

/// Converts a slice of MS-NRBF records into an interleaved JSON array.
pub fn to_interleaved(records: &[Record]) -> Value {
    Value::Array(records.iter().map(record_to_value).collect())
}

/// Converts an interleaved JSON array back into MS-NRBF records.
pub fn from_interleaved(value: &Value) -> Result<Vec<Record>> {
    let arr = value
        .as_array()
        .ok_or_else(|| Error::InvalidInterleaved("expected top-level JSON array".into()))?;

    let mut deserializer = InterleavedDeserializer::default();
    let mut records = Vec::with_capacity(arr.len());
    for item in arr {
        records.push(deserializer.value_to_record(item)?);
    }
    Ok(records)
}

// --- Serialization (Record -> interleaved JSON) ---

fn record_to_value(record: &Record) -> Value {
    match record {
        Record::SerializationHeader(h) => {
            let mut map = Map::with_capacity(5);
            map.insert(
                "$record".into(),
                Value::String("SerializationHeader".into()),
            );
            map.insert("root_id".into(), Value::from(h.root_id));
            map.insert("header_id".into(), Value::from(h.header_id));
            map.insert("major_version".into(), Value::from(h.major_version));
            map.insert("minor_version".into(), Value::from(h.minor_version));
            Value::Object(map)
        }
        Record::BinaryLibrary(l) => {
            let mut map = Map::with_capacity(3);
            map.insert("$record".into(), Value::String("BinaryLibrary".into()));
            map.insert("library_id".into(), Value::from(l.library_id));
            map.insert("library_name".into(), Value::String(l.library_name.clone()));
            Value::Object(map)
        }
        Record::ClassWithMembersAndTypes(c) => class_to_value(
            "ClassWithMembersAndTypes",
            &c.class_info,
            Some(c.library_id),
            Some(&c.member_type_info),
            &c.member_values,
        ),
        Record::SystemClassWithMembersAndTypes(c) => class_to_value(
            "SystemClassWithMembersAndTypes",
            &c.class_info,
            None,
            Some(&c.member_type_info),
            &c.member_values,
        ),
        Record::SystemClassWithMembers(c) => class_to_value(
            "SystemClassWithMembers",
            &c.class_info,
            None,
            None,
            &c.member_values,
        ),
        Record::ClassWithMembers(c) => class_to_value(
            "ClassWithMembers",
            &c.class_info,
            Some(c.library_id),
            None,
            &c.member_values,
        ),
        Record::ClassWithId(c) => {
            let mut map = Map::with_capacity(4);
            map.insert("$record".into(), Value::String("ClassWithId".into()));
            map.insert("object_id".into(), Value::from(c.object_id));
            map.insert("metadata_id".into(), Value::from(c.metadata_id));
            map.insert(
                "$values".into(),
                Value::Array(c.member_values.iter().map(object_value_to_json).collect()),
            );
            Value::Object(map)
        }
        Record::BinaryObjectString { object_id, value } => {
            let mut map = Map::with_capacity(3);
            map.insert("$record".into(), Value::String("BinaryObjectString".into()));
            map.insert("object_id".into(), Value::from(*object_id));
            map.insert("value".into(), Value::String(value.clone()));
            Value::Object(map)
        }
        Record::BinaryArray(a) => {
            let mut map = Map::with_capacity(8);
            map.insert("$record".into(), Value::String("BinaryArray".into()));
            map.insert("object_id".into(), Value::from(a.object_id));
            map.insert("binary_array_type".into(), json!(a.binary_array_type));
            map.insert("lengths".into(), json!(a.lengths));
            map.insert("lower_bounds".into(), json!(a.lower_bounds));
            map.insert("type_enum".into(), json!(a.type_enum));
            map.insert("additional_type_info".into(), json!(a.additional_type_info));
            map.insert(
                "$values".into(),
                Value::Array(a.element_values.iter().map(object_value_to_json).collect()),
            );
            Value::Object(map)
        }
        Record::ArraySingleObject(a) => {
            let mut map = Map::with_capacity(4);
            map.insert("$record".into(), Value::String("ArraySingleObject".into()));
            map.insert("object_id".into(), Value::from(a.object_id));
            map.insert("length".into(), Value::from(a.length));
            map.insert(
                "$values".into(),
                Value::Array(a.element_values.iter().map(object_value_to_json).collect()),
            );
            Value::Object(map)
        }
        Record::ArraySinglePrimitive(a) => {
            let mut map = Map::with_capacity(4);
            map.insert(
                "$record".into(),
                Value::String("ArraySinglePrimitive".into()),
            );
            map.insert("object_id".into(), Value::from(a.object_id));
            map.insert(
                "primitive_type_enum".into(),
                json!(a.values.primitive_type()),
            );
            map.insert("$values".into(), primitive_array_to_json(&a.values));
            Value::Object(map)
        }
        Record::ArraySingleString(a) => {
            let mut map = Map::with_capacity(4);
            map.insert("$record".into(), Value::String("ArraySingleString".into()));
            map.insert("object_id".into(), Value::from(a.object_id));
            map.insert("length".into(), Value::from(a.length));
            map.insert(
                "$values".into(),
                Value::Array(a.element_values.iter().map(object_value_to_json).collect()),
            );
            Value::Object(map)
        }
        Record::MemberPrimitiveTyped {
            primitive_type_enum,
            value,
        } => {
            let mut map = Map::with_capacity(3);
            map.insert(
                "$record".into(),
                Value::String("MemberPrimitiveTyped".into()),
            );
            map.insert("primitive_type_enum".into(), json!(primitive_type_enum));
            map.insert("value".into(), primitive_value_to_json(value));
            Value::Object(map)
        }
        Record::MemberReference { id_ref } => {
            let mut map = Map::with_capacity(2);
            map.insert("$record".into(), Value::String("MemberReference".into()));
            map.insert("id_ref".into(), Value::from(*id_ref));
            Value::Object(map)
        }
        Record::ObjectNull => {
            let mut map = Map::with_capacity(1);
            map.insert("$record".into(), Value::String("ObjectNull".into()));
            Value::Object(map)
        }
        Record::ObjectNullMultiple(n) => {
            let mut map = Map::with_capacity(2);
            map.insert("$record".into(), Value::String("ObjectNullMultiple".into()));
            map.insert("null_count".into(), Value::from(n.null_count));
            Value::Object(map)
        }
        Record::ObjectNullMultiple256(n) => {
            let mut map = Map::with_capacity(2);
            map.insert(
                "$record".into(),
                Value::String("ObjectNullMultiple256".into()),
            );
            map.insert("null_count".into(), Value::from(n.null_count));
            Value::Object(map)
        }
        Record::BinaryMethodCall(m) => json!({
            "$record": "BinaryMethodCall",
            "message_flags": m.message_flags.bits(),
            "method_name": m.method_name,
            "type_name": m.type_name,
            "call_context": m.call_context,
            "args": m.args.as_ref().map(|args| args.iter().map(value_with_code_to_json).collect::<Vec<_>>()),
        }),
        Record::BinaryMethodReturn(m) => json!({
            "$record": "BinaryMethodReturn",
            "message_flags": m.message_flags.bits(),
            "return_value": m.return_value.as_ref().map(value_with_code_to_json),
            "call_context": m.call_context,
            "args": m.args.as_ref().map(|args| args.iter().map(value_with_code_to_json).collect::<Vec<_>>()),
        }),
        Record::MessageEnd => {
            let mut map = Map::with_capacity(1);
            map.insert("$record".into(), Value::String("MessageEnd".into()));
            Value::Object(map)
        }
    }
}

fn class_to_value(
    record_name: &str,
    info: &ClassInfo,
    library_id: Option<i32>,
    member_type_info: Option<&MemberTypeInfo>,
    member_values: &[ObjectValue],
) -> Value {
    let extra = 3 + usize::from(library_id.is_some()) + usize::from(member_type_info.is_some());
    let mut map = Map::with_capacity(extra + info.member_names.len());
    map.insert("$record".into(), Value::String(record_name.into()));
    map.insert("$type".into(), Value::String(info.name.clone()));
    map.insert("$id".into(), Value::from(info.object_id));
    if let Some(lib_id) = library_id {
        map.insert("$library_id".into(), Value::from(lib_id));
    }
    if let Some(mti) = member_type_info {
        map.insert("$member_type_info".into(), json!(mti));
    }
    for (name, val) in info.member_names.iter().zip(member_values.iter()) {
        map.insert(name.clone(), object_value_to_json(val));
    }
    Value::Object(map)
}

fn value_with_code_to_json(vwc: &ValueWithCode) -> Value {
    let mut map = Map::with_capacity(2);
    map.insert("primitive_type_enum".into(), json!(vwc.primitive_type_enum));
    map.insert("value".into(), primitive_value_to_json(&vwc.value));
    Value::Object(map)
}

#[inline]
fn object_value_to_json(val: &ObjectValue) -> Value {
    match val {
        ObjectValue::Primitive(p) => primitive_value_to_json(p),
        ObjectValue::Record(r) => record_to_value(r),
    }
}

#[inline]
fn primitive_value_to_json(val: &PrimitiveValue) -> Value {
    match val {
        PrimitiveValue::Boolean(b) => Value::Bool(*b),
        PrimitiveValue::Byte(b) => Value::from(*b),
        PrimitiveValue::Char(c) => Value::String(c.to_string()),
        PrimitiveValue::Decimal(s) => Value::String(s.clone()),
        PrimitiveValue::Double(f) => Value::from(*f),
        PrimitiveValue::Int16(i) => Value::from(*i),
        PrimitiveValue::Int32(i) => Value::from(*i),
        PrimitiveValue::Int64(i) => Value::from(*i),
        PrimitiveValue::SByte(i) => Value::from(*i),
        PrimitiveValue::Single(f) => Value::from(*f),
        PrimitiveValue::TimeSpan(i) => Value::from(*i),
        PrimitiveValue::DateTime(u) => Value::from(*u),
        PrimitiveValue::UInt16(u) => Value::from(*u),
        PrimitiveValue::UInt32(u) => Value::from(*u),
        PrimitiveValue::UInt64(u) => Value::from(*u),
        PrimitiveValue::String(s) => Value::String(s.clone()),
        PrimitiveValue::Null => Value::Null,
    }
}

fn primitive_array_to_json(arr: &PrimitiveArray) -> Value {
    let values = match arr {
        PrimitiveArray::Boolean(v) => v.iter().map(|&b| Value::Bool(b)).collect(),
        PrimitiveArray::Byte(v) => v.iter().map(|&b| Value::from(b)).collect(),
        PrimitiveArray::Char(v) => v.iter().map(|c| Value::String(c.to_string())).collect(),
        PrimitiveArray::Decimal(v) | PrimitiveArray::String(v) => {
            v.iter().map(|s| Value::String(s.clone())).collect()
        }
        PrimitiveArray::Double(v) => v.iter().map(|&f| Value::from(f)).collect(),
        PrimitiveArray::Int16(v) => v.iter().map(|&i| Value::from(i)).collect(),
        PrimitiveArray::Int32(v) => v.iter().map(|&i| Value::from(i)).collect(),
        PrimitiveArray::Int64(v) | PrimitiveArray::TimeSpan(v) => {
            v.iter().map(|&i| Value::from(i)).collect()
        }
        PrimitiveArray::SByte(v) => v.iter().map(|&i| Value::from(i)).collect(),
        PrimitiveArray::Single(v) => v.iter().map(|&f| Value::from(f)).collect(),
        PrimitiveArray::UInt16(v) => v.iter().map(|&u| Value::from(u)).collect(),
        PrimitiveArray::UInt32(v) => v.iter().map(|&u| Value::from(u)).collect(),
        PrimitiveArray::UInt64(v) | PrimitiveArray::DateTime(v) => {
            v.iter().map(|&u| Value::from(u)).collect()
        }
        PrimitiveArray::Null(n) => vec![Value::Null; *n],
    };
    Value::Array(values)
}

// --- Deserialization (interleaved JSON -> Record) ---

#[derive(Clone, Copy)]
enum MemberKind {
    Primitive(PrimitiveType),
    Record,
}

#[derive(Default)]
struct InterleavedDeserializer {
    metadata_registry: HashMap<i32, Arc<[MemberKind]>>,
}

impl InterleavedDeserializer {
    fn value_to_record(&mut self, value: &Value) -> Result<Record> {
        let obj = require_object(value, "record")?;
        let record_type = require_str(obj, "$record")?;

        match record_type {
            "SerializationHeader" => Ok(Record::SerializationHeader(SerializationHeader {
                root_id: require_i32(obj, "root_id")?,
                header_id: require_i32(obj, "header_id")?,
                major_version: require_i32(obj, "major_version")?,
                minor_version: require_i32(obj, "minor_version")?,
            })),
            "BinaryLibrary" => Ok(Record::BinaryLibrary(BinaryLibrary {
                library_id: require_i32(obj, "library_id")?,
                library_name: require_str(obj, "library_name")?.to_string(),
            })),
            "ClassWithMembersAndTypes" => {
                let class_info = parse_class_info(obj)?;
                let member_type_info: MemberTypeInfo = parse_serde_field(obj, "$member_type_info")?;
                let library_id = require_i32(obj, "$library_id")?;

                let kinds = compile_member_kinds(&member_type_info)?;
                self.metadata_registry
                    .insert(class_info.object_id, Arc::clone(&kinds));

                let member_values =
                    self.parse_typed_member_values(obj, &class_info.member_names, &kinds)?;
                Ok(Record::ClassWithMembersAndTypes(ClassWithMembersAndTypes {
                    class_info,
                    member_type_info,
                    library_id,
                    member_values,
                }))
            }
            "SystemClassWithMembersAndTypes" => {
                let class_info = parse_class_info(obj)?;
                let member_type_info: MemberTypeInfo = parse_serde_field(obj, "$member_type_info")?;

                let kinds = compile_member_kinds(&member_type_info)?;
                self.metadata_registry
                    .insert(class_info.object_id, Arc::clone(&kinds));

                let member_values =
                    self.parse_typed_member_values(obj, &class_info.member_names, &kinds)?;
                Ok(Record::SystemClassWithMembersAndTypes(
                    SystemClassWithMembersAndTypes {
                        class_info,
                        member_type_info,
                        member_values,
                    },
                ))
            }
            "SystemClassWithMembers" => {
                let class_info = parse_class_info(obj)?;
                let member_values =
                    self.parse_untyped_member_values(obj, &class_info.member_names)?;
                Ok(Record::SystemClassWithMembers(SystemClassWithMembers {
                    class_info,
                    member_values,
                }))
            }
            "ClassWithMembers" => {
                let class_info = parse_class_info(obj)?;
                let library_id = require_i32(obj, "$library_id")?;
                let member_values =
                    self.parse_untyped_member_values(obj, &class_info.member_names)?;
                Ok(Record::ClassWithMembers(ClassWithMembers {
                    class_info,
                    library_id,
                    member_values,
                }))
            }
            "ClassWithId" => {
                let object_id = require_i32(obj, "object_id")?;
                let metadata_id = require_i32(obj, "metadata_id")?;
                let vals = require_array(obj, "$values")?;

                let member_values =
                    if let Some(kinds) = self.metadata_registry.get(&metadata_id).cloned() {
                        if vals.len() != kinds.len() {
                            return Err(Error::LengthMismatch {
                                context: "ClassWithId $values",
                                expected: kinds.len(),
                                actual: vals.len(),
                            });
                        }
                        vals.iter()
                            .zip(kinds.iter())
                            .map(|(v, &kind)| self.json_to_kind_value(v, kind))
                            .collect::<Result<Vec<_>>>()?
                    } else {
                        vals.iter()
                            .map(|v| self.json_to_object_value(v))
                            .collect::<Result<Vec<_>>>()?
                    };

                Ok(Record::ClassWithId(ClassWithId {
                    object_id,
                    metadata_id,
                    member_values,
                }))
            }
            "BinaryObjectString" => Ok(Record::BinaryObjectString {
                object_id: require_i32(obj, "object_id")?,
                value: require_str(obj, "value")?.to_string(),
            }),
            "BinaryArray" => {
                let object_id = require_i32(obj, "object_id")?;
                let binary_array_type: BinaryArrayType =
                    parse_serde_field(obj, "binary_array_type")?;
                let lengths: Vec<i32> = parse_serde_field(obj, "lengths")?;
                let lower_bounds: Option<Vec<i32>> = parse_serde_field(obj, "lower_bounds")?;
                let type_enum: BinaryType = parse_serde_field(obj, "type_enum")?;
                let additional_type_info: AdditionalTypeInfo =
                    parse_serde_field(obj, "additional_type_info")?;
                let vals = require_array(obj, "$values")?;

                let kind = match type_enum {
                    BinaryType::Primitive => match additional_type_info {
                        AdditionalTypeInfo::Primitive(pt) => MemberKind::Primitive(pt),
                        _ => return Err(Error::MissingPrimitiveTypeInfo),
                    },
                    _ => MemberKind::Record,
                };

                let element_values = vals
                    .iter()
                    .map(|v| self.json_to_kind_value(v, kind))
                    .collect::<Result<Vec<_>>>()?;

                Ok(Record::BinaryArray(BinaryArray {
                    object_id,
                    binary_array_type,
                    lengths,
                    lower_bounds,
                    type_enum,
                    additional_type_info,
                    element_values,
                }))
            }
            "ArraySingleObject" => {
                let object_id = require_i32(obj, "object_id")?;
                let length = require_i32(obj, "length")?;
                let element_values = require_array(obj, "$values")?
                    .iter()
                    .map(|v| self.json_to_object_value(v))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Record::ArraySingleObject(ArraySingleObject {
                    object_id,
                    length,
                    element_values,
                }))
            }
            "ArraySinglePrimitive" => {
                let object_id = require_i32(obj, "object_id")?;
                let primitive_type_enum: PrimitiveType =
                    parse_serde_field(obj, "primitive_type_enum")?;
                let raw_values = require_array(obj, "$values")?;
                let values = json_to_primitive_array(raw_values, primitive_type_enum)?;
                Ok(Record::ArraySinglePrimitive(ArraySinglePrimitive {
                    object_id,
                    values,
                }))
            }
            "ArraySingleString" => {
                let object_id = require_i32(obj, "object_id")?;
                let length = require_i32(obj, "length")?;
                let element_values = require_array(obj, "$values")?
                    .iter()
                    .map(|v| self.json_to_object_value(v))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Record::ArraySingleString(ArraySingleString {
                    object_id,
                    length,
                    element_values,
                }))
            }
            "MemberPrimitiveTyped" => {
                let primitive_type_enum: PrimitiveType =
                    parse_serde_field(obj, "primitive_type_enum")?;
                let raw_val = require_field(obj, "value")?;
                let value = json_to_primitive_value(raw_val, primitive_type_enum)?;
                Ok(Record::MemberPrimitiveTyped {
                    primitive_type_enum,
                    value,
                })
            }
            "MemberReference" => Ok(Record::MemberReference {
                id_ref: require_i32(obj, "id_ref")?,
            }),
            "ObjectNull" => Ok(Record::ObjectNull),
            "ObjectNullMultiple" => Ok(Record::ObjectNullMultiple(ObjectNullMultiple {
                null_count: require_i32(obj, "null_count")?,
            })),
            "ObjectNullMultiple256" => Ok(Record::ObjectNullMultiple256(ObjectNullMultiple256 {
                null_count: require_u8(obj, "null_count")?,
            })),
            "BinaryMethodCall" => {
                let message_flags = MessageFlags::new(require_u32(obj, "message_flags")?);
                let method_name = require_str(obj, "method_name")?.to_string();
                let type_name = require_str(obj, "type_name")?.to_string();
                let call_context = parse_optional_string(obj, "call_context")?;
                let args = parse_optional_args(obj, "args")?;
                Ok(Record::BinaryMethodCall(BinaryMethodCall {
                    message_flags,
                    method_name,
                    type_name,
                    call_context,
                    args,
                }))
            }
            "BinaryMethodReturn" => {
                let message_flags = MessageFlags::new(require_u32(obj, "message_flags")?);
                let return_value = match obj.get("return_value") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(parse_value_with_code(v)?),
                };
                let call_context = parse_optional_string(obj, "call_context")?;
                let args = parse_optional_args(obj, "args")?;
                Ok(Record::BinaryMethodReturn(BinaryMethodReturn {
                    message_flags,
                    return_value,
                    call_context,
                    args,
                }))
            }
            "MessageEnd" => Ok(Record::MessageEnd),
            other => Err(Error::InvalidInterleaved(format!(
                "unknown $record type: {other:?}"
            ))),
        }
    }

    fn parse_typed_member_values(
        &mut self,
        obj: &Map<String, Value>,
        member_names: &[String],
        kinds: &[MemberKind],
    ) -> Result<Vec<ObjectValue>> {
        if member_names.len() != kinds.len() {
            return Err(Error::LengthMismatch {
                context: "class member_type_info",
                expected: member_names.len(),
                actual: kinds.len(),
            });
        }

        let mut values = Vec::with_capacity(member_names.len());
        for (name, &kind) in member_names.iter().zip(kinds) {
            let val = obj.get(name).ok_or_else(|| {
                Error::InvalidInterleaved(format!("missing class field {name:?}"))
            })?;
            values.push(self.json_to_kind_value(val, kind)?);
        }
        Ok(values)
    }

    fn parse_untyped_member_values(
        &mut self,
        obj: &Map<String, Value>,
        member_names: &[String],
    ) -> Result<Vec<ObjectValue>> {
        let mut values = Vec::with_capacity(member_names.len());
        for name in member_names {
            let val = obj.get(name).ok_or_else(|| {
                Error::InvalidInterleaved(format!("missing class field {name:?}"))
            })?;
            values.push(self.json_to_object_value(val)?);
        }
        Ok(values)
    }

    #[inline]
    fn json_to_kind_value(&mut self, val: &Value, kind: MemberKind) -> Result<ObjectValue> {
        match kind {
            MemberKind::Primitive(pt) => {
                Ok(ObjectValue::Primitive(json_to_primitive_value(val, pt)?))
            }
            MemberKind::Record => self.json_to_object_value(val),
        }
    }

    #[inline]
    fn json_to_object_value(&mut self, val: &Value) -> Result<ObjectValue> {
        if val.is_null() {
            return Ok(ObjectValue::Record(Box::new(Record::ObjectNull)));
        }
        let record = self.value_to_record(val)?;
        Ok(ObjectValue::Record(Box::new(record)))
    }
}

// --- Parsing helpers ---

fn compile_member_kinds(mti: &MemberTypeInfo) -> Result<Arc<[MemberKind]>> {
    if mti.binary_type_enums.len() != mti.additional_infos.len() {
        return Err(Error::LengthMismatch {
            context: "MemberTypeInfo additional_infos",
            expected: mti.binary_type_enums.len(),
            actual: mti.additional_infos.len(),
        });
    }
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

fn parse_class_info(obj: &Map<String, Value>) -> Result<ClassInfo> {
    let name = require_str(obj, "$type")?.to_string();
    let object_id = require_i32(obj, "$id")?;
    let member_names = obj
        .keys()
        .filter(|k| !k.starts_with('$'))
        .cloned()
        .collect();
    Ok(ClassInfo {
        object_id,
        name,
        member_names,
    })
}

fn parse_value_with_code(value: &Value) -> Result<ValueWithCode> {
    let obj = require_object(value, "ValueWithCode")?;
    let primitive_type_enum: PrimitiveType = parse_serde_field(obj, "primitive_type_enum")?;
    let raw = require_field(obj, "value")?;
    let value = json_to_primitive_value(raw, primitive_type_enum)?;
    Ok(ValueWithCode {
        primitive_type_enum,
        value,
    })
}

fn parse_optional_string(obj: &Map<String, Value>, key: &str) -> Result<Option<String>> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(Error::InvalidInterleaved(format!(
            "field {key:?} must be a string or null"
        ))),
    }
}

fn parse_optional_args(obj: &Map<String, Value>, key: &str) -> Result<Option<Vec<ValueWithCode>>> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(arr)) => arr
            .iter()
            .map(parse_value_with_code)
            .collect::<Result<Vec<_>>>()
            .map(Some),
        Some(_) => Err(Error::InvalidInterleaved(format!(
            "field {key:?} must be an array or null"
        ))),
    }
}

fn json_to_primitive_array(vals: &[Value], pt: PrimitiveType) -> Result<PrimitiveArray> {
    match pt {
        PrimitiveType::Boolean => vals
            .iter()
            .map(|v| {
                v.as_bool()
                    .ok_or_else(|| Error::InvalidInterleaved("expected boolean".into()))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Boolean),
        PrimitiveType::Byte => vals
            .iter()
            .map(|v| {
                parse_u64(v, "Byte")
                    .and_then(|n| u8::try_from(n).map_err(|_| out_of_range("Byte", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Byte),
        PrimitiveType::SByte => vals
            .iter()
            .map(|v| {
                parse_i64(v, "SByte")
                    .and_then(|n| i8::try_from(n).map_err(|_| out_of_range("SByte", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::SByte),
        PrimitiveType::Char => vals
            .iter()
            .map(parse_char)
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Char),
        PrimitiveType::Decimal => vals
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| Error::InvalidInterleaved("expected decimal string".into()))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Decimal),
        PrimitiveType::Single => vals
            .iter()
            .map(|v| {
                v.as_f64()
                    .map(|f| f as f32)
                    .ok_or_else(|| Error::InvalidInterleaved("expected f32 number".into()))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Single),
        PrimitiveType::Double => vals
            .iter()
            .map(|v| {
                v.as_f64()
                    .ok_or_else(|| Error::InvalidInterleaved("expected f64 number".into()))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Double),
        PrimitiveType::Int16 => vals
            .iter()
            .map(|v| {
                parse_i64(v, "Int16")
                    .and_then(|n| i16::try_from(n).map_err(|_| out_of_range("Int16", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Int16),
        PrimitiveType::Int32 => vals
            .iter()
            .map(|v| {
                parse_i64(v, "Int32")
                    .and_then(|n| i32::try_from(n).map_err(|_| out_of_range("Int32", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Int32),
        PrimitiveType::Int64 => vals
            .iter()
            .map(|v| parse_i64(v, "Int64"))
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::Int64),
        PrimitiveType::TimeSpan => vals
            .iter()
            .map(|v| parse_i64(v, "TimeSpan"))
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::TimeSpan),
        PrimitiveType::DateTime => vals
            .iter()
            .map(|v| parse_u64(v, "DateTime"))
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::DateTime),
        PrimitiveType::UInt16 => vals
            .iter()
            .map(|v| {
                parse_u64(v, "UInt16")
                    .and_then(|n| u16::try_from(n).map_err(|_| out_of_range("UInt16", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::UInt16),
        PrimitiveType::UInt32 => vals
            .iter()
            .map(|v| {
                parse_u64(v, "UInt32")
                    .and_then(|n| u32::try_from(n).map_err(|_| out_of_range("UInt32", n)))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::UInt32),
        PrimitiveType::UInt64 => vals
            .iter()
            .map(|v| parse_u64(v, "UInt64"))
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::UInt64),
        PrimitiveType::String => vals
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| Error::InvalidInterleaved("expected string".into()))
            })
            .collect::<Result<Vec<_>>>()
            .map(PrimitiveArray::String),
        PrimitiveType::Null => {
            for v in vals {
                if !v.is_null() {
                    return Err(Error::InvalidInterleaved("expected null".into()));
                }
            }
            Ok(PrimitiveArray::Null(vals.len()))
        }
    }
}

fn parse_char(v: &Value) -> Result<char> {
    let s = v
        .as_str()
        .ok_or_else(|| Error::InvalidInterleaved("expected single-char string".into()))?;
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(c),
        _ => Err(Error::InvalidInterleaved(format!(
            "expected single-char string, got {s:?}"
        ))),
    }
}

fn json_to_primitive_value(v: &Value, pt: PrimitiveType) -> Result<PrimitiveValue> {
    match pt {
        PrimitiveType::Boolean => v
            .as_bool()
            .map(PrimitiveValue::Boolean)
            .ok_or_else(|| Error::InvalidInterleaved("expected boolean".into())),
        PrimitiveType::Byte => parse_u64(v, "Byte")
            .and_then(|n| u8::try_from(n).map_err(|_| out_of_range("Byte", n)))
            .map(PrimitiveValue::Byte),
        PrimitiveType::SByte => parse_i64(v, "SByte")
            .and_then(|n| i8::try_from(n).map_err(|_| out_of_range("SByte", n)))
            .map(PrimitiveValue::SByte),
        PrimitiveType::Char => parse_char(v).map(PrimitiveValue::Char),
        PrimitiveType::Decimal => v
            .as_str()
            .map(|s| PrimitiveValue::Decimal(s.to_string()))
            .ok_or_else(|| Error::InvalidInterleaved("expected decimal string".into())),
        PrimitiveType::Single => v
            .as_f64()
            .map(|f| PrimitiveValue::Single(f as f32))
            .ok_or_else(|| Error::InvalidInterleaved("expected f32 number".into())),
        PrimitiveType::Double => v
            .as_f64()
            .map(PrimitiveValue::Double)
            .ok_or_else(|| Error::InvalidInterleaved("expected f64 number".into())),
        PrimitiveType::Int16 => parse_i64(v, "Int16")
            .and_then(|n| i16::try_from(n).map_err(|_| out_of_range("Int16", n)))
            .map(PrimitiveValue::Int16),
        PrimitiveType::Int32 => parse_i64(v, "Int32")
            .and_then(|n| i32::try_from(n).map_err(|_| out_of_range("Int32", n)))
            .map(PrimitiveValue::Int32),
        PrimitiveType::Int64 => parse_i64(v, "Int64").map(PrimitiveValue::Int64),
        PrimitiveType::TimeSpan => parse_i64(v, "TimeSpan").map(PrimitiveValue::TimeSpan),
        PrimitiveType::DateTime => parse_u64(v, "DateTime").map(PrimitiveValue::DateTime),
        PrimitiveType::UInt16 => parse_u64(v, "UInt16")
            .and_then(|n| u16::try_from(n).map_err(|_| out_of_range("UInt16", n)))
            .map(PrimitiveValue::UInt16),
        PrimitiveType::UInt32 => parse_u64(v, "UInt32")
            .and_then(|n| u32::try_from(n).map_err(|_| out_of_range("UInt32", n)))
            .map(PrimitiveValue::UInt32),
        PrimitiveType::UInt64 => parse_u64(v, "UInt64").map(PrimitiveValue::UInt64),
        PrimitiveType::String => v
            .as_str()
            .map(|s| PrimitiveValue::String(s.to_string()))
            .ok_or_else(|| Error::InvalidInterleaved("expected string".into())),
        PrimitiveType::Null => {
            if v.is_null() {
                Ok(PrimitiveValue::Null)
            } else {
                Err(Error::InvalidInterleaved("expected null".into()))
            }
        }
    }
}

fn require_object<'a>(value: &'a Value, ctx: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| Error::InvalidInterleaved(format!("expected JSON object for {ctx}")))
}

fn require_field<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a Value> {
    obj.get(key)
        .ok_or_else(|| Error::InvalidInterleaved(format!("missing required field {key:?}")))
}

fn require_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str> {
    require_field(obj, key)?
        .as_str()
        .ok_or_else(|| Error::InvalidInterleaved(format!("field {key:?} must be a string")))
}

fn require_array<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a [Value]> {
    require_field(obj, key)?
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| Error::InvalidInterleaved(format!("field {key:?} must be an array")))
}

fn require_i32(obj: &Map<String, Value>, key: &str) -> Result<i32> {
    let n = parse_i64(require_field(obj, key)?, key)?;
    i32::try_from(n).map_err(|_| out_of_range(key, n))
}

fn require_u32(obj: &Map<String, Value>, key: &str) -> Result<u32> {
    let n = parse_u64(require_field(obj, key)?, key)?;
    u32::try_from(n).map_err(|_| out_of_range(key, n))
}

fn require_u8(obj: &Map<String, Value>, key: &str) -> Result<u8> {
    let n = parse_u64(require_field(obj, key)?, key)?;
    u8::try_from(n).map_err(|_| out_of_range(key, n))
}

fn parse_serde_field<T: DeserializeOwned>(obj: &Map<String, Value>, key: &str) -> Result<T> {
    let raw = require_field(obj, key)?;
    T::deserialize(raw)
        .map_err(|e| Error::InvalidInterleaved(format!("invalid field {key:?}: {e}")))
}

fn parse_i64(v: &Value, ctx: &str) -> Result<i64> {
    v.as_i64()
        .ok_or_else(|| Error::InvalidInterleaved(format!("expected signed integer for {ctx}")))
}

fn parse_u64(v: &Value, ctx: &str) -> Result<u64> {
    v.as_u64()
        .ok_or_else(|| Error::InvalidInterleaved(format!("expected unsigned integer for {ctx}")))
}

fn out_of_range(ctx: &str, val: impl std::fmt::Display) -> Error {
    Error::InvalidInterleaved(format!("value {val} out of range for {ctx}"))
}
