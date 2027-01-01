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
    reason: &'static str,
}

fn valid_token(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

// These compatibility aliases suppress only a classifier mismatch warning, not a native finding.
fn compatible_alias(label: &str, ext: &str) -> bool {
    let e = ext.to_ascii_lowercase();
    match label.to_ascii_lowercase().as_str() {
        "jpeg" => matches!(e.as_str(), "jpe" | "jfif"),
        "sqlite" => matches!(e.as_str(), "db" | "sqlite3" | "db3"),
        "xml" => matches!(e.as_str(), "xsl" | "xslt" | "xsd"),
        "jsonl" => matches!(e.as_str(), "ndjson" | "jl"),
        "ini" => matches!(e.as_str(), "cfg" | "conf"),
        "python" => e == "pyw",
        "shell" => e == "bash",
        _ => false,
    }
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
    let reason = if ext.is_empty()
        || raw.score < 0.95
        || generic.contains(&raw.label.to_ascii_lowercase().as_str())
        || extensions.is_empty()
    {
        "uncertain"
    } else if extensions.iter().any(|x| x.eq_ignore_ascii_case(ext))
        || compatible_alias(&raw.label, ext)
    {
        "compatible"
    } else {
        "mismatch"
    };
    Ok(Hint {
        index,
        label: raw.label,
        score: raw.score,
        mismatch: reason == "mismatch",
        reason,
    })
}
fn contextualize(mut h: Hint, report: &Report, bytes: &[u8]) -> Hint {
    // High model confidence is not proof of format. Don't emit a mismatch
    // conclusion on degenerate samples or when a strong native signature conflicts.
    let degenerate = bytes.len() < 16
        || bytes
            .first()
            .is_some_and(|first| bytes.iter().all(|b| b == first));
    let native = match report.format {
        "JPEG" => Some("jpeg"),
        "PNG" => Some("png"),
        "PDF" => Some("pdf"),
        _ => None,
    };
    if degenerate {
        h.mismatch = false;
        h.reason = "degenerate";
    } else if native.is_some_and(|label| !h.label.eq_ignore_ascii_case(label)) {
        h.mismatch = false;
        h.reason = "native_conflict";
    }
    h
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
        let verified_bytes = read_verified(path, report)?;
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
        hints.push(contextualize(
            hint(i + 1, raw, ext)?,
            report,
            &verified_bytes,
        ));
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
    fn legitimate_aliases_are_not_mismatch_claims() {
        for (label, raw_ext, alias) in [
            ("jpeg", "jpg", "jpe"),
            ("jpeg", "jpg", "JFIF"),
            ("sqlite", "sqlite", "db"),
            ("xml", "xml", "xslt"),
            ("xml", "xml", "xsl"),
            ("jsonl", "jsonl", "ndjson"),
            ("ini", "ini", "cfg"),
            ("ini", "ini", "conf"),
            ("python", "py", "pyw"),
            ("shell", "sh", "bash"),
        ] {
            let h = hint(1, row(label, 0.999, &[raw_ext]), alias).unwrap();
            assert!(!h.mismatch && h.reason == "compatible", "{label}/{alias}");
            assert!(
                hint(1, row(label, 0.999, &[raw_ext]), "pdf")
                    .unwrap()
                    .mismatch
            );
        }
        assert_eq!(
            hint(1, row("png", 1., &["png"]), "").unwrap().reason,
            "uncertain"
        );
    }
    #[test]
    fn degenerate_and_signature_conflicts_are_inconclusive() {
        let all_zero = vec![0; 1024];
        let r = crate::inspect("x.bin", &all_zero);
        let h = contextualize(
            hint(1, row("iso", 0.999, &["iso"]), "bin").unwrap(),
            &r,
            &all_zero,
        );
        assert!(!h.mismatch && h.reason == "degenerate");
        let truncated = b"\x89PNG\r\n\x1a\nNOT_A_REAL_PNG";
        let r = crate::inspect("x.png", truncated);
        let h = contextualize(
            hint(1, row("csv", 0.999, &["csv"]), "png").unwrap(),
            &r,
            truncated,
        );
        assert!(!h.mismatch && h.reason == "native_conflict");
        let r = crate::inspect("x.pdf", truncated);
        assert!(
            contextualize(
                hint(1, row("png", 0.999, &["png"]), "pdf").unwrap(),
                &r,
                truncated
            )
            .mismatch
        );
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
