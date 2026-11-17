use crate::inspection::{Report, error};
use quick_xml::events::{BytesStart, Event};
pub(super) const OFFICE: &[u8] = b"urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const META: &[u8] = b"urn:oasis:names:tc:opendocument:xmlns:meta:1.0";
const DC: &[u8] = b"http://purl.org/dc/elements/1.1/";

pub(super) struct Frame {
    pub ns: Vec<u8>,
    pub name: Vec<u8>,
    pub text: String,
    pub child: bool,
}

pub(super) fn guard(tag: &BytesStart<'_>, ns: &[u8], report: &mut Report) -> std::io::Result<()> {
    if ns == b"http://www.w3.org/2000/09/xmldsig#" {
        report.blocked = Some("marks.protected");
    }
    for attribute in tag.attributes() {
        let attribute = attribute.map_err(|_| error("marks.xml"))?;
        let name = attribute.key.local_name();
        let value = attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|_| error("marks.xml"))?;
        if name.as_ref() == b"mimetype" && value != "application/vnd.oasis.opendocument.text" {
            return Err(error("marks.unsupported"));
        }
        if (name.as_ref() == b"protected" && value != "false")
            || (name.as_ref().starts_with(b"protection-key") && !value.is_empty())
        {
            report.blocked = Some("marks.protected");
        }
    }
    Ok(())
}

pub(super) fn finish(
    frame: Frame,
    parent: Option<&Frame>,
    report: &mut Report,
) -> std::io::Result<()> {
    if !frame.child
        && (frame.ns == DC || frame.ns == META)
        && parent.is_some_and(|parent| parent.ns == OFFICE && parent.name == b"meta")
    {
        if report.metadata.len() == 128 {
            return Err(error("marks.limit"));
        }
        let local = String::from_utf8(frame.name).map_err(|_| error("marks.xml"))?;
        let name = format!("{}:{local}", if frame.ns == DC { "dc" } else { "meta" });
        report.metadata.push((name, frame.text));
    }
    Ok(())
}

pub(super) fn characters(event: Event<'_>) -> std::io::Result<Option<String>> {
    let text = match event {
        Event::Text(text) => text.decode().map_err(|_| error("marks.xml"))?.into_owned(),
        Event::CData(text) => text.decode().map_err(|_| error("marks.xml"))?.into_owned(),
        Event::GeneralRef(reference) => match reference
            .resolve_char_ref()
            .map_err(|_| error("marks.xml"))?
        {
            Some(ch) if !ch.is_control() || matches!(ch, '\t' | '\r' | '\n') => ch.to_string(),
            Some(_) => return Err(error("marks.xml")),
            None => match reference.decode().map_err(|_| error("marks.xml"))?.as_ref() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "apos" => "'",
                "quot" => "\"",
                _ => return Err(error("marks.xml")),
            }
            .to_owned(),
        },
        _ => return Ok(None),
    };
    Ok(Some(text))
}
