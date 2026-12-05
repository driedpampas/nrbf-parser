# Changelog

All notable changes to this project will be documented in this file.

## [0.3.0] - 2026-12-05

### Added
- `PrimitiveArray` packed typed array enum (`Boolean(Vec<bool>)`, `Byte(Vec<u8>)`, `Int32(Vec<i32>)`, etc.) with `primitive_type()`, `len()`, and `is_empty()` helpers.
- Configurable recursion depth limit via `Decoder::with_max_depth` (default `DEFAULT_MAX_DEPTH = 128`) and `Error::MaxDepthExceeded(usize)` to defend against stack-overflow DoS on deeply nested inputs.
- Criterion benchmark suite in `benches/nrbf_bench.rs`.

### Performance
- Bulk chunked I/O and packed `PrimitiveArray` storage deliver **~433×** faster `Byte[]` decoding (~45.6 GiB/s), **~73×** faster `Int32[]` decoding (~31.0 GiB/s), **~236×** faster `Byte[]` encoding (~50.2 GiB/s), and **~59×** faster `Int32[]` encoding (~48.4 GiB/s), while reducing primitive array memory footprint by up to 32×.
- Compiled `Arc<[MemberKind]>` metadata registry in `Decoder` and `interleaved` eliminates `MemberTypeInfo` cloning on every `ClassWithId` (+38% faster class-graph decoding).
- Fast-path `read_exact` for strings `<= 64 KiB`, stack-buffered varint encoding, pre-sized JSON maps, and zero-clone `T::deserialize(&Value)` in `interleaved` (+44% faster `to_interleaved`).

### Breaking Changes (from `0.2.0`)
- `ArraySinglePrimitive` now stores `values: PrimitiveArray` instead of separate `primitive_type_enum: PrimitiveType` and `element_values: Vec<PrimitiveValue>` fields.
- Added `Error::MaxDepthExceeded(usize)` to `Error`.

## [0.2.0] - 2026-12-05

### Added
- Support for `BinaryMethodCall` (tag `0x15`) and `BinaryMethodReturn` (tag `0x16`), including `MessageFlags` and `ValueWithCode`.
- Typed `BinaryArrayType` enum replacing the raw `u8` `binary_array_type_enum` field.
- Structured `Error` variants replacing `Error::Custom(String)`.
- Optional Cargo feature flags: `serde` and `interleaved` (both enabled by default).
- Ergonomic helpers: `Decoder::position()`, `Decoder::libraries()`, `Decoder::into_inner()`, `Decoder::decode_all()`, `Encoder::encode_all()`, `Encoder::flush()`, `Encoder::into_inner()`, `decode_all()`, and `encode_all()`.
- `PartialEq` derives across all record types and `Record::record_type()` / `PrimitiveValue::primitive_type()`.
- Comprehensive integration test suite, doc-tests, and GitHub Actions CI workflow (`fmt`, `clippy`, `test`, `doc`).

### Fixed
- **MS-NRBF §2.3.1.2 (`BinaryType::PrimitiveArray`)**: Read and write the required `PrimitiveType` byte in `AdditionalTypeInfo` for primitive array fields and jagged primitive arrays.
- **MS-NRBF §2.1.1.7 (`PrimitiveType::Decimal`)**: Decode and encode `Decimal` as a `LengthPrefixedString` instead of 16 raw hex bytes, removing the `hex` dependency.
- **MS-NRBF §2.1.1.1 (`PrimitiveType::Char`)**: Decode and encode `Char` as variable-length UTF-8 instead of a single byte.
- **Lossless null runs**: Preserve `ObjectNull`, `ObjectNullMultiple256`, and `ObjectNullMultiple` records inside array `element_values` for exact byte-for-byte round-trips.
- **Safety & DoS hardening**: Reject zero-count null runs (previously an infinite loop), null runs exceeding array length, negative lengths/ranks, dimension overflow, 7-bit varint overflow, and cap upfront allocations on untrusted length prefixes.
- **I/O error handling**: Propagate non-EOF `std::io::Error`s from `Decoder::decode_next()` instead of treating them as EOF.
- **Interleaved JSON**: Eliminate all `.unwrap()` panics and unchecked indexing; return `Result<Vec<Record>>` from `from_interleaved`.

### Breaking Changes (from `0.1.1`)
- `from_interleaved` now takes `&Value` and returns `Result<Vec<Record>>` instead of `Vec<Record>`.
- Interleaved class objects now store `library_id` under `$library_id` so real fields named `library_id` do not collide with metadata.
- `Decoder.offset` and `Decoder.library_registry` are now private with `Decoder::position()` and `Decoder::libraries()` accessors.
- `BinaryArray.binary_array_type_enum: u8` is now `BinaryArray.binary_array_type: BinaryArrayType`, and redundant `ClassInfo.member_count`, `BinaryArray.rank`, and `ArraySinglePrimitive.length` fields were removed (derived from their `Vec` lengths).
- `ArraySingleObject`, `ArraySingleString`, and `BinaryArray` now retain `ObjectNull`, `ObjectNullMultiple256`, and `ObjectNullMultiple` records in `element_values` instead of expanding them into `PrimitiveValue::Null`.
- `Error::Custom` and `Error::InvalidStringLength` were replaced with structured `Error` variants.
- `PrimitiveValue::Decimal` stores the MS-NRBF decimal string (e.g. `"19.99"`) rather than a 32-character hex string.

## [0.1.1] - 2026-01-03

- Initial published release with MS-NRBF decoding, encoding, and interleaved JSON helpers.
