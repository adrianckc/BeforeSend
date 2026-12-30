//! Each selection owns a scan snapshot. No directory expansion or retries.
use crate::{Report, clean::clean_image_file};
use serde::Serialize;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct Item {
    pub outcome: &'static str,
    pub source: Report,
    pub output: Option<Report>,
    pub removed: Vec<String>,
    pub scope: String,
}
fn attempt(path: &Path, before: &Report, folder: &Path, cancelled: bool) -> Item {
    let fail = |outcome, scope: &str| Item {
        outcome,
        source: before.clone(),
        output: None,
        removed: vec![],
        scope: scope.into(),
    };
    if cancelled {
        return fail("cancelled", "Not attempted. Previous outputs remain.");
    }
    if before.sha256.is_empty() {
        return fail("failed", "Missing source digest. Rescan.");
    }
    if !matches!(before.format, "JPEG" | "PNG") {
        return fail(
            "unsupported",
            "Only eligible JPEG and PNG files can be copied.",
        );
    }
    let (Some(stem), Some(ext)) = (path.file_stem(), path.extension()) else {
        return fail("unsupported", "Missing image extension.");
    };
    let mut name = stem.to_os_string();
    name.push(".cleaned.");
    name.push(ext);
    match clean_image_file(path, &folder.join(name), Some(&before.sha256)) {
        Ok(c) => Item {
            outcome: "copied_partial",
            source: c.source,
            output: Some(c.output),
            removed: c.removed,
            scope: c.scope.into(),
        },
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            fail("collision", "Destination already exists. Nothing replaced.")
        }
        Err(e) => fail(
            "failed",
            &format!("{e} Do not share any incomplete output."),
        ),
    }
}

pub fn run(
    paths: &[PathBuf],
    scans: &[Report],
    folder: &Path,
    mut proceed: impl FnMut(usize) -> bool,
) -> io::Result<Vec<Item>> {
    if paths.len() != scans.len()
        || !(1..=50).contains(&paths.len())
        || folder.as_os_str().is_empty()
    {
        return Err(io::Error::other(
            "Choose a directory and scan 1–50 files first.",
        ));
    }
    let mut cancelled = false;
    Ok(paths
        .iter()
        .zip(scans)
        .enumerate()
        .map(|(i, (path, scan))| {
            cancelled = cancelled || !proceed(i);
            attempt(path, scan, folder, cancelled)
        })
        .collect())
}
