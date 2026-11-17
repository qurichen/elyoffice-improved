use super::{Finding, Report, error, paths::Guard, worker};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{io::{self, Read, Seek, Write}, path::Path, sync::atomic::{AtomicBool, Ordering}};

const LIMIT: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub struct Property {
    pub id: String,
    pub name: String,
    pub value: String,
    pub position: String,
    pub editable: bool,
    pub basis: String,
    pub impact: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Detection {
    pub method: String,
    pub status: String,
    pub reason: String,
    #[serde(default)]
    pub metrics: Value,
    #[serde(flatten)]
    pub details: serde_json::Map<String, Value>,
}

#[derive(Deserialize)]
pub(super) struct Details {
    pub body: String,
    pub findings: Vec<Finding>,
    pub properties: Vec<Property>,
    pub total: usize,
    pub blocked: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub coverage: Vec<String>,
    #[serde(default)]
    pub detections: Vec<Detection>,
}

pub(super) struct Binary {
    pub details: Details,
    pub original: Vec<u8>,
    ids: Vec<String>,
}

fn bytes(file: &mut std::fs::File) -> io::Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT { return Err(error("marks.limit")); }
    Ok(bytes)
}

fn blocked(reason: &str) -> io::Result<&'static str> {
    match reason {
        "marks.password" => Ok("marks.password"),
        "marks.signed" => Ok("marks.signed"),
        "marks.protected" => Ok("marks.protected"),
        "marks.provenance" => Ok("marks.provenance"),
        "marks.image_readonly" => Ok("marks.image_readonly"),
        _ => Err(error("marks.protocol")),
    }
}

pub(super) fn inspect(path: &Path, format: &'static str, cancelled: &AtomicBool) -> io::Result<Report> {
    let (_guard, mut file) = Guard::source(path)?;
    let data = bytes(&mut file)?;
    let response = worker::run(json!({"action":"inspect", "format":format, "data":STANDARD.encode(&data)}), cancelled)?;
    let value = response["report"].clone();
    let mut ids: Vec<_> = value["findings"].as_array().ok_or_else(|| error("marks.protocol"))?
        .iter().map(|x| x["id"].as_str().map(str::to_string).ok_or_else(|| error("marks.protocol"))).collect::<io::Result<_>>()?;
    let details: Details = serde_json::from_value(value).map_err(|_| error("marks.protocol"))?;
    if details.findings.len() > 4096 || details.properties.len() > 256 { return Err(error("marks.limit")); }
    ids.extend(details.properties.iter().map(|p| p.id.clone()));
    if bytes(&mut file)? != data { return Err(error("marks.changed")); }
    let mut findings = details.findings.clone();
    let guarded = details.blocked.as_deref().map(blocked).transpose()?.or_else(|| {
        super::file::protected(path, format, &file).then_some("marks.protected")
    });
    if guarded.is_some() { for finding in &mut findings { finding.editable = false; } }
    Ok(Report {
        findings, metadata: Vec::new(), total: details.total, format, blocked: guarded,
        path: Some(std::fs::canonicalize(path)?), original: String::new(),
        binary: Some(Binary { details, original: data, ids }),
    })
}

impl Report {
    pub fn properties(&self) -> &[Property] {
        self.binary.as_ref().map_or(&[], |b| &b.details.properties)
    }
    pub fn detections(&self) -> &[Detection] {
        self.binary.as_ref().map_or(&[], |b| &b.details.detections)
    }
    pub fn coverage(&self) -> &[String] {
        self.binary.as_ref().map_or(&[], |b| &b.details.coverage)
    }
    pub fn notes(&self) -> &[String] {
        self.binary.as_ref().map_or(&[], |b| &b.details.notes)
    }
    pub fn can_clean(&self, index: usize) -> bool {
        self.blocked.is_none() && if index < self.findings.len() {
            self.findings[index].editable
        } else { self.properties().get(index - self.findings.len()).is_some_and(|p| p.editable) }
    }
    fn binary_request(&self, action: &str, selected: &[usize], cancelled: &AtomicBool) -> io::Result<Value> {
        let binary = self.binary.as_ref().ok_or_else(|| error("marks.unsupported"))?;
        if let Some(reason) = self.blocked { return Err(error(reason)); }
        let mut ids = Vec::new();
        for &index in selected {
            if !self.can_clean(index) || ids.contains(&binary.ids[index]) { return Err(error("marks.invalid_selection")); }
            ids.push(binary.ids[index].clone());
        }
        worker::run(json!({"action":action,"format":self.format,"data":STANDARD.encode(&binary.original),"selected":ids}), cancelled)
    }
    pub fn preview_description(&self, selected: &[usize], cancelled: &AtomicBool) -> io::Result<String> {
        if self.binary.is_some() {
            return self.binary_request("preview", selected, cancelled)?["preview"].as_str()
                .map(str::to_string).ok_or_else(|| error("marks.protocol"));
        }
        let bytes = self.preview(selected)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| error("marks.encoding"))?;
        Ok(super::visible(text, 8192))
    }
    pub(super) fn binary_preview(&self, selected: &[usize], cancelled: &AtomicBool) -> io::Result<Vec<u8>> {
        let response = self.binary_request("clean", selected, cancelled)?;
        STANDARD.decode(response["data"].as_str().ok_or_else(|| error("marks.protocol"))?)
            .map_err(|_| error("marks.protocol"))
    }
    pub fn detect(&self, family: &str, options: Value, cancelled: &AtomicBool) -> io::Result<Detection> {
        let mut options = options;
        if family == "text" {
            options["text"] = json!(self.binary.as_ref().map_or(&self.original, |b| &b.details.body));
        }
        let data = self.binary.as_ref().map_or_else(String::new, |b| STANDARD.encode(&b.original));
        let response = worker::run(json!({"action":"detect","family":family,"options":options,"data":data}), cancelled)?;
        serde_json::from_value(response["detection"].clone()).map_err(|_| error("marks.protocol"))
    }
    pub(super) fn binary_export(&self, target: &Path, selected: &[usize], cancelled: &AtomicBool) -> io::Result<()> {
        let check = || if cancelled.load(Ordering::Acquire) { Err(io::Error::new(io::ErrorKind::Interrupted,"marks.cancelled")) } else { Ok(()) };
        check()?;
        let source = self.path.as_ref().ok_or_else(|| error("marks.selection_only"))?;
        let binary = self.binary.as_ref().ok_or_else(|| error("marks.unsupported"))?;
        let (_source_guard, mut source_file) = Guard::source(source)?;
        if super::file::protected(source, self.format, &source_file) { return Err(error("marks.protected")); }
        let target_guard = Guard::target(target)?;
        if crate::same_file(source, &target_guard.path)? { return Err(error("marks.original")); }
        if !target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(self.format)) { return Err(error("marks.unsupported")); }
        if bytes(&mut source_file)? != binary.original { return Err(error("marks.changed")); }
        let output = self.binary_preview(selected, cancelled)?;
        if output.len() > LIMIT { return Err(error("marks.limit")); }
        crate::recovery::publish_copy(&target_guard.path, |file| {
            for chunk in output.chunks(65536) { check()?; file.write_all(chunk)?; }
            file.sync_all()?;
            if bytes(file)? != output { return Err(error("marks.verify")); }
            if bytes(&mut source_file)? != binary.original { return Err(error("marks.changed")); }
            check()
        })?;
        let (_target_guard, mut target_file) = Guard::source(&target_guard.path)?;
        if bytes(&mut target_file)? != output { return Err(error("marks.verify")); }
        Ok(())
    }
}
