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

use nrbf_parser::records::*;
use nrbf_parser::{Decoder, Encoder, Error, Record, decode_all, encode_all, parse};
use std::io::{self, Read};

fn round_trip_bytes(records: &[Record]) -> Vec<u8> {
    let mut bytes = Vec::new();
    encode_all(&mut bytes, records).expect("encode failed");
    let decoded = decode_all(bytes.as_slice()).expect("decode failed");
    assert_eq!(decoded, records);

    let mut reencoded = Vec::new();
    encode_all(&mut reencoded, &decoded).expect("re-encode failed");
    assert_eq!(reencoded, bytes);
    bytes
}

fn push_lps(buf: &mut Vec<u8>, s: &str) {
    let mut len = s.len() as u32;
    loop {
        let b = (len & 0x7F) as u8;
        len >>= 7;
        if len != 0 {
            buf.push(b | 0x80);
        } else {
            buf.push(b);
            break;
        }
    }
    buf.extend_from_slice(s.as_bytes());
}

#[test]
fn wire_format_header_library_and_string() {
    let mut raw = Vec::new();
    // SerializedStreamHeader: root=1, header=-1, major=1, minor=0
    raw.push(0x00);
    raw.extend_from_slice(&1i32.to_le_bytes());
    raw.extend_from_slice(&(-1i32).to_le_bytes());
    raw.extend_from_slice(&1i32.to_le_bytes());
    raw.extend_from_slice(&0i32.to_le_bytes());
    // BinaryLibrary: id=2, name="GameAssembly"
    raw.push(0x0C);
    raw.extend_from_slice(&2i32.to_le_bytes());
    push_lps(&mut raw, "GameAssembly");
    // BinaryObjectString: id=1, value="hello world"
    raw.push(0x06);
    raw.extend_from_slice(&1i32.to_le_bytes());
    push_lps(&mut raw, "hello world");
    // MessageEnd
    raw.push(0x0B);

    let mut decoder = Decoder::new(raw.as_slice());
    let records = decoder.decode_all().unwrap();
    assert_eq!(decoder.position(), raw.len());
    assert_eq!(
        decoder.libraries().get(&2).map(String::as_str),
        Some("GameAssembly")
    );

    assert_eq!(
        records,
        vec![
            Record::SerializationHeader(SerializationHeader {
                root_id: 1,
                header_id: -1,
                major_version: 1,
                minor_version: 0,
            }),
            Record::BinaryLibrary(BinaryLibrary {
                library_id: 2,
                library_name: "GameAssembly".into(),
            }),
            Record::BinaryObjectString {
                object_id: 1,
                value: "hello world".into(),
            },
            Record::MessageEnd,
        ]
    );

    let mut reencoded = Vec::new();
    encode_all(&mut reencoded, &records).unwrap();
    assert_eq!(reencoded, raw);
}

#[test]
fn decimal_and_utf8_char_wire_format() {
    let mut raw = Vec::new();
    // MemberPrimitiveTyped(Decimal, "-12345.6789")
    raw.push(0x08);
    raw.push(PrimitiveType::Decimal as u8);
    push_lps(&mut raw, "-12345.6789");
    // MemberPrimitiveTyped(Char, 'A') - 1 byte UTF-8
    raw.push(0x08);
    raw.push(PrimitiveType::Char as u8);
    raw.push(b'A');
    // MemberPrimitiveTyped(Char, 'é') - 2 byte UTF-8
    raw.push(0x08);
    raw.push(PrimitiveType::Char as u8);
    raw.extend_from_slice("é".as_bytes());
    // MemberPrimitiveTyped(Char, '中') - 3 byte UTF-8
    raw.push(0x08);
    raw.push(PrimitiveType::Char as u8);
    raw.extend_from_slice("中".as_bytes());
    // MemberPrimitiveTyped(Char, '🦀') - 4 byte UTF-8
    raw.push(0x08);
    raw.push(PrimitiveType::Char as u8);
    raw.extend_from_slice("🦀".as_bytes());
    raw.push(0x0B);

    let decoded = decode_all(raw.as_slice()).unwrap();
    assert_eq!(
        decoded,
        vec![
            Record::MemberPrimitiveTyped {
                primitive_type_enum: PrimitiveType::Decimal,
                value: PrimitiveValue::Decimal("-12345.6789".into()),
            },
            Record::MemberPrimitiveTyped {
                primitive_type_enum: PrimitiveType::Char,
                value: PrimitiveValue::Char('A'),
            },
            Record::MemberPrimitiveTyped {
                primitive_type_enum: PrimitiveType::Char,
                value: PrimitiveValue::Char('é'),
            },
            Record::MemberPrimitiveTyped {
                primitive_type_enum: PrimitiveType::Char,
                value: PrimitiveValue::Char('中'),
            },
            Record::MemberPrimitiveTyped {
                primitive_type_enum: PrimitiveType::Char,
                value: PrimitiveValue::Char('🦀'),
            },
            Record::MessageEnd,
        ]
    );

    let mut reencoded = Vec::new();
    encode_all(&mut reencoded, &decoded).unwrap();
    assert_eq!(reencoded, raw);
}

#[test]
fn all_primitive_types_round_trip() {
    let values = vec![
        PrimitiveValue::Boolean(true),
        PrimitiveValue::Boolean(false),
        PrimitiveValue::Byte(0xAB),
        PrimitiveValue::SByte(-42),
        PrimitiveValue::Char('Ω'),
        PrimitiveValue::Decimal("79228162514264337593543950335".into()),
        PrimitiveValue::Int16(-12345),
        PrimitiveValue::UInt16(54321),
        PrimitiveValue::Int32(-1_000_000),
        PrimitiveValue::UInt32(3_000_000_000),
        PrimitiveValue::Int64(i64::MIN),
        PrimitiveValue::UInt64(u64::MAX),
        PrimitiveValue::Single(3.25),
        PrimitiveValue::Double(-123_456.789_012),
        PrimitiveValue::TimeSpan(864_000_000_000),
        PrimitiveValue::DateTime(0x48D0_0000_0000_0001),
        PrimitiveValue::String("a".repeat(20_000)),
        PrimitiveValue::Null,
    ];

    let mut records: Vec<Record> = values
        .into_iter()
        .map(|value| Record::MemberPrimitiveTyped {
            primitive_type_enum: value.primitive_type(),
            value,
        })
        .collect();
    records.push(Record::MessageEnd);

    round_trip_bytes(&records);
}

#[test]
fn class_with_primitive_array_member_and_class_with_id() {
    // Tests MS-NRBF §2.3.1.2 where BinaryType::PrimitiveArray carries a PrimitiveType byte in AdditionalInfos.
    let records = vec![
        Record::SerializationHeader(SerializationHeader {
            root_id: 1,
            header_id: -1,
            major_version: 1,
            minor_version: 0,
        }),
        Record::BinaryLibrary(BinaryLibrary {
            library_id: 2,
            library_name: "MyGame".into(),
        }),
        Record::ClassWithMembersAndTypes(ClassWithMembersAndTypes {
            class_info: ClassInfo {
                object_id: 1,
                name: "PlayerSave".into(),
                member_names: vec![
                    "level".into(),
                    "scores".into(),
                    "nickname".into(),
                    "next".into(),
                ],
            },
            member_type_info: MemberTypeInfo {
                binary_type_enums: vec![
                    BinaryType::Primitive,
                    BinaryType::PrimitiveArray,
                    BinaryType::String,
                    BinaryType::Class,
                ],
                additional_infos: vec![
                    AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                    AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                    AdditionalTypeInfo::None,
                    AdditionalTypeInfo::Class(ClassTypeInfo {
                        type_name: "PlayerSave".into(),
                        library_id: 2,
                    }),
                ],
            },
            library_id: 2,
            member_values: vec![
                ObjectValue::Primitive(PrimitiveValue::Int32(99)),
                ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 3 })),
                ObjectValue::Record(Box::new(Record::BinaryObjectString {
                    object_id: 4,
                    value: "hero".into(),
                })),
                ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 5 })),
            ],
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 3,
            values: PrimitiveArray::Int32(vec![10, 20, 30]),
        }),
        Record::ClassWithId(ClassWithId {
            object_id: 5,
            metadata_id: 1,
            member_values: vec![
                ObjectValue::Primitive(PrimitiveValue::Int32(100)),
                ObjectValue::Record(Box::new(Record::ObjectNull)),
                ObjectValue::Record(Box::new(Record::ObjectNull)),
                ObjectValue::Record(Box::new(Record::ObjectNull)),
            ],
        }),
        Record::MessageEnd,
    ];

    round_trip_bytes(&records);
}

#[test]
fn system_class_and_untyped_class_records() {
    let records = vec![
        Record::SystemClassWithMembersAndTypes(SystemClassWithMembersAndTypes {
            class_info: ClassInfo {
                object_id: 1,
                name: "System.Collections.Generic.List`1[[System.Int32]]".into(),
                member_names: vec!["_items".into(), "_size".into()],
            },
            member_type_info: MemberTypeInfo {
                binary_type_enums: vec![BinaryType::PrimitiveArray, BinaryType::Primitive],
                additional_infos: vec![
                    AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                    AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                ],
            },
            member_values: vec![
                ObjectValue::Record(Box::new(Record::ObjectNull)),
                ObjectValue::Primitive(PrimitiveValue::Int32(0)),
            ],
        }),
        Record::SystemClassWithMembers(SystemClassWithMembers {
            class_info: ClassInfo {
                object_id: 2,
                name: "System.Stub".into(),
                member_names: vec!["tag".into()],
            },
            member_values: vec![ObjectValue::Record(Box::new(Record::ObjectNull))],
        }),
        Record::ClassWithMembers(ClassWithMembers {
            class_info: ClassInfo {
                object_id: 3,
                name: "Custom.Stub".into(),
                member_names: vec!["name".into()],
            },
            library_id: 10,
            member_values: vec![ObjectValue::Record(Box::new(Record::BinaryObjectString {
                object_id: 4,
                value: "ok".into(),
            }))],
        }),
        Record::MessageEnd,
    ];

    round_trip_bytes(&records);
}

#[test]
fn arrays_and_lossless_null_runs() {
    let records = vec![
        Record::ArraySingleObject(ArraySingleObject {
            object_id: 1,
            length: 10,
            element_values: vec![
                ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 99 })),
                ObjectValue::Record(Box::new(Record::ObjectNull)),
                ObjectValue::Record(Box::new(Record::ObjectNullMultiple256(
                    ObjectNullMultiple256 { null_count: 3 },
                ))),
                ObjectValue::Record(Box::new(Record::ObjectNullMultiple(ObjectNullMultiple {
                    null_count: 5,
                }))),
            ],
        }),
        Record::ArraySingleString(ArraySingleString {
            object_id: 2,
            length: 4,
            element_values: vec![
                ObjectValue::Record(Box::new(Record::BinaryObjectString {
                    object_id: 3,
                    value: "first".into(),
                })),
                ObjectValue::Record(Box::new(Record::ObjectNullMultiple256(
                    ObjectNullMultiple256 { null_count: 2 },
                ))),
                ObjectValue::Record(Box::new(Record::BinaryObjectString {
                    object_id: 4,
                    value: "last".into(),
                })),
            ],
        }),
        // RectangularOffset 2x2 array of Int32 with lower bounds [-1, 5]
        Record::BinaryArray(BinaryArray {
            object_id: 5,
            binary_array_type: BinaryArrayType::RectangularOffset,
            lengths: vec![2, 2],
            lower_bounds: Some(vec![-1, 5]),
            type_enum: BinaryType::Primitive,
            additional_type_info: AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
            element_values: vec![
                ObjectValue::Primitive(PrimitiveValue::Int32(1)),
                ObjectValue::Primitive(PrimitiveValue::Int32(2)),
                ObjectValue::Primitive(PrimitiveValue::Int32(3)),
                ObjectValue::Primitive(PrimitiveValue::Int32(4)),
            ],
        }),
        // Jagged array of int[] (BinaryType::PrimitiveArray)
        Record::BinaryArray(BinaryArray {
            object_id: 6,
            binary_array_type: BinaryArrayType::Jagged,
            lengths: vec![2],
            lower_bounds: None,
            type_enum: BinaryType::PrimitiveArray,
            additional_type_info: AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
            element_values: vec![
                ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 7 })),
                ObjectValue::Record(Box::new(Record::ObjectNull)),
            ],
        }),
        Record::MessageEnd,
    ];

    round_trip_bytes(&records);
}

#[test]
fn binary_method_call_and_return_wire_format() {
    let call_flags = MessageFlags::new(MessageFlags::CONTEXT_INLINE | MessageFlags::ARGS_INLINE);
    let ret_flags = MessageFlags::new(
        MessageFlags::RETURN_VALUE_INLINE
            | MessageFlags::CONTEXT_INLINE
            | MessageFlags::ARGS_INLINE,
    );

    let mut raw = Vec::new();
    // BinaryMethodCall (0x15)
    raw.push(0x15);
    raw.extend_from_slice(&call_flags.bits().to_le_bytes());
    raw.push(PrimitiveType::String as u8);
    push_lps(&mut raw, "Add");
    raw.push(PrimitiveType::String as u8);
    push_lps(&mut raw, "Calc.Service");
    raw.push(PrimitiveType::String as u8);
    push_lps(&mut raw, "ctx-1");
    raw.extend_from_slice(&2i32.to_le_bytes());
    raw.push(PrimitiveType::Int32 as u8);
    raw.extend_from_slice(&10i32.to_le_bytes());
    raw.push(PrimitiveType::Int32 as u8);
    raw.extend_from_slice(&32i32.to_le_bytes());

    // BinaryMethodReturn (0x16)
    raw.push(0x16);
    raw.extend_from_slice(&ret_flags.bits().to_le_bytes());
    raw.push(PrimitiveType::Int32 as u8);
    raw.extend_from_slice(&42i32.to_le_bytes());
    raw.push(PrimitiveType::String as u8);
    push_lps(&mut raw, "ctx-1");
    raw.extend_from_slice(&1i32.to_le_bytes());
    raw.push(PrimitiveType::Boolean as u8);
    raw.push(1u8);

    // BinaryMethodReturn with NO inline fields (ReturnValueVoid | NoContext | NoArgs)
    let void_flags = MessageFlags::new(
        MessageFlags::NO_ARGS | MessageFlags::NO_CONTEXT | MessageFlags::RETURN_VALUE_VOID,
    );
    raw.push(0x16);
    raw.extend_from_slice(&void_flags.bits().to_le_bytes());

    raw.push(0x0B);

    let decoded = decode_all(raw.as_slice()).unwrap();
    assert_eq!(
        decoded,
        vec![
            Record::BinaryMethodCall(BinaryMethodCall {
                message_flags: call_flags,
                method_name: "Add".into(),
                type_name: "Calc.Service".into(),
                call_context: Some("ctx-1".into()),
                args: Some(vec![
                    ValueWithCode {
                        primitive_type_enum: PrimitiveType::Int32,
                        value: PrimitiveValue::Int32(10),
                    },
                    ValueWithCode {
                        primitive_type_enum: PrimitiveType::Int32,
                        value: PrimitiveValue::Int32(32),
                    },
                ]),
            }),
            Record::BinaryMethodReturn(BinaryMethodReturn {
                message_flags: ret_flags,
                return_value: Some(ValueWithCode {
                    primitive_type_enum: PrimitiveType::Int32,
                    value: PrimitiveValue::Int32(42),
                }),
                call_context: Some("ctx-1".into()),
                args: Some(vec![ValueWithCode {
                    primitive_type_enum: PrimitiveType::Boolean,
                    value: PrimitiveValue::Boolean(true),
                }]),
            }),
            Record::BinaryMethodReturn(BinaryMethodReturn {
                message_flags: void_flags,
                return_value: None,
                call_context: None,
                args: None,
            }),
            Record::MessageEnd,
        ]
    );

    let mut reencoded = Vec::new();
    encode_all(&mut reencoded, &decoded).unwrap();
    assert_eq!(reencoded, raw);
}

#[test]
fn rejects_zero_and_overflowing_null_runs() {
    // ArraySingleObject (length=5) with ObjectNullMultiple256(0) must NOT infinite-loop
    let mut raw = vec![0x10];
    raw.extend_from_slice(&1i32.to_le_bytes());
    raw.extend_from_slice(&5i32.to_le_bytes());
    raw.push(0x0D);
    raw.push(0x00);

    let err = decode_all(raw.as_slice()).unwrap_err();
    assert!(matches!(err, Error::InvalidLength { .. }));

    // ArraySingleObject (length=2) with ObjectNullMultiple(5) exceeds length
    let mut raw = vec![0x10];
    raw.extend_from_slice(&1i32.to_le_bytes());
    raw.extend_from_slice(&2i32.to_le_bytes());
    raw.push(0x0E);
    raw.extend_from_slice(&5i32.to_le_bytes());

    let err = decode_all(raw.as_slice()).unwrap_err();
    assert!(matches!(err, Error::InvalidLength { .. }));
}

#[test]
fn rejects_malicious_lengths_and_varint_overflow() {
    // Negative ArraySinglePrimitive length (-1)
    let mut neg = vec![0x0F];
    neg.extend_from_slice(&1i32.to_le_bytes());
    neg.extend_from_slice(&(-1i32).to_le_bytes());
    neg.push(PrimitiveType::Byte as u8);
    assert!(matches!(
        decode_all(neg.as_slice()),
        Err(Error::InvalidLength { .. })
    ));

    // BinaryArray with rank=0
    let mut zero_rank = vec![0x07];
    zero_rank.extend_from_slice(&1i32.to_le_bytes());
    zero_rank.push(BinaryArrayType::Single as u8);
    zero_rank.extend_from_slice(&0i32.to_le_bytes());
    assert!(matches!(
        decode_all(zero_rank.as_slice()),
        Err(Error::InvalidLength { .. })
    ));

    // BinaryArray whose dimension product overflows usize
    let mut overflow_dims = vec![0x07];
    overflow_dims.extend_from_slice(&1i32.to_le_bytes());
    overflow_dims.push(BinaryArrayType::Rectangular as u8);
    overflow_dims.extend_from_slice(&3i32.to_le_bytes());
    overflow_dims.extend_from_slice(&i32::MAX.to_le_bytes());
    overflow_dims.extend_from_slice(&i32::MAX.to_le_bytes());
    overflow_dims.extend_from_slice(&i32::MAX.to_le_bytes());
    assert!(matches!(
        decode_all(overflow_dims.as_slice()),
        Err(Error::InvalidLength { .. })
    ));

    // Huge string length prefix (i32::MAX) on truncated input must return EOF, not OOM
    let mut huge_str = vec![0x06];
    huge_str.extend_from_slice(&1i32.to_le_bytes());
    huge_str.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x07]);
    huge_str.extend_from_slice(b"tiny");
    assert!(matches!(decode_all(huge_str.as_slice()), Err(Error::Io(_))));

    // Varint overflow (5th byte > 0x07)
    let mut bad_varint = vec![0x06];
    bad_varint.extend_from_slice(&1i32.to_le_bytes());
    bad_varint.extend_from_slice(&[0x80, 0x80, 0x80, 0x80, 0x08]);
    assert!(matches!(
        decode_all(bad_varint.as_slice()),
        Err(Error::InvalidVarInt)
    ));
}

#[test]
fn rejects_invalid_utf8_char_and_unknown_metadata_id() {
    // Invalid UTF-8 lead byte 0xFF
    let bad_char = [0x08, PrimitiveType::Char as u8, 0xFF];
    assert!(matches!(decode_all(&bad_char[..]), Err(Error::InvalidChar)));

    // ClassWithId referencing unknown metadata_id=42
    let mut bad_id = vec![0x01];
    bad_id.extend_from_slice(&2i32.to_le_bytes());
    bad_id.extend_from_slice(&42i32.to_le_bytes());
    assert!(matches!(
        decode_all(bad_id.as_slice()),
        Err(Error::UnknownMetadataId(42))
    ));
}

#[test]
fn propagates_non_eof_io_errors() {
    struct FailingReader;
    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"))
        }
    }

    let mut decoder = Decoder::new(FailingReader);
    let err = decoder.decode_next().unwrap_err();
    assert!(matches!(err, Error::Io(e) if e.kind() == io::ErrorKind::PermissionDenied));
}

#[test]
fn parse_iterator_stops_after_first_error() {
    let bad = [0xFFu8, 0x0B];
    let items: Vec<_> = parse(&bad[..]).collect();
    assert_eq!(items.len(), 1);
    assert!(matches!(items[0], Err(Error::InvalidRecordType(0xFF))));
}

#[test]
fn encoder_validates_inconsistent_records() {
    let mut out = Vec::new();
    let mut enc = Encoder::new(&mut out);

    // BinaryMethodCall with ARGS_INLINE set but args = None
    let bad_call = Record::BinaryMethodCall(BinaryMethodCall {
        message_flags: MessageFlags::new(MessageFlags::ARGS_INLINE),
        method_name: "Foo".into(),
        type_name: "Bar".into(),
        call_context: None,
        args: None,
    });
    assert!(matches!(
        enc.encode(&bad_call),
        Err(Error::InconsistentMessageFlags(_))
    ));

    // BinaryArray SingleOffset missing lower_bounds
    let bad_arr = Record::BinaryArray(BinaryArray {
        object_id: 1,
        binary_array_type: BinaryArrayType::SingleOffset,
        lengths: vec![3],
        lower_bounds: None,
        type_enum: BinaryType::Primitive,
        additional_type_info: AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
        element_values: vec![],
    });
    assert!(matches!(
        enc.encode(&bad_arr),
        Err(Error::LengthMismatch { .. })
    ));

    // MemberPrimitiveTyped with mismatched discriminant and value
    let bad_prim = Record::MemberPrimitiveTyped {
        primitive_type_enum: PrimitiveType::Int32,
        value: PrimitiveValue::Boolean(true),
    };
    assert!(matches!(
        enc.encode(&bad_prim),
        Err(Error::PrimitiveTypeMismatch {
            expected: PrimitiveType::Int32,
            actual: PrimitiveType::Boolean,
        })
    ));
}

#[test]
fn large_primitive_arrays_and_max_depth() {
    // Exercise >64 KiB byte array and >8 KiB fixed-width array chunked paths
    let records = vec![
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 1,
            values: PrimitiveArray::Byte((0..80_000).map(|i| (i & 0xFF) as u8).collect()),
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 2,
            values: PrimitiveArray::Int32((0..5_000).collect()),
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 3,
            values: PrimitiveArray::Char(vec!['a', 'é', '中', '🦀']),
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 4,
            values: PrimitiveArray::Decimal(vec!["1.23".into(), "-99.5".into()]),
        }),
        Record::MessageEnd,
    ];
    round_trip_bytes(&records);

    // Build a deeply nested ArraySingleObject chain exceeding max_depth=8
    let mut nested = Vec::new();
    for id in 1..=12i32 {
        nested.push(0x10); // ArraySingleObject
        nested.extend_from_slice(&id.to_le_bytes());
        nested.extend_from_slice(&1i32.to_le_bytes());
    }
    nested.push(0x0A); // ObjectNull at the leaf

    let mut limited = Decoder::with_max_depth(nested.as_slice(), 8);
    assert!(matches!(
        limited.decode_next(),
        Err(Error::MaxDepthExceeded(8))
    ));

    // Succeeds when limit is high enough
    let mut generous = Decoder::with_max_depth(nested.as_slice(), 16);
    assert!(generous.decode_next().unwrap().is_some());
}

#[cfg(feature = "interleaved")]
mod interleaved_tests {
    use super::*;
    use nrbf_parser::interleaved::{from_interleaved, to_interleaved};
    use serde_json::json;

    #[test]
    fn interleaved_round_trip_preserves_bytes_and_library_id_field() {
        let records = vec![
            Record::SerializationHeader(SerializationHeader {
                root_id: 1,
                header_id: -1,
                major_version: 1,
                minor_version: 0,
            }),
            Record::BinaryLibrary(BinaryLibrary {
                library_id: 2,
                library_name: "TestLib".into(),
            }),
            Record::ClassWithMembersAndTypes(ClassWithMembersAndTypes {
                class_info: ClassInfo {
                    object_id: 1,
                    name: "BookRecord".into(),
                    // Real field literally named "library_id" must not collide with $library_id.
                    member_names: vec![
                        "library_id".into(),
                        "price".into(),
                        "grade".into(),
                        "tags".into(),
                    ],
                },
                member_type_info: MemberTypeInfo {
                    binary_type_enums: vec![
                        BinaryType::Primitive,
                        BinaryType::Primitive,
                        BinaryType::Primitive,
                        BinaryType::PrimitiveArray,
                    ],
                    additional_infos: vec![
                        AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                        AdditionalTypeInfo::Primitive(PrimitiveType::Decimal),
                        AdditionalTypeInfo::Primitive(PrimitiveType::Char),
                        AdditionalTypeInfo::Primitive(PrimitiveType::Byte),
                    ],
                },
                library_id: 2,
                member_values: vec![
                    ObjectValue::Primitive(PrimitiveValue::Int32(777)),
                    ObjectValue::Primitive(PrimitiveValue::Decimal("19.99".into())),
                    ObjectValue::Primitive(PrimitiveValue::Char('★')),
                    ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 3 })),
                ],
            }),
            Record::ArraySinglePrimitive(ArraySinglePrimitive {
                object_id: 3,
                values: PrimitiveArray::Byte(vec![1, 2]),
            }),
            Record::ClassWithId(ClassWithId {
                object_id: 4,
                metadata_id: 1,
                member_values: vec![
                    ObjectValue::Primitive(PrimitiveValue::Int32(888)),
                    ObjectValue::Primitive(PrimitiveValue::Decimal("0.50".into())),
                    ObjectValue::Primitive(PrimitiveValue::Char('A')),
                    ObjectValue::Record(Box::new(Record::ObjectNull)),
                ],
            }),
            Record::BinaryMethodCall(BinaryMethodCall {
                message_flags: MessageFlags::new(
                    MessageFlags::CONTEXT_INLINE | MessageFlags::ARGS_INLINE,
                ),
                method_name: "Ping".into(),
                type_name: "Srv".into(),
                call_context: Some("ctx".into()),
                args: Some(vec![ValueWithCode {
                    primitive_type_enum: PrimitiveType::Int32,
                    value: PrimitiveValue::Int32(5),
                }]),
            }),
            Record::BinaryMethodReturn(BinaryMethodReturn {
                message_flags: MessageFlags::new(
                    MessageFlags::NO_ARGS
                        | MessageFlags::NO_CONTEXT
                        | MessageFlags::RETURN_VALUE_INLINE,
                ),
                return_value: Some(ValueWithCode {
                    primitive_type_enum: PrimitiveType::String,
                    value: PrimitiveValue::String("pong".into()),
                }),
                call_context: None,
                args: None,
            }),
            Record::MessageEnd,
        ];

        let original_bytes = round_trip_bytes(&records);

        // Standard serde_json round-trip
        let json = serde_json::to_string(&records).expect("serde_json serialize failed");
        let from_json: Vec<Record> =
            serde_json::from_str(&json).expect("serde_json deserialize failed");
        assert_eq!(from_json, records);

        // Interleaved JSON round-trip
        let interleaved = to_interleaved(&records);
        assert_eq!(interleaved[2]["$library_id"], json!(2));
        assert_eq!(interleaved[2]["library_id"], json!(777));

        let restored = from_interleaved(&interleaved).expect("from_interleaved failed");
        assert_eq!(restored, records);

        let mut restored_bytes = Vec::new();
        encode_all(&mut restored_bytes, &restored).unwrap();
        assert_eq!(restored_bytes, original_bytes);
    }

    #[test]
    fn interleaved_accepts_json_null_for_object_null() {
        let input = json!([
            {
                "$record": "ArraySingleObject",
                "object_id": 1,
                "length": 1,
                "$values": [null]
            }
        ]);

        let records = from_interleaved(&input).unwrap();
        assert_eq!(
            records,
            vec![Record::ArraySingleObject(ArraySingleObject {
                object_id: 1,
                length: 1,
                element_values: vec![ObjectValue::Record(Box::new(Record::ObjectNull))],
            })]
        );
    }

    #[test]
    fn interleaved_returns_errors_instead_of_panicking() {
        assert!(matches!(
            from_interleaved(&json!({"not": "an array"})),
            Err(Error::InvalidInterleaved(_))
        ));
        assert!(matches!(
            from_interleaved(&json!([{"$record": "DoesNotExist"}])),
            Err(Error::InvalidInterleaved(_))
        ));
        assert!(matches!(
            from_interleaved(&json!([{
                "$record": "MemberPrimitiveTyped",
                "primitive_type_enum": "Byte",
                "value": 999
            }])),
            Err(Error::InvalidInterleaved(_))
        ));
        assert!(matches!(
            from_interleaved(&json!([{
                "$record": "MemberPrimitiveTyped",
                "primitive_type_enum": "Char",
                "value": "ab"
            }])),
            Err(Error::InvalidInterleaved(_))
        ));
    }
}
