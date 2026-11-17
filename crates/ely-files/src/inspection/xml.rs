//! FODT is inspected, never rewritten.
mod parts;
use super::{Report, error};
use parts::{Frame, OFFICE};
use quick_xml::{NsReader, events::Event, name::ResolveResult};

pub(super) fn inspect(report: &mut Report) -> std::io::Result<()> {
    let source = report.original.clone();
    let mut reader = NsReader::from_str(&source);
    reader.config_mut().expand_empty_elements = true;
    let mut stack: Vec<Frame> = Vec::new();
    let (mut root, mut fragment) = (false, 0);
    loop {
        let offset = reader.buffer_position() as usize;
        let (ns, event) = reader
            .read_resolved_event()
            .map_err(|_| error("marks.xml"))?;
        let ns = match ns {
            ResolveResult::Bound(ns) => ns.as_ref().to_vec(),
            ResolveResult::Unbound => Vec::new(),
            ResolveResult::Unknown(_) => return Err(error("marks.xml")),
        };
        match event {
            Event::Start(tag) => {
                let name = tag.local_name().as_ref().to_vec();
                if stack.is_empty() {
                    if root || ns != OFFICE || name != b"document" {
                        return Err(error("marks.xml"));
                    }
                    root = true;
                }
                parts::guard(&tag, &ns, report)?;
                if stack.len() == 64 {
                    return Err(error("marks.limit"));
                }
                if let Some(parent) = stack.last_mut() {
                    parent.child = true;
                }
                let frame = Frame {
                    ns,
                    name,
                    text: String::new(),
                    child: false,
                };
                stack.push(frame);
            }
            Event::End(_) => {
                let frame = stack.pop().ok_or_else(|| error("marks.xml"))?;
                parts::finish(frame, stack.last(), report)?;
            }
            Event::DocType(_) => return Err(error("marks.xml")),
            Event::Decl(decl) => {
                if decl.version().map_err(|_| error("marks.xml"))?.as_ref() != b"1.0" {
                    return Err(error("marks.xml"));
                }
                if let Some(encoding) = decl.encoding() {
                    let encoding = encoding.map_err(|_| error("marks.encoding"))?;
                    if !encoding.eq_ignore_ascii_case(b"UTF-8") {
                        return Err(error("marks.encoding"));
                    }
                }
            }
            Event::Eof => {
                if !root || !stack.is_empty() {
                    return Err(error("marks.xml"));
                }
                return Ok(());
            }
            other => {
                let offset = offset
                    + if matches!(other, Event::CData(_)) {
                        9
                    } else {
                        0
                    };
                if let Some(text) = parts::characters(other)? {
                    if let Some(frame) = stack.last_mut() {
                        frame.text.push_str(&text);
                    } else if !text.trim().is_empty() {
                        return Err(error("marks.xml"));
                    }
                    fragment += 1;
                    let first = report.findings.len();
                    super::classify::scan(report, &text, fragment)?;
                    for hit in &mut report.findings[first..] {
                        hit.byte += offset;
                    }
                }
            }
        }
    }
}
