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

//! A streaming parser and encoder for the Microsoft .NET Remoting Binary Format
//! ([MS-NRBF](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-nrbf/)).
//!
//! # Example
//!
//! ```rust
//! use nrbf_parser::{Decoder, Encoder, Record};
//! use nrbf_parser::records::SerializationHeader;
//!
//! let records = vec![
//!     Record::SerializationHeader(SerializationHeader {
//!         root_id: 1,
//!         header_id: -1,
//!         major_version: 1,
//!         minor_version: 0,
//!     }),
//!     Record::BinaryObjectString {
//!         object_id: 1,
//!         value: "hello".to_string(),
//!     },
//!     Record::MessageEnd,
//! ];
//!
//! let mut bytes = Vec::new();
//! let mut encoder = Encoder::new(&mut bytes);
//! encoder.encode_all(&records)?;
//!
//! let mut decoder = Decoder::new(bytes.as_slice());
//! let decoded = decoder.decode_all()?;
//! assert_eq!(decoded, records);
//! # Ok::<(), nrbf_parser::Error>(())
//! ```

pub mod decoder;
pub mod encoder;
pub mod error;
#[cfg(feature = "interleaved")]
pub mod interleaved;
pub mod records;

pub use decoder::Decoder;
pub use encoder::Encoder;
pub use error::{Error, Result};
pub use records::Record;

use std::io::{Read, Write};

/// Returns a streaming iterator over the records in an MS-NRBF reader.
///
/// The iterator stops after clean EOF or after yielding the first error.
pub fn parse<R: Read>(reader: R) -> impl Iterator<Item = Result<Record>> {
    let mut decoder = Decoder::new(reader);
    let mut failed = false;

    std::iter::from_fn(move || {
        if failed {
            return None;
        }
        match decoder.decode_next() {
            Ok(Some(record)) => Some(Ok(record)),
            Ok(None) => None,
            Err(err) => {
                failed = true;
                Some(Err(err))
            }
        }
    })
}

/// Decodes all records from `reader` until [`Record::MessageEnd`] or EOF.
pub fn decode_all<R: Read>(reader: R) -> Result<Vec<Record>> {
    Decoder::new(reader).decode_all()
}

/// Encodes `records` into `writer` and flushes it.
pub fn encode_all<'a, W: Write>(
    writer: W,
    records: impl IntoIterator<Item = &'a Record>,
) -> Result<()> {
    let mut encoder = Encoder::new(writer);
    encoder.encode_all(records)?;
    encoder.flush()
}
