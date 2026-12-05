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

use criterion::{Criterion, Throughput, black_box, criterion_group, criterion_main};
use nrbf_parser::interleaved::{from_interleaved, to_interleaved};
use nrbf_parser::records::*;
use nrbf_parser::{Record, decode_all, encode_all};

fn make_class_graph(count: i32) -> Vec<Record> {
    let mut records = Vec::with_capacity(count as usize + 4);
    records.push(Record::SerializationHeader(SerializationHeader {
        root_id: 1,
        header_id: -1,
        major_version: 1,
        minor_version: 0,
    }));
    records.push(Record::BinaryLibrary(BinaryLibrary {
        library_id: 2,
        library_name: "GameData, Version=1.0.0.0, Culture=neutral".into(),
    }));
    records.push(Record::ClassWithMembersAndTypes(ClassWithMembersAndTypes {
        class_info: ClassInfo {
            object_id: 1,
            name: "GameData.EntityRecord".into(),
            member_names: vec![
                "id".into(),
                "hp".into(),
                "x".into(),
                "y".into(),
                "active".into(),
                "name".into(),
                "parent".into(),
            ],
        },
        member_type_info: MemberTypeInfo {
            binary_type_enums: vec![
                BinaryType::Primitive,
                BinaryType::Primitive,
                BinaryType::Primitive,
                BinaryType::Primitive,
                BinaryType::Primitive,
                BinaryType::String,
                BinaryType::Class,
            ],
            additional_infos: vec![
                AdditionalTypeInfo::Primitive(PrimitiveType::Int32),
                AdditionalTypeInfo::Primitive(PrimitiveType::Int64),
                AdditionalTypeInfo::Primitive(PrimitiveType::Single),
                AdditionalTypeInfo::Primitive(PrimitiveType::Double),
                AdditionalTypeInfo::Primitive(PrimitiveType::Boolean),
                AdditionalTypeInfo::None,
                AdditionalTypeInfo::Class(ClassTypeInfo {
                    type_name: "GameData.EntityRecord".into(),
                    library_id: 2,
                }),
            ],
        },
        library_id: 2,
        member_values: vec![
            ObjectValue::Primitive(PrimitiveValue::Int32(0)),
            ObjectValue::Primitive(PrimitiveValue::Int64(1000)),
            ObjectValue::Primitive(PrimitiveValue::Single(12.5)),
            ObjectValue::Primitive(PrimitiveValue::Double(99.75)),
            ObjectValue::Primitive(PrimitiveValue::Boolean(true)),
            ObjectValue::Record(Box::new(Record::BinaryObjectString {
                object_id: 100_000,
                value: "entity_root_0000".into(),
            })),
            ObjectValue::Record(Box::new(Record::ObjectNull)),
        ],
    }));

    for i in 1..count {
        records.push(Record::ClassWithId(ClassWithId {
            object_id: 10 + i,
            metadata_id: 1,
            member_values: vec![
                ObjectValue::Primitive(PrimitiveValue::Int32(i)),
                ObjectValue::Primitive(PrimitiveValue::Int64(i64::from(i) * 10)),
                ObjectValue::Primitive(PrimitiveValue::Single(i as f32 * 0.25)),
                ObjectValue::Primitive(PrimitiveValue::Double(f64::from(i) * 1.5)),
                ObjectValue::Primitive(PrimitiveValue::Boolean(i % 2 == 0)),
                ObjectValue::Record(Box::new(Record::BinaryObjectString {
                    object_id: 100_000 + i,
                    value: format!("entity_item_{i:05}"),
                })),
                ObjectValue::Record(Box::new(Record::MemberReference { id_ref: 1 })),
            ],
        }));
    }

    records.push(Record::MessageEnd);
    records
}

fn make_byte_array(len: usize) -> Vec<Record> {
    vec![
        Record::SerializationHeader(SerializationHeader {
            root_id: 1,
            header_id: -1,
            major_version: 1,
            minor_version: 0,
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 1,
            values: PrimitiveArray::Byte((0..len).map(|i| (i & 0xFF) as u8).collect()),
        }),
        Record::MessageEnd,
    ]
}

fn make_int32_array(len: usize) -> Vec<Record> {
    vec![
        Record::SerializationHeader(SerializationHeader {
            root_id: 1,
            header_id: -1,
            major_version: 1,
            minor_version: 0,
        }),
        Record::ArraySinglePrimitive(ArraySinglePrimitive {
            object_id: 1,
            values: PrimitiveArray::Int32((0..len).map(|i| i as i32).collect()),
        }),
        Record::MessageEnd,
    ]
}

fn make_string_array(len: i32) -> Vec<Record> {
    let mut elements = Vec::with_capacity(len as usize);
    let mut i = 0;
    while i < len {
        if i % 10 == 9 && i + 1 < len {
            elements.push(ObjectValue::Record(Box::new(Record::ObjectNull)));
            i += 1;
        } else {
            elements.push(ObjectValue::Record(Box::new(Record::BinaryObjectString {
                object_id: 10 + i,
                value: format!("string_payload_value_{i:05}"),
            })));
            i += 1;
        }
    }
    vec![
        Record::SerializationHeader(SerializationHeader {
            root_id: 1,
            header_id: -1,
            major_version: 1,
            minor_version: 0,
        }),
        Record::ArraySingleString(ArraySingleString {
            object_id: 1,
            length: len,
            element_values: elements,
        }),
        Record::MessageEnd,
    ]
}

fn encode_vec(records: &[Record]) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_all(&mut buf, records).unwrap();
    buf
}

fn bench_binary(c: &mut Criterion) {
    let class_records = make_class_graph(1_000);
    let class_bytes = encode_vec(&class_records);

    let byte_records = make_byte_array(100_000);
    let byte_bytes = encode_vec(&byte_records);

    let int32_records = make_int32_array(100_000);
    let int32_bytes = encode_vec(&int32_records);

    let string_records = make_string_array(5_000);
    let string_bytes = encode_vec(&string_records);

    let mut decode_group = c.benchmark_group("decode");
    decode_group.throughput(Throughput::Bytes(class_bytes.len() as u64));
    decode_group.bench_function("class_graph_1k", |b| {
        b.iter(|| decode_all(black_box(class_bytes.as_slice())).unwrap())
    });

    decode_group.throughput(Throughput::Bytes(byte_bytes.len() as u64));
    decode_group.bench_function("byte_array_100k", |b| {
        b.iter(|| decode_all(black_box(byte_bytes.as_slice())).unwrap())
    });

    decode_group.throughput(Throughput::Bytes(int32_bytes.len() as u64));
    decode_group.bench_function("int32_array_100k", |b| {
        b.iter(|| decode_all(black_box(int32_bytes.as_slice())).unwrap())
    });

    decode_group.throughput(Throughput::Bytes(string_bytes.len() as u64));
    decode_group.bench_function("string_array_5k", |b| {
        b.iter(|| decode_all(black_box(string_bytes.as_slice())).unwrap())
    });
    decode_group.finish();

    let mut encode_group = c.benchmark_group("encode");
    encode_group.throughput(Throughput::Bytes(class_bytes.len() as u64));
    encode_group.bench_function("class_graph_1k", |b| {
        let mut out = Vec::with_capacity(class_bytes.len());
        b.iter(|| {
            out.clear();
            encode_all(&mut out, black_box(&class_records)).unwrap();
            black_box(out.len())
        })
    });

    encode_group.throughput(Throughput::Bytes(byte_bytes.len() as u64));
    encode_group.bench_function("byte_array_100k", |b| {
        let mut out = Vec::with_capacity(byte_bytes.len());
        b.iter(|| {
            out.clear();
            encode_all(&mut out, black_box(&byte_records)).unwrap();
            black_box(out.len())
        })
    });

    encode_group.throughput(Throughput::Bytes(int32_bytes.len() as u64));
    encode_group.bench_function("int32_array_100k", |b| {
        let mut out = Vec::with_capacity(int32_bytes.len());
        b.iter(|| {
            out.clear();
            encode_all(&mut out, black_box(&int32_records)).unwrap();
            black_box(out.len())
        })
    });

    encode_group.throughput(Throughput::Bytes(string_bytes.len() as u64));
    encode_group.bench_function("string_array_5k", |b| {
        let mut out = Vec::with_capacity(string_bytes.len());
        b.iter(|| {
            out.clear();
            encode_all(&mut out, black_box(&string_records)).unwrap();
            black_box(out.len())
        })
    });
    encode_group.finish();

    let inter_records = make_class_graph(500);
    let inter_bytes = encode_vec(&inter_records);
    let inter_json = to_interleaved(&inter_records);

    let mut inter_group = c.benchmark_group("interleaved");
    inter_group.throughput(Throughput::Bytes(inter_bytes.len() as u64));
    inter_group.bench_function("to_interleaved_500", |b| {
        b.iter(|| to_interleaved(black_box(&inter_records)))
    });
    inter_group.bench_function("from_interleaved_500", |b| {
        b.iter(|| from_interleaved(black_box(&inter_json)).unwrap())
    });
    inter_group.finish();
}

criterion_group!(benches, bench_binary);
criterion_main!(benches);
