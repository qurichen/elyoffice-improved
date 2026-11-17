use std::{io::{self, Read, Write}, path::PathBuf, process::{Command, Stdio}, sync::atomic::{AtomicBool, Ordering}, thread, time::{Duration, Instant}};
use serde_json::{Value, json};

const SCRIPTS: &[(&str, &str)] = &[
    ("worker.py", include_str!("../../../../scripts/file-marks/worker.py")),
    ("ely_marks.py", include_str!("../../../../scripts/file-marks/ely_marks.py")),
    ("marks_common.py", include_str!("../../../../scripts/file-marks/marks_common.py")),
    ("marks_package.py", include_str!("../../../../scripts/file-marks/marks_package.py")),
    ("marks_pdf.py", include_str!("../../../../scripts/file-marks/marks_pdf.py")),
    ("marks_picture.py", include_str!("../../../../scripts/file-marks/marks_picture.py")),
    ("marks_detectors.py", include_str!("../../../../scripts/file-marks/marks_detectors.py")),
    ("marks_kgw.py", include_str!("../../../../scripts/file-marks/marks_kgw.py")),
    ("marks_pixels.py", include_str!("../../../../scripts/file-marks/marks_pixels.py")),
];

fn python() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("ELY_MARKS_PYTHON") {
        let path = PathBuf::from(path);
        if path.is_absolute() && path.is_file() { return Ok(path); }
        return Err(super::error("marks.runtime"));
    }
    let settings = ely_platform::data_dir(ely_platform::AppId::Doc).map_err(io::Error::other)?.join("file-marks-runtime.json");
    if settings.is_file() {
        let bytes = std::fs::read(settings)?;
        if bytes.len() > 8192 { return Err(super::error("marks.runtime")); }
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| super::error("marks.runtime"))?;
        let path = value["python"].as_str().map(PathBuf::from).ok_or_else(|| super::error("marks.runtime"))?;
        if path.is_absolute() && path.is_file() { return Ok(path); }
    }
    Err(super::error("marks.runtime"))
}

pub(super) fn run(mut request: Value, cancelled: &AtomicBool) -> io::Result<Value> {
    if cancelled.load(Ordering::Acquire) { return Err(io::Error::new(io::ErrorKind::Interrupted, "marks.cancelled")); }
    request["protocol"] = json!(1);
    let bytes = serde_json::to_vec(&request).map_err(io::Error::other)?;
    if bytes.len() > 48 * 1024 * 1024 { return Err(super::error("marks.limit")); }
    let directory = tempfile::Builder::new().prefix("ely-marks-code-").tempdir()?;
    for (name, source) in SCRIPTS { std::fs::write(directory.path().join(name), source)?; }
    let mut command = Command::new(python()?);
    command.args(["-I", "-B", "-X", "utf8", "-c", "import sys,runpy;sys.path.insert(0,sys.argv[1]);runpy.run_module('worker',run_name='__main__')"])
        .arg(directory.path()).env("HF_HUB_OFFLINE", "1").env("TRANSFORMERS_OFFLINE", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1").env("OMP_NUM_THREADS", "2")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = command.spawn()?;
    #[cfg(windows)]
    let _job = match super::job::Job::attach(&child) {
        Ok(job) => job,
        Err(error) => { let _ = child.kill(); let _ = child.wait(); return Err(error); }
    };
    let mut input = child.stdin.take().expect("piped");
    let output = child.stdout.take().expect("piped");
    let writer = thread::spawn(move || input.write_all(&bytes));
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        output.take(96 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
        Ok::<_, io::Error>(bytes)
    });
    let started = Instant::now();
    let status = loop {
        if cancelled.load(Ordering::Acquire) || started.elapsed() > Duration::from_secs(90) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            return Err(if cancelled.load(Ordering::Acquire) { io::Error::new(io::ErrorKind::Interrupted, "marks.cancelled") } else { super::error("marks.timeout") });
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(error) => { let _ = child.kill(); let _ = child.wait(); let _ = writer.join(); let _ = reader.join(); return Err(error); }
        }
    };
    writer.join().map_err(|_| super::error("marks.backend_failed"))??;
    let output = reader.join().map_err(|_| super::error("marks.backend_failed"))??;
    if !status.success() || output.len() > 96 * 1024 * 1024 { return Err(super::error("marks.backend_failed")); }
    let value: Value = serde_json::from_slice(&output).map_err(|_| super::error("marks.protocol"))?;
    if value["protocol"] != 1 { return Err(super::error("marks.protocol")); }
    if value["ok"] != true {
        let reason = value["error"].as_str().filter(|s| s.starts_with("marks.") && s.len() < 64).unwrap_or("marks.backend_failed");
        return Err(io::Error::new(io::ErrorKind::InvalidData, reason.to_string()));
    }
    Ok(value)
}
