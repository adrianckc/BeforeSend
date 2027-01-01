//! Explicit local-folder, read-only preflight. Never creates, extracts, or replaces files.
use crate::{FILE_LIMIT, Report, check_local, inspect, privacy_name_hints, summary};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_FILES: usize = 50;
const MAX_ENTRIES: usize = 500;
const MAX_DEPTH: usize = 8;
const TOTAL_BYTES: usize = 128 * 1024 * 1024;
const SCOPE: &str = "Only the explicitly selected local folder. Up to 50 regular files, 500 listed entries, 8 directory levels and 128 MiB total read budget (plus bounded one-byte lookahead), with existing per-file and archive limits. No links/reparse points, no extracted archives, no alternate streams or locked snapshot. Content, file-system metadata and concurrent changes are not comprehensively covered. No clearance or anonymity claim.";

#[derive(Debug, Serialize)]
pub struct Bundle {
    pub schema: &'static str,
    pub files_inspected: usize,
    pub directories_listed: usize,
    pub entries_listed: usize,
    pub gaps: BTreeMap<&'static str, usize>,
    pub reports: Vec<Report>,
    pub scope: &'static str,
}

#[derive(Debug, Serialize)]
pub struct BundleSummary {
    pub schema: &'static str,
    pub files_inspected: usize,
    pub directories_listed: usize,
    pub entries_listed: usize,
    pub traversal_gaps: BTreeMap<&'static str, usize>,
    pub reports: summary::ShareSummary,
    pub scope: &'static str,
}

impl Bundle {
    fn new() -> Self {
        Self {
            schema: "beforesend.folder.v1",
            files_inspected: 0,
            directories_listed: 0,
            entries_listed: 0,
            gaps: BTreeMap::new(),
            reports: Vec::new(),
            scope: SCOPE,
        }
    }
    fn gap(&mut self, code: &'static str) {
        *self.gaps.entry(code).or_insert(0) += 1;
    }
    pub fn summary(&self) -> BundleSummary {
        BundleSummary {
            schema: "beforesend.folder-summary.v1",
            files_inspected: self.files_inspected,
            directories_listed: self.directories_listed,
            entries_listed: self.entries_listed,
            traversal_gaps: self.gaps.clone(),
            reports: summary::summarize(&self.reports),
            scope: SCOPE,
        }
    }
    fn finish(mut self) -> Self {
        let mut coverage = namereport("[Folder coverage]", "Folder coverage");
        coverage.limit(SCOPE);
        coverage.limit(format!(
            "Listed {} directories, {} entries; inspected {} regular files.",
            self.directories_listed, self.entries_listed, self.files_inspected
        ));
        for (code, count) in &self.gaps {
            coverage.limit(format!(
                "Folder traversal gap: {code} ({count}). Unlisted items are not counted."
            ));
        }
        self.reports.insert(0, coverage);
        self
    }
}

fn namereport(name: &str, format: &'static str) -> Report {
    let mut r = Report::new(name, &[]);
    r.sha256.clear();
    r.format = format;
    r
}

fn display_name(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?.to_str()?;
    if rel.is_empty() || rel.len() > 4096 || rel.chars().any(char::is_control) {
        return None;
    }
    Some(rel.replace('\\', "/"))
}

fn absolute_root(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    let root = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    check_local(&root).ok()?;
    if !root.is_absolute() || !fs::symlink_metadata(&root).ok()?.is_dir() {
        return None;
    }
    Some(root)
}

fn scan_regular(path: &Path, name: &str, remaining: &mut usize, bundle: &mut Bundle) -> Report {
    let mut r = namereport(name, "unknown");
    privacy_name_hints(&mut r, name, "filename/path");
    let cap = (*remaining).min(FILE_LIMIT);
    let attempt = (|| -> std::io::Result<Option<(Vec<u8>, bool)>> {
        check_local(path)?;
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() {
            return Err(std::io::Error::other("Not regular file"));
        }
        if meta.len() > cap as u64 {
            return Ok(None);
        }
        let file = File::open(path)?;
        let before = file.metadata()?;
        if !before.is_file() || before.len() > cap as u64 {
            return Ok(None);
        }
        let mut data = Vec::new();
        let result = (&file).take((cap + 1) as u64).read_to_end(&mut data);
        *remaining = remaining.saturating_sub(data.len());
        result?;
        if data.len() > cap {
            return Ok(None);
        }
        check_local(path)?;
        let after = file.metadata()?;
        let path_after = fs::symlink_metadata(path)?;
        let (Ok(before_time), Ok(after_time), Ok(path_time)) =
            (before.modified(), after.modified(), path_after.modified())
        else {
            return Ok(Some((data, false)));
        };
        let unchanged = before.len() == data.len() as u64
            && after.len() == before.len()
            && path_after.is_file()
            && path_after.len() == before.len()
            && before_time == after_time
            && before_time == path_time;
        Ok(Some((data, unchanged)))
    })();
    match attempt {
        Ok(Some((data, unchanged))) => {
            let leaf = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let mut inspected = inspect(leaf, &data);
            inspected.file = name.into();
            privacy_name_hints(&mut inspected, name, "filename/path");
            bundle.files_inspected += 1;
            if !unchanged {
                inspected.limit(
                    "Source metadata changed or could not be rechecked during folder inspection.",
                );
                bundle.gap("source_changed_or_unverified");
            }
            inspected
        }
        Ok(None) => {
            r.limit("File exceeds remaining folder read budget or per-file limit; no finished inspection.");
            bundle.gap("file_or_total_byte_limit");
            r
        }
        Err(_) => {
            r.limit("Could not inspect selected regular file; source inaccessible, changed, or not local.");
            bundle.gap("file_read_refused");
            r
        }
    }
}

pub fn scan_folder(path: &Path) -> Bundle {
    let mut bundle = Bundle::new();
    let Some(root) = absolute_root(path) else {
        bundle.gap("root_refused");
        return bundle.finish();
    };
    if let Some(root_name) = root.file_name().and_then(|n| n.to_str()) {
        let mut name = namereport("[Selected folder name]", "Folder name");
        privacy_name_hints(&mut name, root_name, "folder name");
        if !name.findings.is_empty() {
            bundle.reports.push(name);
        }
    }
    let mut remaining = TOTAL_BYTES;
    let mut attempted_files = 0;
    let mut stack = vec![(root.clone(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            bundle.gap("directory_depth_limit");
            continue;
        }
        if bundle.entries_listed >= MAX_ENTRIES {
            bundle.gap("entry_limit");
            break;
        }
        if check_local(&dir).is_err() || !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            bundle.gap("directory_refused");
            continue;
        }
        let Ok(iter) = fs::read_dir(&dir) else {
            bundle.gap("directory_read_refused");
            continue;
        };
        bundle.directories_listed += 1;
        let mut children = Vec::new();
        for entry in iter {
            if bundle.entries_listed >= MAX_ENTRIES {
                bundle.gap("entry_limit");
                break;
            }
            bundle.entries_listed += 1;
            match entry {
                Ok(entry) => children.push(entry.path()),
                Err(_) => bundle.gap("directory_entry_error"),
            }
        }
        children.sort();
        for child in children {
            let Some(name) = display_name(&root, &child) else {
                bundle.gap("path_display_refused");
                continue;
            };
            let mut name_report = namereport(&name, "Folder entry");
            privacy_name_hints(&mut name_report, &name, "filename/path");
            if check_local(&child).is_err() {
                name_report
                    .limit("Non-local, link, reparse, offline or inaccessible entry refused.");
                bundle.gap("entry_refused");
                bundle.reports.push(name_report);
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&child) else {
                name_report.limit("Entry metadata unavailable.");
                bundle.gap("entry_metadata_error");
                bundle.reports.push(name_report);
                continue;
            };
            if meta.is_dir() {
                if !name_report.findings.is_empty() {
                    bundle.reports.push(name_report);
                }
                stack.push((child, depth + 1));
            } else if meta.is_file() {
                if attempted_files >= MAX_FILES {
                    bundle.gap("file_count_limit");
                    name_report.limit("File count limit reached; only name inspected.");
                    bundle.reports.push(name_report);
                    continue;
                }
                attempted_files += 1;
                let report = scan_regular(&child, &name, &mut remaining, &mut bundle);
                bundle.reports.push(report);
            } else {
                name_report.limit("Non-regular file refused.");
                bundle.gap("non_regular_entry");
                bundle.reports.push(name_report);
            }
        }
    }
    bundle.finish()
}
