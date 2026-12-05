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

use nrbf_parser::Decoder;
use std::env;
use std::fs::File;
use std::io::BufReader;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <nrbf_file> [output_json]", args[0]);
        std::process::exit(1);
    }

    let file = File::open(&args[1])?;
    let mut decoder = Decoder::new(BufReader::new(file));
    let records = decoder.decode_all()?;

    let json = serde_json::to_string_pretty(&records)?;
    let output_path = args.get(2).map(String::as_str).unwrap_or("output.json");
    std::fs::write(output_path, json)?;

    println!(
        "Parsed {} records ({} bytes) and saved to {}",
        records.len(),
        decoder.position(),
        output_path
    );

    Ok(())
}
