//! Explicit inspection and preview; publication requires --confirm.
use ely_files::inspection::{self, Kind};
use std::{io, path::PathBuf};

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "file_marks FILE [--select 1,2] [--output NEW.txt --confirm]; owned/authorised files only",
    )
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let source = PathBuf::from(args.next().ok_or_else(invalid)?);
    let (mut selected, mut output, mut confirmed) = (Vec::new(), None, false);
    while let Some(option) = args.next() {
        match option.as_str() {
            "--select" => {
                for id in args.next().ok_or_else(invalid)?.split(',') {
                    selected.push(
                        id.parse::<usize>()
                            .ok()
                            .and_then(|id| id.checked_sub(1))
                            .ok_or_else(invalid)?,
                    );
                }
            }
            "--output" => output = Some(PathBuf::from(args.next().ok_or_else(invalid)?)),
            "--confirm" => confirmed = true,
            _ => return Err(invalid()),
        }
    }
    let report = inspection::inspect(&source)?;
    let findings: Vec<_> = report.findings.iter().enumerate().map(|(id, hit)| {
        let (kind, effect) = match hit.kind {
            Kind::Hidden => ("hidden_or_formatting", "may affect shaping, wrapping or emoji"),
            Kind::Bidi => ("bidirectional_control", "may affect reading order; legitimate RTL use"),
            Kind::Space => ("special_space", "may affect width and nonbreaking layout"),
        };
        serde_json::json!({"id": id + 1, "codepoint": format!("U+{:04X}", hit.code as u32),
            "kind": kind, "byte_zero_based": hit.byte, "line": hit.line, "column_unicode": hit.column,
            "xml_fragment": hit.node, "can_clean": hit.editable, "selected_by_default": false,
            "effect": effect, "basis": "exact code point in documented Unicode rule list; not authorship evidence",
            "position":hit.location, "context": inspection::visible(&hit.context, 16)})
    }).collect();
    let metadata: Vec<_> = report.metadata.iter().map(|(name, value)| {
        let (location, basis) = if matches!(name.as_str(), "marks.meta.encoding" | "marks.meta.embedded") {
            ("file header/format".to_string(), "verified UTF-8 bytes or TXT format definition")
        } else if name.starts_with("marks.meta.") {
            ("filesystem property".into(), "OS metadata() return value")
        } else { (format!("office:meta/{name}"), "resolved Dublin Core/ODF namespace and decoded XML text") };
        serde_json::json!({"kind": "metadata", "field": name, "value": inspection::visible(value, 256),
            "position": location, "basis": basis, "effect": "may expose properties, author or origin; no inference or automatic removal",
            "editable": false})
    }).collect();
    let properties: Vec<_> = report.properties().iter().enumerate().map(|(id,p)| {
        serde_json::json!({"id":report.findings.len()+id+1,"field":p.name,"value":p.value,
            "position":p.position,"basis":p.basis,"effect":p.impact,"editable":report.can_clean(report.findings.len()+id)})
    }).collect();
    let preview = if selected.is_empty() {
        None
    } else {
        Some(report.preview_description(&selected, &std::sync::atomic::AtomicBool::new(false))?)
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "format": report.format, "blocked": report.blocked, "text_codepoints": report.total,
            "observed_percentage": report.percentage(), "findings": findings, "metadata": metadata,
            "before": report.source_preview(), "after": preview,
            "properties":properties, "coverage":report.coverage(), "notes":report.notes(),
            "detectors":"Use the ElyDoc scheme tab with explicit key or expected payload; missing parameters mean unable",
            "disclaimer": "Observed characters are not proof of AI origin or detector-evasion probability"
        }))?
    );
    if let Some(output) = output {
        if !confirmed {
            return Err(invalid());
        }
        report.export_copy(&output, &selected)?;
        println!("New copy saved and reopened; original unchanged.");
    } else if confirmed {
        return Err(invalid());
    }
    Ok(())
}
