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

use nrbf_parser::interleaved::{from_interleaved, to_interleaved};
use nrbf_parser::{Decoder, Encoder, Record};
use std::env;

fn verify_bytes(label: &str, original: &[u8], reconstructed: &[u8]) -> bool {
    if original == reconstructed {
        println!(
            "PASS [{label}]: byte-for-byte identical ({} bytes)",
            original.len()
        );
        return true;
    }

    eprintln!(
        "FAIL [{label}]: original {} bytes vs reconstructed {} bytes",
        original.len(),
        reconstructed.len()
    );
    if let Some(pos) = original
        .iter()
        .zip(reconstructed.iter())
        .position(|(a, b)| a != b)
    {
        eprintln!(
            "  first difference at offset 0x{pos:x}: original 0x{:02x}, reconstructed 0x{:02x}",
            original[pos], reconstructed[pos]
        );
    }
    false
}

fn encode_to_vec(records: &[Record]) -> nrbf_parser::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out);
    encoder.encode_all(records)?;
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <nrbf_file>", args[0]);
        std::process::exit(1);
    }

    let original = std::fs::read(&args[1])?;
    let mut decoder = Decoder::new(original.as_slice());
    let records = decoder.decode_all()?;
    let consumed = &original[..decoder.position()];
    println!(
        "Parsed {} records ({} bytes).",
        records.len(),
        consumed.len()
    );

    let direct_bytes = encode_to_vec(&records)?;
    let direct_ok = verify_bytes("direct", consumed, &direct_bytes);

    let json = serde_json::to_string(&records)?;
    let from_json: Vec<Record> = serde_json::from_str(&json)?;
    let json_bytes = encode_to_vec(&from_json)?;
    let json_ok = verify_bytes("serde_json", consumed, &json_bytes);

    let interleaved = to_interleaved(&records);
    let from_int = from_interleaved(&interleaved)?;
    let int_bytes = encode_to_vec(&from_int)?;
    let int_ok = verify_bytes("interleaved", consumed, &int_bytes);

    if !(direct_ok && json_ok && int_ok) {
        std::process::exit(1);
    }

    Ok(())
}
