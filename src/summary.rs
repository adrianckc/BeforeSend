//! Aggregate-only export; never serialize file names, locations, hashes, byte counts,
//! dynamic limitation text, or detected values. Counts may still disclose context.
use crate::Report;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ShareSummary {
    pub schema: &'static str,
    pub report_count: usize,
    pub reports_with_findings: usize,
    pub reports_with_high_findings: usize,
    pub reports_with_coverage_limits: usize,
    pub reports_no_configured_findings_or_reported_limits: usize,
    pub finding_count: usize,
    pub high_finding_count: usize,
    pub findings_by_code: BTreeMap<&'static str, usize>,
    pub scope: &'static str,
}
pub fn summarize(reports: &[Report]) -> ShareSummary {
    let mut out = ShareSummary {
        schema: "beforesend.share-summary.v1",
        report_count: reports.len(),
        reports_with_findings: 0,
        reports_with_high_findings: 0,
        reports_with_coverage_limits: 0,
        reports_no_configured_findings_or_reported_limits: 0,
        finding_count: 0,
        high_finding_count: 0,
        findings_by_code: BTreeMap::new(),
        scope: "Aggregate counts of configured findings and reported coverage limits only, including repeated reports (such as before/after). No filenames, hashes, locations or source snippets. Counts may still reveal context. Not evidence that files are safe or anonymous.",
    };
    for report in reports {
        out.reports_with_findings += usize::from(!report.findings.is_empty());
        out.reports_with_high_findings +=
            usize::from(report.findings.iter().any(|f| f.level == "high"));
        out.reports_with_coverage_limits += usize::from(!report.limitations.is_empty());
        out.reports_no_configured_findings_or_reported_limits +=
            usize::from(report.status() == "no_findings");
        for f in &report.findings {
            out.finding_count += 1;
            out.high_finding_count += usize::from(f.level == "high");
            // A static producer-defined code; no location/detail/limit string copied.
            *out.findings_by_code.entry(f.code).or_default() += 1;
        }
    }
    out
}
/// Explicit new file only; reject aliases and existing files just as image copies do.
pub fn save_new_json(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = crate::clean::output_path(path)?;
    if !path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err(io::Error::other("Choose a .json filename."));
    }
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| io::Error::other("Write failed; an incomplete new report may remain."))
}
