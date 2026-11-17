use super::{LIMIT, Report, error};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    time::UNIX_EPOCH,
};

pub(super) fn protected(path: &Path, format: &str, file: &fs::File) -> bool {
    let Ok(metadata) = file.metadata() else { return true; };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if metadata.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_ENCRYPTED != 0 { return true; }
    }
    metadata.permissions().readonly() || ["sig", "asc", "p7s"].iter().any(|ext| {
        [path.with_extension(ext), path.with_extension(format!("{format}.{ext}"))].iter()
            .any(|candidate| candidate.try_exists().unwrap_or(true))
    })
}

pub(super) fn read(path: &Path) -> io::Result<String> {
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(error("marks.unsupported"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(error("marks.limit"));
    }
    let source = String::from_utf8(bytes).map_err(|_| error("marks.encoding"))?;
    if source.contains('\0') {
        return Err(error("marks.encoding"));
    }
    Ok(source)
}

pub fn inspect(path: &Path) -> io::Result<Report> {
    inspect_cancellable(path, &std::sync::atomic::AtomicBool::new(false))
}

pub fn inspect_cancellable(path: &Path, cancelled: &std::sync::atomic::AtomicBool) -> io::Result<Report> {
    let format = match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("txt") => "txt",
        Some("fodt") => "fodt",
        Some("docx") => return super::binary::inspect(path, "docx", cancelled),
        Some("odt") => return super::binary::inspect(path, "odt", cancelled),
        Some("pdf") => return super::binary::inspect(path, "pdf", cancelled),
        Some("png") => return super::binary::inspect(path, "png", cancelled),
        Some("jpg" | "jpeg") => return super::binary::inspect(path, "jpg", cancelled),
        Some("webp") => return super::binary::inspect(path, "webp", cancelled),
        _ => return Err(error("marks.unsupported")),
    };
    let (_guard, _source) = super::paths::Guard::source(path)?;
    let source = read(path)?;
    if format == "txt"
        && source
            .trim_start_matches('\u{FEFF}')
            .trim_start()
            .starts_with(['<', '{', '['])
    {
        return Err(error("marks.structured"));
    }
    let metadata = fs::metadata(path)?;
    #[cfg(windows)]
    let encrypted = {
        use std::os::windows::fs::MetadataExt as _;
        metadata.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_ENCRYPTED
            != 0
    };
    #[cfg(not(windows))]
    let encrypted = false;
    let markers = source.to_ascii_lowercase();
    let guarded = metadata.permissions().readonly()
        || encrypted
        || markers.contains("-----begin ")
        || markers.contains("multipart/signed")
        || markers.contains("application/pkcs7")
        || markers.contains("application/x-pkcs7")
        || ["sig", "asc", "p7s"]
            .iter()
            .any(|ext| path.with_extension(ext).exists())
        || ["sig", "asc", "p7s"]
            .iter()
            .any(|ext| path.with_extension(format!("{format}.{ext}")).exists());
    let blocked = if guarded {
        Some("marks.protected")
    } else if format == "fodt" {
        Some("marks.fodt_readonly")
    } else {
        None
    };
    let encoding = if source.starts_with('\u{FEFF}') {
        "UTF-8 BOM"
    } else {
        "UTF-8"
    };
    let mut report = Report {
        findings: Vec::new(),
        metadata: vec![
            ("marks.meta.encoding".into(), encoding.into()),
            ("marks.meta.size".into(), metadata.len().to_string()),
            (
                "marks.meta.readonly".into(),
                metadata.permissions().readonly().to_string(),
            ),
        ],
        total: 0,
        format,
        blocked,
        path: Some(fs::canonicalize(path)?),
        original: source,
        binary: None,
    };
    for (name, value) in [
        ("marks.meta.created", metadata.created()),
        ("marks.meta.modified", metadata.modified()),
    ] {
        let value = value
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|time| time.as_secs().to_string())
            .unwrap_or_else(|| "marks.unavailable".into());
        report.metadata.push((name.into(), value));
    }
    if format == "fodt" {
        super::xml::inspect(&mut report)?;
    } else {
        report
            .metadata
            .push(("marks.meta.embedded".into(), "marks.meta.none".into()));
        report.scan()?;
    }
    if read(path)? != report.original {
        return Err(error("marks.changed"));
    }
    Ok(report)
}
