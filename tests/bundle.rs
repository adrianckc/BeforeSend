use beforesend::{FILE_LIMIT, bundle::scan_folder, inspect};
use std::{
    fs,
    io::{Cursor, Write},
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "beforesend-bundle-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn folder_reports_safe_summary_and_original_unchanged() {
    let f = Fixture::new();
    let sub = f.0.join("synthetic@example.invalid");
    fs::create_dir(&sub).unwrap();
    fs::write(sub.join(".env"), b"password=TEST_SYNTHETIC_ALPHA").unwrap();
    fs::write(sub.join("notes.txt"), b"Ordinary fixture").unwrap();
    let r = scan_folder(&f.0);
    assert_eq!(r.files_inspected, 2);
    assert_eq!(r.directories_listed, 2);
    assert!(r.gaps.is_empty());
    assert_eq!(r.reports[0].status(), "partial");
    let local = r.reports.iter().find(|r| r.file.ends_with(".env")).unwrap();
    assert!(
        local
            .findings
            .iter()
            .any(|f| f.code == "sensitive_filename")
    );
    assert!(local.findings.iter().any(|f| f.code == "possible_secret"));
    let json = serde_json::to_string(&r.summary()).unwrap();
    for private in [
        "synthetic@example.invalid",
        "TEST_SYNTHETIC_ALPHA",
        local.sha256.as_str(),
        f.0.to_str().unwrap(),
        ".env",
    ] {
        assert!(!json.contains(private), "{private} must be excluded");
    }
    assert!(json.contains("sensitive_filename"));
    assert_eq!(
        fs::read(sub.join(".env")).unwrap(),
        b"password=TEST_SYNTHETIC_ALPHA"
    );
}
#[test]
fn empty_and_invalid_roots_never_clear() {
    let f = Fixture::new();
    let empty = scan_folder(&f.0);
    assert_eq!(empty.files_inspected, 0);
    assert_eq!(empty.reports[0].status(), "partial");
    assert!(
        scan_folder(&f.0.join("absent"))
            .gaps
            .contains_key("root_refused")
    );
    assert!(
        scan_folder(&f.0.join(".."))
            .gaps
            .contains_key("root_refused")
    );
}
#[test]
fn file_limit_and_oversize_are_explicit() {
    let f = Fixture::new();
    fs::File::create(f.0.join("00-huge.bin"))
        .unwrap()
        .set_len(FILE_LIMIT as u64 + 1)
        .unwrap();
    for i in 1..=55 {
        fs::write(f.0.join(format!("{i:02}-fixture.txt")), b"ordinary").unwrap();
    }
    let r = scan_folder(&f.0);
    assert_eq!(r.files_inspected, 49);
    assert_eq!(r.gaps.get("file_count_limit"), Some(&6));
    assert_eq!(r.gaps.get("file_or_total_byte_limit"), Some(&1));
    assert!(
        r.reports[0]
            .limitations
            .iter()
            .any(|s| s.contains("file_count_limit"))
    );
}
#[test]
fn depth_and_entry_limits() {
    let f = Fixture::new();
    let mut dir = f.0.clone();
    for _ in 0..10 {
        dir = dir.join("nested");
        fs::create_dir(&dir).unwrap();
    }
    fs::write(dir.join("beyond.txt"), b"password=TEST_VALUE").unwrap();
    let r = scan_folder(&f.0);
    assert_eq!(r.files_inspected, 0);
    assert!(r.gaps.contains_key("directory_depth_limit"));
    let g = Fixture::new();
    for i in 0..510 {
        fs::create_dir(g.0.join(format!("d{i:04}"))).unwrap();
    }
    let r = scan_folder(&g.0);
    assert_eq!(r.entries_listed, 500);
    assert!(r.gaps.contains_key("entry_limit"));
}
#[test]
fn nested_zip_names_detected_without_extraction() {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    z.add_directory(".git/", o).unwrap();
    z.start_file("person@example.invalid/credentials.json", o)
        .unwrap();
    z.write_all(b"{}").unwrap();
    let data = z.finish().unwrap().into_inner();
    let report = inspect("bundle.zip", &data);
    assert_eq!(report.status(), "partial");
    assert!(report.findings.iter().any(|f| f.code == "possible_email"));
    assert!(
        report
            .findings
            .iter()
            .filter(|f| f.code == "sensitive_filename")
            .count()
            >= 2
    );
}
#[test]
fn folder_refuses_link() {
    let f = Fixture::new();
    let outer = Fixture::new();
    fs::write(
        outer.0.join("outside-only.txt"),
        b"password=OUTSIDE_SENTINEL",
    )
    .unwrap();
    let link = f.0.join("alias");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outer.0, &link).unwrap();
    #[cfg(windows)]
    {
        let result=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","New-Item -ItemType Junction -Path $env:TEST_ALIAS -Target $env:TEST_REAL -ErrorAction Stop"]).env("TEST_REAL",&outer.0).env("TEST_ALIAS",&link).output().unwrap();
        assert!(
            result.status.success(),
            "junction creation must pass: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let r = scan_folder(&f.0);
    assert_eq!(r.files_inspected, 0);
    assert!(r.gaps.contains_key("entry_refused"));
    let detailed = serde_json::to_string(&r).unwrap();
    assert!(!detailed.contains("outside-only.txt"));
    assert!(scan_folder(&link).gaps.contains_key("root_refused"));
    #[cfg(windows)]
    fs::remove_dir(&link).unwrap();
    #[cfg(unix)]
    fs::remove_file(&link).unwrap();
}
