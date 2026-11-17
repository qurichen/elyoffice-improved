//! Document properties, separate from body content.

use crate::{Doc, Worker};
use std::io;

pub const READ: &str = ".uno:ExtractDocumentStructure?filter=docprops";
pub const FIELDS: [&str; 10] = [
    "Title",
    "Subject",
    "Author",
    "Description",
    "Keywords",
    "CreationDate",
    "ModificationDate",
    "ModifiedBy",
    "EditingDuration",
    "EditingCycles",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Metadata {
    pub values: [String; 10],
    pub generator: String,
}

impl Metadata {
    pub fn parse(json: &str) -> io::Result<Self> {
        let root: serde_json::Value = serde_json::from_str(json).map_err(io::Error::other)?;
        let props = &root["DocStructure"]["DocumentProperties"];
        let mut values = std::array::from_fn(|_| String::new());
        for (index, name) in FIELDS.iter().enumerate() {
            values[index] = match *name {
                "Keywords" => props[name]
                    .as_array()
                    .ok_or_else(invalid)?
                    .iter()
                    .map(|item| item.as_str().ok_or_else(invalid))
                    .collect::<io::Result<Vec<_>>>()?
                    .join(", "),
                "EditingDuration" | "EditingCycles" => {
                    props[name].as_u64().ok_or_else(invalid)?.to_string()
                }
                _ => props[name].as_str().ok_or_else(invalid)?.to_string(),
            };
        }
        Ok(Self {
            values,
            generator: props["Generator"].as_str().ok_or_else(invalid)?.to_string(),
        })
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid document metadata")
}

pub fn validate(name: &str, value: &str) -> io::Result<()> {
    if !FIELDS.contains(&name) || value.len() > 16384 || value.contains('\0') {
        return Err(invalid());
    }
    match name {
        "EditingDuration" | "EditingCycles" => {
            let number: u32 = value.parse().map_err(|_| invalid())?;
            let max = if name == "EditingCycles" {
                32767
            } else {
                i32::MAX as u32
            };
            if number > max || !value.bytes().all(|c| c.is_ascii_digit()) {
                return Err(invalid());
            }
        }
        "CreationDate" | "ModificationDate" if !value.is_empty() => {
            // ISO UTC, whole seconds.
            let b = value.as_bytes();
            if b.len() != 20
                || b[4] != b'-'
                || b[7] != b'-'
                || b[10] != b'T'
                || b[13] != b':'
                || b[16] != b':'
                || b[19] != b'Z'
                || b.iter()
                    .enumerate()
                    .any(|(i, c)| ![4, 7, 10, 13, 16, 19].contains(&i) && !c.is_ascii_digit())
            {
                return Err(invalid());
            }
            let num = |a, b| value[a..b].parse::<u32>().expect("checked digits");
            let (y, m, d, h, min, s) = (
                num(0, 4),
                num(5, 7),
                num(8, 10),
                num(11, 13),
                num(14, 16),
                num(17, 19),
            );
            let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
            let days = match m {
                2 => {
                    if leap {
                        29
                    } else {
                        28
                    }
                }
                4 | 6 | 9 | 11 => 30,
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                _ => 0,
            };
            if y == 0 || d == 0 || d > days || h > 23 || min > 59 || s > 59 {
                return Err(invalid());
            }
        }
        _ => {}
    }
    Ok(())
}

impl Worker {
    pub fn metadata(&mut self, doc: &Doc) -> io::Result<Metadata> {
        Metadata::parse(&self.values(doc, READ)?)
    }

    /// A timed insertion keeps its original context.
    pub fn type_at(&mut self, at: &Doc, text: &str) -> io::Result<Doc> {
        if text.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "empty timed text",
            ));
        }
        if text == "\n" {
            self.run_all_at(at, &[("edit.paragraph", &[])])?;
        } else {
            self.run_all_at(at, &[("edit.text", &[text])])?;
        }
        self.now(at)
    }
}
