# nrbf-parser

[![Crates.io](https://img.shields.io/crates/v/nrbf-parser.svg)](https://crates.io/crates/nrbf-parser)
[![Documentation](https://docs.rs/nrbf-parser/badge.svg)](https://docs.rs/nrbf-parser)
[![CI](https://github.com/driedpampas/nrbf-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/driedpampas/nrbf-parser/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSES/GPL-3.0-or-later.txt)

A Rust parser and encoder for [MS-NRBF](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-nrbf/) (Microsoft .NET Remoting Binary Format) streams, commonly used by `.NET` `BinaryFormatter` and Unity save/metadata files.

## Features

- **Full MS-NRBF Record Coverage**: Decodes and encodes all 20 MS-NRBF record types — headers, libraries, classes (`ClassWithMembersAndTypes`, `SystemClassWithMembersAndTypes`, `ClassWithMembers`, `SystemClassWithMembers`, `ClassWithId`), strings, arrays (`BinaryArray`, `ArraySinglePrimitive`, `ArraySingleObject`, `ArraySingleString`), null runs (`ObjectNull`, `ObjectNullMultiple256`, `ObjectNullMultiple`), method records (`BinaryMethodCall`, `BinaryMethodReturn`), and all primitive types (including UTF-8 `Char` and string-encoded `Decimal`).
- **Lossless Round-Trip**: Preserves wire-level structure (including compressed null runs) for exact byte-for-byte re-encoding.
- **Safe on Untrusted Input**: Validates lengths, ranks, null runs, varints, UTF-8 sequences, and nesting depth (`Decoder::with_max_depth`, default `128`) with bounded upfront allocations and zero panics.
- **High Throughput**: Packed `PrimitiveArray` storage with bulk chunked I/O and zero-allocation schema reuse (`Arc`-backed metadata registry).
- **JSON & Interleaved JSON**: Optional `serde` derives and an `interleaved` module that pairs class field names directly with their values for human-readable editing.

## Installation

```bash
cargo add nrbf-parser
```

Or in `Cargo.toml` without `serde` / `serde_json`:

```toml
[dependencies]
nrbf-parser = { version = "0.3", default-features = false }
```

### Cargo Features

| Feature | Default | Description |
| :--- | :---: | :--- |
| `serde` | Yes | Derives `Serialize` and `Deserialize` on all record types. |
| `interleaved` | Yes | Enables `nrbf_parser::interleaved` (`to_interleaved` / `from_interleaved`) using `serde_json` with key order preservation. |

## Usage

### Decoding and Re-encoding a Stream

```rust
use nrbf_parser::{decode_all, encode_all};
use std::fs::File;
use std::io::{BufReader, BufWriter};

fn round_trip(input: &str, output: &str) -> nrbf_parser::Result<()> {
    let records = decode_all(BufReader::new(File::open(input)?))?;
    encode_all(BufWriter::new(File::create(output)?), &records)?;
    Ok(())
}
```

### Editing with Interleaved JSON

```rust
use nrbf_parser::{decode_all, encode_all};
use nrbf_parser::interleaved::{from_interleaved, to_interleaved};

fn edit_interleaved(bytes: &[u8]) -> nrbf_parser::Result<Vec<u8>> {
    let records = decode_all(bytes)?;
    let mut json = to_interleaved(&records);

    // Mutate fields directly on the JSON objects under `json`, then convert back:
    let updated_records = from_interleaved(&json)?;

    let mut out = Vec::new();
    encode_all(&mut out, &updated_records)?;
    Ok(out)
}
```

## Examples & Benchmarks

- `cargo run --example parse_meta -- <file> [output.json]`: Decodes an NRBF file and writes the records as JSON.
- `cargo run --example round_trip -- <file>`: Verifies byte-for-byte identical reconstruction via direct encoding, `serde_json`, and `interleaved` JSON.
- `cargo bench`: Runs the Criterion benchmark suite (`benches/nrbf_bench.rs`).

Representative Criterion throughput on an x86_64 Linux laptop (`v0.3.0`):

| Workload | Decode | Encode |
| :--- | ---: | ---: |
| `byte_array_100k` (`ArraySinglePrimitive`) | ~45.6 GiB/s | ~50.2 GiB/s |
| `int32_array_100k` (`ArraySinglePrimitive`) | ~31.0 GiB/s | ~48.4 GiB/s |
| `class_graph_1k` (`ClassWithId` graph) | ~260 MiB/s | ~2.11 GiB/s |
| `string_array_5k` (`ArraySingleString`) | ~259 MiB/s | ~3.04 GiB/s |

## Limitations

- `ClassWithMembers` and `SystemClassWithMembers` omit `MemberTypeInfo` on the wire (MS-NRBF assumes external receiver type reflection). Without external schemas, their members are decoded as self-describing records.

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for release notes and breaking changes from `0.1.1`.

## License

Licensed under the GNU General Public License v3.0 or later ([GPL-3.0-or-later](LICENSES/GPL-3.0-or-later.txt)) by `driedpampas@proton.me`.
