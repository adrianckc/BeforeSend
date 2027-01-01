//! Narrow Office core-property copy. Never launches Office or expands files onto disk.
use crate::{
    ARCHIVE_LIMIT, ENTRY_LIMIT, FILE_LIMIT, MAX_ENTRIES, Report,
    clean::{CopyReport, output_path},
    ext, inspect, office_entry, portable_file_name, privacy_name_hints, read_source,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs::OpenOptions,
    io::{self, Cursor, Read, Write},
    path::Path,
};

const CORE: &str = "docProps/core.xml";
const CORE_NS: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const CT_NS: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CORE_REL: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
const OFFICE_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const CORE_CT: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const EMPTY_CORE: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties"/>"#;
pub const SCOPE: &str = "Core document properties and ZIP container metadata removed from a new independent copy. All other member payloads verified byte-identical. Original unchanged. Not a redaction or anonymity guarantee: remaining content, comments, notes, custom XML, extended properties, layout and application behavior still require review.";

fn refuse(s: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
type Parts = BTreeMap<String, Vec<u8>>;
fn xml(bytes: &[u8]) -> io::Result<roxmltree::Document<'_>> {
    let s = std::str::from_utf8(bytes).map_err(|_| refuse("Unsupported Office XML encoding."))?;
    let doc = roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|_| refuse("Office XML is malformed, has a DTD or exceeds node limits."))?;
    if doc.descendants().any(|n| n.ancestors().nth(128).is_some()) {
        return Err(refuse("Office XML exceeds depth limit."));
    }
    Ok(doc)
}
fn read_parts(data: &[u8]) -> io::Result<Parts> {
    if data.len() > FILE_LIMIT
        || !data.starts_with(b"PK\x03\x04")
        || data
            .windows(4)
            .filter(|w| *w == b"PK\x01\x02")
            .nth(MAX_ENTRIES)
            .is_some()
    {
        return Err(refuse("Not a supported bounded Office ZIP package."));
    }
    let mut z =
        zip::ZipArchive::new(Cursor::new(data)).map_err(|_| refuse("Cannot parse Office ZIP."))?;
    if z.len() > MAX_ENTRIES {
        return Err(refuse("Office entry limit exceeded."));
    }
    let mut parts = Parts::new();
    let mut names = HashSet::new();
    let mut budget = ARCHIVE_LIMIT;
    for i in 0..z.len() {
        let mut f = z
            .by_index(i)
            .map_err(|_| refuse("Unsupported Office entry (including encryption)."))?;
        let name = f
            .name()
            .map_err(|_| refuse("Invalid Office member name."))?
            .to_string();
        if name.is_empty()
            || name.len() > 200
            || name.chars().any(char::is_control)
            || name.contains(['\\', ':', '%'])
            || name.starts_with('/')
            || name.contains("//")
            || name
                .trim_end_matches('/')
                .split('/')
                .any(|s| s.is_empty() || matches!(s, "." | "..") || !portable_file_name(s.as_ref()))
            || f.enclosed_name().is_none()
            || !names.insert(name.to_ascii_lowercase())
        {
            return Err(refuse("Unsafe or duplicate Office member path."));
        }
        // No symlinks, special files or executable ZIP members.
        if f.unix_mode()
            .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000))
        {
            return Err(refuse("Special Office archive member refused."));
        }
        if f.is_dir() {
            continue;
        }
        if f.size() > ENTRY_LIMIT as u64 || f.size() > budget as u64 {
            return Err(refuse("Office decompression budget exceeded."));
        }
        let mut bytes = Vec::new();
        (&mut f)
            .take((ENTRY_LIMIT.min(budget) + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| refuse("Malformed or corrupt Office member."))?;
        if bytes.len() as u64 != f.size() || bytes.len() > budget || bytes.len() > ENTRY_LIMIT {
            return Err(refuse("Office member size mismatch."));
        }
        budget -= bytes.len();
        parts.insert(name, bytes);
    }
    Ok(parts)
}
fn get<'a>(parts: &'a Parts, name: &str) -> io::Result<&'a [u8]> {
    parts
        .get(name)
        .map(Vec::as_slice)
        .ok_or_else(|| refuse("Expected Office package member missing."))
}
fn validate(parts: &Parts, extension: &str) -> io::Result<()> {
    let (main, ctype, ns, tag) = match extension {
        "docx" => (
            "word/document.xml",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
            "document",
        ),
        "xlsx" => (
            "xl/workbook.xml",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
            "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
            "workbook",
        ),
        "pptx" => (
            "ppt/presentation.xml",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml",
            "http://schemas.openxmlformats.org/presentationml/2006/main",
            "presentation",
        ),
        _ => return Err(refuse("Only macro-free DOCX, XLSX and PPTX are supported.")),
    };
    if !xml(get(parts, main)?)?
        .root_element()
        .has_tag_name((ns, tag))
    {
        return Err(refuse("Unexpected Office main-part root."));
    }
    let types = xml(get(parts, "[Content_Types].xml")?)?;
    let root = types.root_element();
    if root.tag_name().namespace() != Some(CT_NS) || root.tag_name().name() != "Types" {
        return Err(refuse("Invalid package content type root."));
    }
    for (part, ct) in [(main, ctype), (CORE, CORE_CT)] {
        let target = format!("/{part}");
        let entries: Vec<_> = root
            .children()
            .filter(|n| {
                n.has_tag_name((CT_NS, "Override"))
                    && n.attribute("PartName") == Some(target.as_str())
            })
            .collect();
        if entries.len() != 1 || entries[0].attribute("ContentType") != Some(ct) {
            return Err(refuse("Expected exact non-macro Office content types."));
        }
    }
    let rels = xml(get(parts, "_rels/.rels")?)?;
    let root = rels.root_element();
    if !root.has_tag_name((REL_NS, "Relationships")) {
        return Err(refuse("Invalid package relationships."));
    }
    for (target, kind) in [(main, OFFICE_REL), (CORE, CORE_REL)] {
        let r: Vec<_> = root
            .children()
            .filter(|n| {
                n.has_tag_name((REL_NS, "Relationship")) && n.attribute("Type") == Some(kind)
            })
            .collect();
        if r.len() != 1
            || !r[0]
                .attribute("Target")
                .is_some_and(|v| v == target || v.strip_prefix('/') == Some(target))
            || !matches!(r[0].attribute("TargetMode"), None | Some("Internal"))
        {
            return Err(refuse(
                "Expected a unique internal main and core-property relationship.",
            ));
        }
    }
    let core = xml(get(parts, CORE)?)?;
    if !core
        .root_element()
        .has_tag_name((CORE_NS, "coreProperties"))
    {
        return Err(refuse(
            "Core properties do not use the expected OPC namespace.",
        ));
    }
    // Check all parts independently, regardless of aggregate finding truncation.
    for (name, bytes) in parts {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".xml") || lower.ends_with(".rels") {
            xml(bytes)?;
        }
        let mut r = Report::new("", &[]);
        privacy_name_hints(&mut r, name, name);
        office_entry(&mut r, name, bytes, name);
        if r.findings.iter().any(|f| {
            matches!(
                f.code,
                "office_signed"
                    | "office_protected"
                    | "office_embedded"
                    | "office_external_link"
                    | "office_field_reference"
                    | "office_cached_data"
            ) || (name != CORE && f.level == "high")
        }) {
            return Err(refuse(
                "Unsupported or high-risk Office content remains. Use Document Inspector on a separate copy; no automatic copy created.",
            ));
        }
        if r.limitations
            .iter()
            .any(|v| v.contains("Finding limit reached"))
        {
            return Err(refuse("Office findings exceeded inspection limits."));
        }
    }
    Ok(())
}
pub fn can_offer(report: &Report) -> bool {
    !report.sha256.is_empty() && matches!(report.format, "DOCX" | "XLSX" | "PPTX")
}
pub fn clean_office_file(
    source: &Path,
    destination: &Path,
    expected_sha: &str,
) -> io::Result<CopyReport> {
    if expected_sha.len() != 64 || !expected_sha.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err(refuse("A current reviewed SHA-256 is required."));
    }
    let src_name = source.file_name().unwrap_or_default().to_string_lossy();
    let dst_name = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let extension = ext(&src_name);
    if ext(&dst_name) != extension {
        return Err(refuse("Source and output Office extensions must match."));
    }
    let bytes = read_source(source)?;
    if bytes.len() > FILE_LIMIT {
        return Err(refuse("Office file exceeds size limit."));
    }
    let before = inspect(&src_name, &bytes);
    if before.sha256 != expected_sha || !can_offer(&before) {
        return Err(refuse(
            "Source changed or unsupported format. Inspect it again.",
        ));
    }
    let mut dst_hint = Report::new("", &[]);
    privacy_name_hints(&mut dst_hint, &dst_name, "output filename");
    if !dst_hint.findings.is_empty() {
        return Err(refuse(
            "Output name may disclose sensitive information; choose a neutral name.",
        ));
    }
    let mut expected = read_parts(&bytes)?;
    validate(&expected, &extension)?;
    let core = xml(get(&expected, CORE)?)?;
    if !core
        .root_element()
        .children()
        .any(|n| n.is_element() || n.is_comment() || n.is_pi())
    {
        return Err(refuse("No core property fields to clear."));
    }
    expected.insert(CORE.into(), EMPTY_CORE.to_vec());
    // Rebuild without original ZIP extra fields, comments or timestamps. Member
    // payloads except the core part are exactly preserved, no XML reserialization.
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in &expected {
        writer
            .start_file(name, opts)
            .map_err(|_| refuse("Office copy construction failed."))?;
        writer.write_all(data)?;
    }
    let out = writer
        .finish()
        .map_err(|_| refuse("Office copy construction failed."))?
        .into_inner();
    if read_parts(&out)? != expected {
        return Err(refuse("Office copy payload comparison failed."));
    }
    validate(&expected, &extension)?;
    let after = inspect(&dst_name, &out);
    if after.findings.iter().any(|f| f.code == "office_author") {
        return Err(refuse("Core property re-inspection failed."));
    }
    let output = output_path(destination)?;
    // New path only. Recheck the original immediately before writing.
    if read_source(source)? != bytes {
        return Err(refuse("Source changed. Inspect it again."));
    }
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)?;
    f.write_all(&out)
        .and_then(|_| f.sync_all())
        .map_err(|_| refuse("Copy write failed; incomplete output may remain. Do not share."))?;
    drop(f);
    if read_source(&output)? != out || read_source(source)? != bytes {
        return Err(refuse(
            "Output or original changed after writing; do not share.",
        ));
    }
    Ok(CopyReport {
        source: before,
        output: after,
        removed: vec![
            "Office core properties".into(),
            "ZIP container metadata".into(),
        ],
        scope: SCOPE,
    })
}
