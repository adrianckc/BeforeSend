//! Opt-in local pypdf process. Only stdio crosses the document boundary.
use crate::{Report, inspect, privacy_hints, read_source};
use std::{
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn extract(python: &Path, packages: &Path, data: Vec<u8>) -> Result<(String, bool), &'static str> {
    const FAILED: &str = "PDF extraction unavailable, malformed, unsupported or resource limited.";
    const LIMIT: &str = "PDF extraction resource limit reached.";
    if data.len() > 8 * 1024 * 1024 {
        return Err(LIMIT);
    }
    let mut cmd = Command::new(python);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args(["-I", "-S", "-B", "-c", include_str!("pdf_helper.py")])
        .arg(packages)
        .current_dir(python.parent().ok_or(FAILED)?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| FAILED)?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let writer = thread::spawn(move || stdin.write_all(&data));
    const CAP: usize = 512 * 1024;
    let reader = thread::spawn(move || {
        let mut buf = String::new();
        stdout
            .take((CAP + 1) as u64)
            .read_to_string(&mut buf)
            .map(|_| buf)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < Duration::from_secs(10) => {
                thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LIMIT);
            }
        }
    };
    match status.code() {
        Some(0 | 4) => {}
        Some(2) => return Err("Encrypted PDF. No text inspected."),
        Some(3) => return Err(LIMIT),
        Some(5) => return Err("PDF helper could not enforce its resource cap."),
        Some(6) => {
            return Err(
                "PDF helper requires the reviewed pypdf 7.4.2 package; unreviewed versions refused.",
            );
        }
        _ => return Err(FAILED),
    }
    writer.join().map_err(|_| FAILED)?.map_err(|_| FAILED)?;
    let text = reader.join().map_err(|_| FAILED)?.map_err(|_| FAILED)?;
    if text.len() > CAP {
        return Err(LIMIT);
    }
    Ok((text, status.code() == Some(4)))
}
pub fn scan(path: &Path, python: &Path, packages: &Path) -> Report {
    let Ok(bytes) = read_source(path) else {
        return crate::inspect_file(path);
    };
    let mut r = inspect(
        &path.file_name().unwrap_or_default().to_string_lossy(),
        &bytes,
    );
    if r.format != "PDF" || crate::ext(&r.file) != "pdf" {
        r.limit("PDF helper requires a PDF signature and .pdf extension.");
        return r;
    }
    if !python.is_absolute()
        || !packages.is_absolute()
        || (cfg!(windows) && crate::ext(&python.to_string_lossy()) != "exe")
        || crate::check_local(python).is_err()
        || crate::check_local(packages).is_err()
        || !python.is_file()
        || !packages.is_dir()
    {
        r.limit("Explicit trusted absolute Python and package directory paths required.");
        return r;
    }
    match extract(python, packages, bytes) {
        Ok((text, missing)) => {
            r.limitations
                .retain(|s| !s.contains("raw-keyword preflight only"));
            privacy_hints(&mut r, &text, "PDF extracted text");
            r.limit("Optional pypdf text inspected. Layout, graphics, missing text and redaction integrity remain unverified.");
            if missing {
                r.limit("One or more pages lacked extractable text or no pages found.")
            }
        }
        Err(msg) => r.limit(msg),
    }
    r
}
