//! Local evidence, never an authorship detector.
mod classify;
mod binary;
mod file;
mod paths;
mod preview;
mod worker;
#[cfg(windows)]
mod job;
#[cfg(test)]
mod safety_tests;
#[cfg(test)]
mod tests;
mod xml;
#[cfg(test)]
mod xml_tests;
#[cfg(test)]
mod binary_tests;

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub enum Kind {
    Hidden,
    Bidi,
    Space,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Finding {
    pub kind: Kind,
    pub code: char,
    pub byte: usize,
    pub line: usize,
    pub column: usize,
    pub node: usize,
    pub editable: bool,
    pub context: String,
    #[serde(default)]
    pub location: Option<String>,
}

pub struct Report {
    pub findings: Vec<Finding>,
    pub metadata: Vec<(String, String)>,
    pub total: usize,
    pub format: &'static str,
    pub blocked: Option<&'static str>,
    pub path: Option<std::path::PathBuf>,
    original: String,
    binary: Option<binary::Binary>,
}

pub const LIMIT: usize = 1024 * 1024;
pub const FINDINGS: usize = 4096;

pub fn text(source: String) -> std::io::Result<Report> {
    if source.len() > LIMIT {
        return Err(error("marks.limit"));
    }
    let mut report = Report {
        findings: Vec::new(),
        metadata: Vec::new(),
        total: 0,
        format: "selection",
        blocked: Some("marks.selection_only"),
        path: None,
        original: source,
        binary: None,
    };
    report.scan()?;
    Ok(report)
}

impl Report {
    pub fn source_preview(&self) -> String {
        visible(self.binary.as_ref().map_or(&self.original, |b| &b.details.body), 8192)
    }
    fn scan(&mut self) -> std::io::Result<()> {
        classify::scan(self, &self.original.clone(), 0)
    }
    pub fn percentage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.findings.len() as f64 * 100.0 / self.total as f64
        }
    }
}

pub fn visible(source: &str, limit: usize) -> String {
    let mut shown = String::new();
    for (index, ch) in source.chars().enumerate() {
        if index == limit {
            shown.push('…');
            break;
        }
        if classify::kind(ch).is_some() || ch.is_control() {
            shown.push_str(&format!("⟦U+{:04X}⟧", ch as u32));
            if ch == '\n' {
                shown.push('\n');
            }
        } else {
            shown.push(ch);
        }
    }
    shown
}

fn error(key: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, key)
}

pub use file::inspect;
pub use file::inspect_cancellable;
pub use binary::{Property, Detection};
