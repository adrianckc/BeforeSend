//! Optional local type hints, separated from every privacy report.
use crate::{Report, check_local};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const FILE_CAP: usize = 8 * 1024 * 1024;
const TOTAL_CAP: usize = 64 * 1024 * 1024;
const OUT_CAP: usize = 64 * 1024;
const UNAVAILABLE: &str = "Type advisory unavailable. Existing privacy report is unchanged.";
const LIMIT: &str = "Type advisory limit or timeout reached. Existing privacy report is unchanged.";
const CHANGED: &str = "Source changed or could not be verified. Reinspect the files first.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    label: String,
    score: f64,
    extensions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Hint {
    index: usize,
    label: String,
    score: f64,
    mismatch: bool,
}

fn valid_token(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn hint(index: usize, raw: Raw, ext: &str) -> Result<Hint, &'static str> {
    if !valid_token(&raw.label)
        || !raw.score.is_finite()
        || !(0.0..=1.0).contains(&raw.score)
        || raw.extensions.len() > 64
    {
        return Err(UNAVAILABLE);
    }
    let generic = [
        "unknown",
        "unknown_binary",
        "generic",
        "generic_text",
        "txt",
        "text",
        "empty",
        "undefined",
        "binary",
        "directory",
    ];
    let extensions: Vec<_> = raw
        .extensions
        .iter()
        .map(|x| x.trim_start_matches('.'))
        .filter(|x| !x.is_empty() && x.len() <= 32 && x.bytes().all(|b| b.is_ascii_alphanumeric()))
        .collect();
    let mismatch = raw.score >= 0.95
        && !generic.contains(&raw.label.to_ascii_lowercase().as_str())
        && !extensions.is_empty()
        && !extensions.iter().any(|x| x.eq_ignore_ascii_case(ext));
    Ok(Hint {
        index,
        label: raw.label,
        score: raw.score,
        mismatch,
    })
}

fn read_verified(path: &Path, report: &Report) -> Result<Vec<u8>, &'static str> {
    check_local(path).map_err(|_| CHANGED)?;
    let meta = std::fs::symlink_metadata(path).map_err(|_| CHANGED)?;
    if !meta.is_file() {
        return Err(CHANGED);
    }
    if meta.len() > FILE_CAP as u64 || report.bytes > FILE_CAP {
        return Err(LIMIT);
    }
    let file = File::open(path).map_err(|_| CHANGED)?;
    if !file.metadata().map_err(|_| CHANGED)?.is_file() {
        return Err(CHANGED);
    }
    let mut data = Vec::new();
    file.take((FILE_CAP + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| CHANGED)?;
    if data.len() > FILE_CAP {
        return Err(LIMIT);
    }
    let digest: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if report.sha256.is_empty() || digest != report.sha256 || data.len() != report.bytes {
        return Err(CHANGED);
    }
    Ok(data)
}

pub fn scan(
    python: &Path,
    paths: &[PathBuf],
    reports: &[Report],
) -> Result<Vec<Hint>, &'static str> {
    if !python.is_absolute()
        || check_local(python).is_err()
        || !python.is_file()
        || (cfg!(windows)
            && !python
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("exe")))
    {
        return Err(UNAVAILABLE);
    }
    if paths.is_empty() || paths.len() > 50 || paths.len() != reports.len() {
        return Err(LIMIT);
    }
    let mut input = (paths.len() as u32).to_le_bytes().to_vec();
    let mut total = 0;
    for (path, report) in paths.iter().zip(reports) {
        let data = read_verified(path, report)?;
        total += data.len();
        if total > TOTAL_CAP {
            return Err(LIMIT);
        }
        input.extend_from_slice(&(data.len() as u32).to_le_bytes());
        input.extend_from_slice(&data);
    }
    let mut cmd = Command::new(python);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args(["-I", "-B", "-c", include_str!("advisory_helper.py")])
        .current_dir(python.parent().ok_or(UNAVAILABLE)?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UNAVAILABLE)?;
    let mut stdin = child.stdin.take().ok_or(UNAVAILABLE)?;
    let stdout = child.stdout.take().ok_or(UNAVAILABLE)?;
    let writer = thread::spawn(move || stdin.write_all(&input));
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        stdout
            .take((OUT_CAP + 1) as u64)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < Duration::from_secs(15) => {
                thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LIMIT);
            }
        }
    };
    if !status.success() {
        return Err(UNAVAILABLE);
    }
    writer
        .join()
        .map_err(|_| UNAVAILABLE)?
        .map_err(|_| UNAVAILABLE)?;
    let output = reader
        .join()
        .map_err(|_| UNAVAILABLE)?
        .map_err(|_| UNAVAILABLE)?;
    if output.len() > OUT_CAP {
        return Err(LIMIT);
    }
    let rows: Vec<Raw> = serde_json::from_slice(&output).map_err(|_| UNAVAILABLE)?;
    if rows.len() != paths.len() {
        return Err(UNAVAILABLE);
    }
    let mut hints = Vec::new();
    for (i, ((path, report), raw)) in paths.iter().zip(reports).zip(rows).enumerate() {
        read_verified(path, report)?;
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        hints.push(hint(i + 1, raw, ext)?);
    }
    Ok(hints)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(label: &str, score: f64, exts: &[&str]) -> Raw {
        Raw {
            label: label.into(),
            score,
            extensions: exts.iter().map(|s| s.to_string()).collect(),
        }
    }
    #[test]
    fn confidence_and_generic_gate() {
        assert!(hint(1, row("png", 0.95, &["png"]), "pdf").unwrap().mismatch);
        assert!(
            !hint(1, row("png", 0.949, &["png"]), "pdf")
                .unwrap()
                .mismatch
        );
        assert!(!hint(1, row("txt", 1., &["txt"]), "pdf").unwrap().mismatch);
        assert!(!hint(1, row("png", 1., &["png"]), "PNG").unwrap().mismatch);
        assert!(!hint(1, row("png", 1., &[]), "pdf").unwrap().mismatch);
    }
    #[test]
    fn rejects_invalid_classifier_output() {
        assert!(hint(1, row("png", f64::NAN, &["png"]), "pdf").is_err());
        assert!(hint(1, row("<script>", 1., &["png"]), "pdf").is_err());
        assert!(hint(1, row("png", 1.1, &["png"]), "pdf").is_err());
    }
    #[test]
    fn verifies_source_and_rejects_changes() {
        let dir = std::env::temp_dir().join(format!("beforesend-advisory-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("input.txt");
        std::fs::write(&path, b"synthetic").unwrap();
        let report = crate::inspect_file(&path);
        assert_eq!(read_verified(&path, &report).unwrap(), b"synthetic");
        std::fs::write(&path, b"changed").unwrap();
        assert_eq!(read_verified(&path, &report).unwrap_err(), CHANGED);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    #[ignore = "requires explicit trusted local Python with Magika 1.0.3"]
    fn actual_native_advisory_holdout() {
        let python = PathBuf::from(
            std::env::var_os("BEFORESEND_ADVISORY_PYTHON").expect("trusted interpreter"),
        );
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("integrations/type-advisory");
        let expected: Vec<serde_json::Value> =
            serde_json::from_slice(&std::fs::read(root.join("holdout-results.json")).unwrap())
                .unwrap();
        assert_eq!(expected.len(), 368);
        let mut mismatches = 0;
        for group in expected.chunks(25) {
            let paths: Vec<_> = group
                .iter()
                .map(|x| root.join("holdout").join(x["file"].as_str().unwrap()))
                .collect();
            let reports: Vec<_> = paths.iter().map(|p| crate::inspect_file(p)).collect();
            let original = serde_json::to_vec(&reports).unwrap();
            let hints = scan(&python, &paths, &reports).unwrap();
            for ((r, x), h) in reports.iter().zip(group).zip(hints) {
                assert_eq!(r.sha256, x["sha256"].as_str().unwrap());
                assert_eq!(r.status(), x["native_status"].as_str().unwrap());
                assert_eq!(h.mismatch, x["extension_advisory"].as_bool().unwrap());
                assert_eq!(h.label, x["classifier_label"].as_str().unwrap());
                mismatches += usize::from(h.mismatch);
            }
            assert_eq!(original, serde_json::to_vec(&reports).unwrap());
            let rechecked: Vec<_> = paths.iter().map(|p| crate::inspect_file(p)).collect();
            assert_eq!(original, serde_json::to_vec(&rechecked).unwrap());
        }
        println!(
            "368/368 native-helper replay matches prior frozen result; {mismatches} advisory warnings, baseline reports and source hashes unchanged"
        );
    }
}
