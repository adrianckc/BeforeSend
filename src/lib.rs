//! BeforeSend: inspect only explicitly chosen files. No network, extraction, or edits.
pub mod advisory;
pub mod batch;
pub mod bundle;
pub mod clean;
pub mod office_copy;
pub mod pdf_text;
#[cfg(windows)]
pub mod pixels;
mod privacy;
pub mod summary;
use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::OnceLock,
};

pub const FILE_LIMIT: usize = 32 * 1024 * 1024;
const ENTRY_LIMIT: usize = 2 * 1024 * 1024;
const ARCHIVE_LIMIT: usize = 12 * 1024 * 1024;
const MAX_ENTRIES: usize = 500;
const FINDING_LIMIT: usize = 200;
const LIMITATION_LIMIT: usize = 50;

#[derive(Debug, Serialize, Clone)]
pub struct Finding {
    pub code: &'static str,
    pub level: &'static str,
    pub location: String,
    pub detail: &'static str,
    pub advice: &'static str,
}
#[derive(Debug, Serialize, Clone)]
pub struct Report {
    pub file: String,
    pub bytes: usize,
    pub sha256: String,
    pub format: &'static str,
    pub findings: Vec<Finding>,
    pub limitations: Vec<String>,
}
impl Report {
    fn new(name: &str, data: &[u8]) -> Self {
        Self {
            file: name.into(),
            bytes: data.len(),
            sha256: Sha256::digest(data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            format: "unknown",
            findings: Vec::new(),
            limitations: Vec::new(),
        }
    }
    fn add(
        &mut self,
        code: &'static str,
        level: &'static str,
        loc: &str,
        detail: &'static str,
        advice: &'static str,
    ) {
        if self.findings.len() >= FINDING_LIMIT {
            self.limit("Finding limit reached; additional results were omitted.");
            return;
        }
        if !self
            .findings
            .iter()
            .any(|f| f.code == code && f.location == loc)
        {
            self.findings.push(Finding {
                code,
                level,
                location: short(loc),
                detail,
                advice,
            });
        }
    }
    fn limit(&mut self, s: impl Into<String>) {
        let s = s.into();
        if self.limitations.len() < LIMITATION_LIMIT && !self.limitations.contains(&s) {
            self.limitations.push(s);
        }
    }
    pub fn status(&self) -> &'static str {
        if !self.limitations.is_empty() {
            "partial"
        } else if self.findings.is_empty() {
            "no_findings"
        } else {
            "review"
        }
    }
}
fn short(s: &str) -> String {
    s.chars()
        .take(200)
        .map(|c| if c.is_control() { '�' } else { c })
        .collect()
}
fn ext(n: &str) -> String {
    Path::new(n)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
// Refuse Windows alternate data streams and reserved device aliases, even if
// a path appears to have an ordinary image extension.
fn portable_file_name(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    if name.is_empty() || name.ends_with(['.', ' ']) || name.contains(':') {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return false;
    }
    if stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "1" | "2"
                    | "3"
                    | "4"
                    | "5"
                    | "6"
                    | "7"
                    | "8"
                    | "9"
                    | "\u{00b9}"
                    | "\u{00b2}"
                    | "\u{00b3}"
            )
        })
    {
        return false;
    }
    true
}
// Check from root to leaf, before canonicalization can hide a link.
// This reduces accidental traversal, but does not lock a changing directory tree.
fn check_local(path: &Path) -> std::io::Result<()> {
    use std::io::Error;
    if path.as_os_str().is_empty() {
        return Err(Error::other("Empty path"));
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if matches!(path.components().next(),Some(Component::Prefix(p)) if !matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
            || path
                .components()
                .any(|c| matches!(c,Component::Normal(n) if !portable_file_name(n)))
        {
            return Err(Error::other("Non-local, device or invalid path"));
        }
    }
    for entry in path
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        #[cfg(windows)]
        if entry.file_name().is_none()
            && !entry.has_root()
            && entry.components().count() == 1
            && matches!(
                entry.components().next(),
                Some(std::path::Component::Prefix(_))
            )
        {
            continue;
        }
        let meta = std::fs::symlink_metadata(entry)?;
        if meta.file_type().is_symlink() {
            return Err(Error::other("Link path refused"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & (0x1000 | 0x400 | 0x40000 | 0x400000) != 0 {
                return Err(Error::other("Offline or reparse path refused"));
            }
        }
    }
    Ok(())
}
fn read_source(path: &Path) -> std::io::Result<Vec<u8>> {
    check_local(path)?;
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Err(std::io::Error::other("Not a regular file"));
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut buf = Vec::new();
    file.take((FILE_LIMIT + 1) as u64).read_to_end(&mut buf)?;
    Ok(buf)
}
pub fn inspect_file(path: &Path) -> Report {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut report = Report::new(&name, &[]);
    report.sha256.clear();
    let result = read_source(path);
    match result {
        Ok(data) if data.len() <= FILE_LIMIT => inspect(&name, &data),
        Ok(_) => {
            report.limit("File exceeds 32 MiB; no bytes inspected.");
            report
        }
        Err(_) => {
            report.limit("Could not read a regular file; no bytes inspected.");
            report
        }
    }
}
pub fn inspect(name: &str, data: &[u8]) -> Report {
    let mut r = Report::new(name, if data.len() > FILE_LIMIT { &[] } else { data });
    if data.len() > FILE_LIMIT {
        r.sha256.clear();
        r.bytes = data.len();
        r.limit("File exceeds 32 MiB; not inspected.");
        return r;
    }
    let mut budget = ARCHIVE_LIMIT;
    scan(&mut r, name, data, "file", &mut budget, 0);
    r
}
fn scan(r: &mut Report, name: &str, data: &[u8], loc: &str, budget: &mut usize, depth: usize) {
    let e = ext(name);
    if data.starts_with(b"\xff\xd8") {
        if depth == 0 {
            r.format = "JPEG"
        }
        jpeg(r, data, loc);
        if !matches!(e.as_str(), "jpg" | "jpeg" | "jpe" | "jfif") {
            r.limit("Extension does not match JPEG signature.")
        }
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        if depth == 0 {
            r.format = "PNG"
        }
        png(r, data, loc);
        if e != "png" {
            r.limit("Extension does not match PNG signature.")
        }
    } else if data.starts_with(b"%PDF-") {
        if depth == 0 {
            r.format = "PDF"
        }
        pdf(r, data, loc);
        if e != "pdf" {
            r.limit("Extension does not match PDF signature.")
        }
    } else if data.starts_with(b"PK\x03\x04") || data.starts_with(b"PK\x05\x06") {
        if depth >= 2 {
            r.limit(format!("{loc}: deeper archive not inspected."));
            return;
        }
        let office = matches!(e.as_str(), "docx" | "xlsx" | "pptx");
        if depth == 0 {
            r.format = match e.as_str() {
                "docx" => "DOCX",
                "xlsx" => "XLSX",
                "pptx" => "PPTX",
                _ => "ZIP",
            }
        }
        let odf = matches!(e.as_str(), "odt" | "ods" | "odp" | "odg" | "odf");
        if !office && !odf && e != "zip" {
            r.limit("Extension does not match ZIP signature.")
        }
        archive(
            r,
            data,
            loc,
            budget,
            depth,
            if office { Some(e.as_str()) } else { None },
            if odf { Some(e.as_str()) } else { None },
        );
    } else if matches!(
        e.as_str(),
        "txt" | "csv" | "json" | "yaml" | "yml" | "ini" | "toml" | "env" | "log" | "md" | "xml"
    ) || name.to_ascii_lowercase().ends_with(".env")
    {
        if depth == 0 {
            r.format = "Text"
        }
        if data.contains(&0)
            || data.starts_with(b"MZ")
            || data.starts_with(b"\x7fELF")
            || data.starts_with(b"GIF89a")
            || data.starts_with(b"GIF87a")
        {
            r.limit(format!("{loc}: possible binary data disguised as text."));
        }
        match std::str::from_utf8(data) {
            Ok(s) => privacy_hints(r, s, loc),
            Err(_) => r.limit(format!("{loc}: non-UTF-8 text not inspected.")),
        }
    } else {
        r.limit(format!(
            "{loc}: unsupported or invalid signature; no content inspected."
        ));
    }
}
static SECRET: OnceLock<Regex> = OnceLock::new();
fn privacy_hints(r: &mut Report, s: &str, loc: &str) {
    privacy::scan_text(r, s, loc);
    let re=SECRET.get_or_init(||Regex::new(r#"(?im)(?:api[_ -]?key|access[_ -]?token|client[_ -]?secret|password|passwd|refresh[_ -]?token|auth[_ -]?token|secret[_ -]?key)\s*["']?\s*[:=]\s*["']?[A-Za-z0-9!@#$%^&*_\-+/=]{6,}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----"#).unwrap());
    if re.is_match(s) {
        r.add("possible_secret","high",loc,"A credential-like assignment or private-key marker was detected. Matched values are not quoted by this finding.","Review the source; remove secrets from the copy and rotate genuine exposed credentials.")
    }
}
fn privacy_name_hints(r: &mut Report, name: &str, loc: &str) {
    privacy_hints(r, name, loc);
    let norm = name.replace('\\', "/").to_ascii_lowercase();
    if norm.split('/').any(|s| {
        s == ".git"
            || s == ".env"
            || s.starts_with(".env.")
            || matches!(
                s,
                "id_rsa" | "id_ed25519" | "id_ecdsa" | "credentials.json" | "secrets.json" | ".aws"
            )
    }) {
        r.add(
            "sensitive_filename",
            "high",
            loc,
            "A path component resembles a configuration, repository, credentials or key file.",
            "Review whether the file or directory belongs in the sharing copy.",
        );
    }
    if norm.split('/').any(|s| {
        s.ends_with(".pfx") || s.ends_with(".p12") || s.ends_with(".kdbx") || s.ends_with(".pem")
    }) {
        r.add("possible_sensitive_filename","review",loc,"A path component resembles a certificate, key or password database file; it may be benign.","Verify intended recipient and file type before sharing.");
    }
}
fn exif(r: &mut Report, data: &[u8], loc: &str) {
    let reader = exif::Reader::new();
    if let Ok(x) = reader.read_from_container(&mut Cursor::new(data)) {
        for f in x.fields() {
            if f.tag.context() == exif::Context::Gps {
                r.add(
                    "gps",
                    "high",
                    loc,
                    "EXIF GPS fields can reveal a location.",
                    "Export a location-free image copy and recheck.",
                );
            }
            if matches!(
                f.tag,
                exif::Tag::Make
                    | exif::Tag::Model
                    | exif::Tag::BodySerialNumber
                    | exif::Tag::LensSerialNumber
                    | exif::Tag::Artist
                    | exif::Tag::Copyright
                    | exif::Tag::DateTimeOriginal
                    | exif::Tag::ImageDescription
            ) {
                r.add(
                    "exif_identity",
                    "review",
                    loc,
                    "EXIF contains device, creator, date or description information.",
                    "Review metadata before sharing.",
                );
            }
        }
    }
}
fn jpeg(r: &mut Report, d: &[u8], loc: &str) {
    exif(r, d, loc);
    let mut pos = 2;
    let mut segments = 0;
    let mut scanned = false;
    while pos < d.len() {
        segments += 1;
        if segments > 4096 {
            r.limit("JPEG segment limit reached.");
            break;
        }
        if d[pos] != 0xff {
            r.limit(format!("{loc}: malformed JPEG marker."));
            break;
        }
        while pos < d.len() && d[pos] == 0xff {
            pos += 1
        }
        if pos >= d.len() {
            break;
        }
        let marker = d[pos];
        pos += 1;
        if marker == 0xda {
            scanned = true;
            break;
        } // compressed image scan intentionally not decoded
        if marker == 0xd9 {
            break;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        if pos + 2 > d.len() {
            break;
        }
        let n = u16::from_be_bytes([d[pos], d[pos + 1]]) as usize;
        if n < 2 || pos + n > d.len() {
            r.limit(format!("{loc}: truncated JPEG segment."));
            break;
        }
        let seg = &d[pos + 2..pos + n];
        if marker == 0xe1 {
            r.add(
                "jpeg_app1",
                "review",
                loc,
                if seg.starts_with(b"Exif\0\0") {
                    "EXIF metadata segment exists."
                } else {
                    "APP1 metadata (possibly XMP) exists."
                },
                "Review metadata and location fields before sharing.",
            );
        }
        if marker == 0xed || marker == 0xfe {
            r.add(
                "jpeg_extra",
                "review",
                loc,
                "Photoshop APP13 metadata or JPEG comment exists.",
                "Review the metadata or export a clean copy.",
            );
        }
        pos += n;
    }
    if !scanned {
        r.limit(format!("{loc}: JPEG scan header not found."));
    }
    r.limit(format!("{loc}: only pre-scan metadata checked; image pixels, text and trailing data are not assessed."));
}
fn png(r: &mut Report, d: &[u8], loc: &str) {
    let mut pos = 8;
    let mut end = false;
    let mut ihdr = false;
    let mut idat = false;
    let mut chunks = 0;
    while pos + 12 <= d.len() {
        chunks += 1;
        if chunks > 4096 {
            r.limit("PNG chunk limit reached.");
            break;
        }
        let n = u32::from_be_bytes(d[pos..pos + 4].try_into().unwrap()) as usize;
        let Some(stop) = pos.checked_add(12).and_then(|x| x.checked_add(n)) else {
            break;
        };
        if stop > d.len() {
            break;
        }
        let tag = &d[pos + 4..pos + 8];
        let payload = &d[pos + 8..pos + 8 + n];
        let expect = u32::from_be_bytes(d[stop - 4..stop].try_into().unwrap());
        if crc32fast::hash(&d[pos + 4..stop - 4]) != expect {
            r.limit(format!("{loc}: PNG chunk checksum mismatch."));
        }
        match tag {
            b"IHDR" => {
                ihdr = true;
                if payload.len()==13 && matches!(payload[9], 4|6) {
                    r.add("png_transparency_hint","review",loc,"PNG has an alpha channel. Invisible pixels may retain color data; pixel content is not inspected.","Do not use transparency to conceal sensitive information. Use a trusted image editor to remove sensitive pixels before sharing.");
                }
            },
            b"tRNS" => r.add("png_transparency_hint","review",loc,"PNG has transparency. Invisible pixels may retain color data; pixel content is not inspected.","Do not use transparency to conceal sensitive information. Use a trusted image editor to remove sensitive pixels before sharing."),
            b"acTL" => r.add("png_animation","review",loc,"Animated PNG may contain additional frames.","Review every frame. This version refuses animated PNG cleanup."),
            b"IDAT" => idat = true,
            b"eXIf" => {
                r.add(
                    "png_exif",
                    "review",
                    loc,
                    "PNG EXIF metadata exists.",
                    "Review EXIF before sharing.",
                );
                if let Ok(x) = exif::Reader::new().read_raw(payload.to_vec())
                    && x.fields().any(|f| f.tag.context() == exif::Context::Gps)
                {
                    r.add(
                        "gps",
                        "high",
                        loc,
                        "PNG EXIF GPS fields can reveal a location.",
                        "Export a location-free copy and recheck.",
                    );
                }
            }
            b"tIME" => r.add(
                "png_time",
                "review",
                loc,
                "PNG modification timestamp exists.",
                "Review timestamp metadata before sharing.",
            ),
            b"tEXt" | b"zTXt" | b"iTXt" => {
                r.add(
                    "png_text",
                    "review",
                    loc,
                    "PNG textual metadata exists; compressed text is not expanded.",
                    "Review textual metadata or export a clean copy.",
                );
                if tag == b"tEXt"
                    && let Ok(s) = std::str::from_utf8(payload)
                {
                    privacy_hints(r, s, loc);
                }
            }
            b"IEND" => {
                end = true;
                pos = stop;
                break;
            }
            _ => {}
        }
        pos = stop;
    }
    if !end || !ihdr || !idat || pos != d.len() {
        r.limit(format!("{loc}: invalid, truncated or trailing PNG data."));
    }
    r.limit(format!(
        "{loc}: image pixels and compressed textual fields are not assessed."
    ));
}
fn pdf(r: &mut Report, d: &[u8], loc: &str) {
    // A deliberately bounded lexical preflight, not a PDF interpreter.
    let contains = |needle: &[u8]| d.windows(needle.len()).any(|w| w == needle);
    if [
        b"/Author".as_slice(),
        b"/Creator",
        b"/Subject",
        b"/Title",
        b"/Metadata",
        b"/Producer",
    ]
    .iter()
    .any(|n| contains(n))
    {
        r.add(
            "pdf_metadata_hint",
            "review",
            loc,
            "Raw bytes contain a PDF metadata keyword; not proof of a populated value.",
            "Review document properties with a trusted PDF tool.",
        );
    }
    if contains(b"/Redact") {
        r.add("pdf_redact_hint","high",loc,"Raw bytes include a Redact keyword; redaction completeness is unknown.","Use genuine PDF redaction and independently verify searchable text; never just overlay a rectangle.");
    }
    if contains(b"/EmbeddedFile") || contains(b"/Filespec") {
        r.add(
            "pdf_embedded_hint",
            "review",
            loc,
            "Raw bytes contain an embedded-file keyword.",
            "Review attachments before sharing.",
        );
    }
    if contains(b"/Encrypt") {
        r.limit(format!(
            "{loc}: encryption marker found; content not decrypted."
        ));
    }
    r.limit(format!("{loc}: PDF raw-keyword preflight only; streams, visible text, hidden text and redaction integrity NOT verified."));
}
fn archive(
    r: &mut Report,
    d: &[u8],
    loc: &str,
    budget: &mut usize,
    depth: usize,
    office: Option<&str>,
    odf: Option<&str>,
) {
    if odf.is_some() {
        r.limit(format!("{loc}: ODF privacy structures and document validity not verified; bounded ZIP members only."));
    }
    // Conservative early stop before allocating the ZIP directory.
    if d.windows(4)
        .filter(|w| *w == b"PK\x01\x02")
        .nth(MAX_ENTRIES)
        .is_some()
    {
        r.limit(format!(
            "{loc}: archive exceeds 500 directory markers; not inspected."
        ));
        return;
    }
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(d)) else {
        r.limit(format!("{loc}: cannot parse ZIP directory."));
        return;
    };
    if z.len() > MAX_ENTRIES {
        r.limit(format!(
            "{loc}: archive exceeds 500 entries; not inspected."
        ));
        return;
    }
    let mut names = HashSet::new();
    let mut root = false;
    let mut types = false;
    let mut odf_declared = None;
    let mut odf_content = false;
    let mut odf_manifest = false;
    let mut odf_ambiguous = false;
    for i in 0..z.len() {
        let Ok(mut f) = z.by_index(i) else {
            r.limit(format!(
                "{loc}: encrypted, unsupported or invalid entry {i}."
            ));
            continue;
        };
        let Ok(raw_name) = f.name() else {
            r.limit(format!("{loc}: invalid archive member name."));
            continue;
        };
        let name = short(&raw_name);
        if raw_name.chars().count() > 200 {
            r.limit(format!("{loc}: long member name; skipped."));
            continue;
        }
        let member = format!("{loc} / {name}");
        let norm = name.replace('\\', "/");
        if raw_name.chars().any(char::is_control)
            || norm.contains("//")
            || norm
                .split('/')
                .any(|x| !x.is_empty() && !portable_file_name(x.as_ref()))
            || f.enclosed_name().is_none()
            || norm.starts_with('/')
            || norm.split('/').any(|x| x == "..")
            || norm.contains(':')
        {
            r.add(
                "archive_unsafe_path",
                "high",
                &member,
                "Archive contains an unsafe or ambiguous path.",
                "Do not extract until the archive is reviewed.",
            );
            continue;
        }
        if !names.insert(norm.to_ascii_lowercase()) {
            if matches!(
                norm.to_ascii_lowercase().as_str(),
                "mimetype" | "content.xml" | "meta-inf/manifest.xml"
            ) {
                odf_ambiguous = true;
            }
            r.limit(format!(
                "{member}: duplicate case-insensitive archive path."
            ));
            continue;
        }
        privacy_name_hints(r, &raw_name, &member);
        if f.is_dir() {
            continue;
        }
        if office.is_some() {
            if norm == "[Content_Types].xml" {
                types = true
            }
            match office {
                Some("docx") if norm == "word/document.xml" => root = true,
                Some("xlsx") if norm == "xl/workbook.xml" => root = true,
                Some("pptx") if norm == "ppt/presentation.xml" => root = true,
                _ => {}
            }
        }
        if f.size() > ENTRY_LIMIT as u64 || f.size() > *budget as u64 {
            r.limit(format!("{member}: entry exceeds inspection budget."));
            continue;
        }
        let cap = ENTRY_LIMIT.min(*budget);
        let mut buf = Vec::new();
        if cap == 0 {
            r.limit("Archive expansion budget exhausted.");
            break;
        }
        let read = (&mut f).take((cap + 1) as u64).read_to_end(&mut buf);
        // Charge bytes even when validation or the final CRC fails.
        *budget = budget.saturating_sub(buf.len());
        if read.is_err() || buf.len() > cap || buf.len() as u64 != f.size() {
            r.limit(format!(
                "{member}: corrupt, encrypted, unsupported or oversized entry."
            ));
            continue;
        }

        if odf.is_some() {
            // ODF defines the first, uncompressed mimetype entry as the declared media type.
            // This is a bounded marker check only, not verification of a valid ODF document.
            if norm == "mimetype" && i == 0 && f.compression() == zip::CompressionMethod::Stored {
                odf_declared = match buf.as_slice() {
                    b"application/vnd.oasis.opendocument.text" => Some("odt"),
                    b"application/vnd.oasis.opendocument.spreadsheet" => Some("ods"),
                    b"application/vnd.oasis.opendocument.presentation" => Some("odp"),
                    b"application/vnd.oasis.opendocument.graphics" => Some("odg"),
                    b"application/vnd.oasis.opendocument.formula" => Some("odf"),
                    _ => None,
                };
            }
            odf_content |= norm == "content.xml";
            odf_manifest |= norm == "META-INF/manifest.xml";
        }
        if office.is_some() {
            office_entry(r, &norm, &buf, &member);
        } else {
            scan(r, &name, &buf, &member, budget, depth + 1);
        }
    }
    if let Some(expected) = odf {
        if odf_ambiguous || !odf_content || !odf_manifest || odf_declared.is_none() {
            r.limit(format!(
                "{loc}: ODF extension could not be verified against package markers."
            ));
        } else if odf_declared != Some(expected) {
            r.limit("Extension does not match declared ODF media type.");
        }
    }
    if office.is_some() {
        if !root || !types {
            r.limit(format!("{loc}: expected Office package parts missing."));
        }
        r.limit(format!("{loc}: selected OOXML structures inspected; rendered content, all PII, macro behavior and data caches not verified."));
    } else {
        r.limit(format!(
            "{loc}: ZIP preflight covers supported members within budget; never extracts files."
        ));
    }
}
fn office_entry(r: &mut Report, n: &str, d: &[u8], loc: &str) {
    let lower = n.to_ascii_lowercase();
    if lower.starts_with("_xmlsignatures/") || lower.contains("/_xmlsignatures/") {
        r.add(
            "office_signed",
            "high",
            loc,
            "Package signature material exists.",
            "Do not modify a signed package; use its original application's supported workflow.",
        );
    }
    if lower == "docprops/custom.xml" || lower.starts_with("customxml/") {
        r.add(
            "office_custom_data",
            "review",
            loc,
            "Custom properties or XML data are present; may include business or personal data.",
            "Review custom properties and XML separately.",
        );
    }
    if lower.starts_with("xl/pivotcache/")
        || lower.starts_with("xl/querytables/")
        || lower == "xl/connections.xml"
        || lower.starts_with("xl/revisions/")
        || lower.starts_with("xl/model/")
        || lower == "xl/metadata.xml"
    {
        r.add("office_cached_data", "high", loc, "Spreadsheet cached, external connection, revision or model data may retain hidden records.", "Review underlying data and connections in the original application.");
    }
    if lower.contains("/printersettings/") {
        r.add(
            "office_printer_settings",
            "review",
            loc,
            "Printer settings may retain device or environment information.",
            "Review printer settings separately; core-property cleanup does not remove them.",
        );
    }
    if lower.starts_with("docprops/thumbnail.") {
        r.add(
            "office_thumbnail",
            "review",
            loc,
            "A package thumbnail exists and can show document content.",
            "Review thumbnail and application preview separately.",
        );
    }
    if lower.contains("/media/") || lower.starts_with("docprops/thumbnail.") {
        if d.starts_with(b"\xff\xd8") {
            jpeg(r, d, loc);
        } else if d.starts_with(b"\x89PNG\r\n\x1a\n") {
            png(r, d, loc);
        }
    }
    if lower.contains("/embeddings/")
        || lower.ends_with("vbaproject.bin")
        || lower.contains("/externallinks/")
    {
        r.add(
            "office_embedded",
            "high",
            loc,
            "Embedded object, external-link data or VBA component exists.",
            "Inspect embedded objects and links separately; do not enable macros.",
        );
        return;
    }
    if lower.starts_with("word/comments")
        || lower.starts_with("ppt/comments/")
        || lower == "ppt/commentauthors.xml"
        || lower == "word/people.xml"
        || lower.starts_with("xl/persons/")
        || lower.starts_with("xl/comments")
        || lower.starts_with("xl/threadedcomments/")
        || lower.contains("/comments/")
    {
        r.add(
            "office_comments",
            "review",
            loc,
            "Office comments are present.",
            "Use Document Inspector on an independent copy; review comments.",
        );
    }
    if !(lower.ends_with(".xml") || lower.ends_with(".rels")) {
        return;
    }
    let Ok(s) = std::str::from_utf8(d) else {
        r.limit(format!("{loc}: XML is not UTF-8."));
        return;
    };
    if s.contains("<!DOCTYPE") {
        r.limit(format!("{loc}: DTD not parsed."));
        return;
    }
    let Ok(doc) = roxmltree::Document::parse_with_options(
        s,
        roxmltree::ParsingOptions {
            nodes_limit: 100_000,
            ..Default::default()
        },
    ) else {
        r.limit(format!("{loc}: invalid or over-complex XML."));
        return;
    };
    if doc.descendants().any(|n| n.ancestors().nth(128).is_some()) {
        r.limit(format!("{loc}: XML depth limit reached."));
        return;
    }
    // Only combine text runs in the same paragraph or spreadsheet string.
    // Walk once. Boundaries prevent synthesizing matches across cells or hard breaks.
    let mut joined = String::new();
    for group in doc
        .descendants()
        .filter(|n| matches!(n.tag_name().name(), "p" | "si" | "is"))
    {
        joined.push('\n');
        for run in group.children().filter(|n| n.is_element()) {
            match run.tag_name().name() {
                "r" => {
                    for part in run.children().filter(|n| n.is_element()) {
                        match part.tag_name().name() {
                            "t" => joined.push_str(part.text().unwrap_or_default()),
                            "rPr" => {}
                            _ => joined.push('\n'),
                        }
                    }
                }
                "t" => joined.push_str(run.text().unwrap_or_default()),
                _ => joined.push('\n'),
            }
        }
    }
    privacy_hints(r, &joined, loc);
    for node in doc.descendants().filter(|x| x.is_element()) {
        let tag = node.tag_name().name();
        if (matches!(
            tag,
            "documentProtection"
                | "sheetProtection"
                | "workbookProtection"
                | "writeProtection"
                | "fileSharing"
                | "modifyVerifier"
        ) && node.attributes().len() > 0)
            || tag == "Signature"
            || node.attributes().any(|a| {
                matches!(a.name(), "ContentType" | "Type")
                    && (a.value().to_ascii_lowercase().contains("digital-signature")
                        || a.value().to_ascii_lowercase().contains("macroenabled")
                        || a.value().to_ascii_lowercase().contains("vbaproject")
                        || a.value().to_ascii_lowercase().contains("rightsmanagement"))
            })
        {
            r.add(
                "office_protected",
                "high",
                loc,
                "Protection, digital-signature or macro-related markup exists.",
                "Do not automatically edit a protected, signed or macro-enabled document.",
            );
        }
        if lower == "docprops/app.xml"
            && matches!(tag, "Company" | "Manager" | "Template" | "HyperlinkBase")
            && node.text().is_some_and(|t| !t.trim().is_empty())
        {
            r.add("office_extended_properties", "review", loc, "Extended properties contain organization, manager, template or hyperlink-base information.", "Review remaining extended properties; core-property cleanup does not remove them.");
        }
        if lower.starts_with("word/") && matches!(tag, "instrText" | "fldSimple" | "dataBinding") {
            r.add(
                "office_field_reference",
                "review",
                loc,
                "Word contains fields or data bindings that may depend on document properties.",
                "Review dynamic fields in Word; automatic core-property cleanup is refused.",
            );
        }
        let truth = |a: &str| matches!(node.attribute(a), Some("1" | "true" | "on"));
        if (lower.starts_with("word/")
            && matches!(tag, "vanish" | "webHidden" | "specVanish")
            && !node
                .attributes()
                .any(|a| a.name() == "val" && matches!(a.value(), "0" | "false" | "off")))
            || (lower.starts_with("ppt/")
                && ((tag == "sld" && matches!(node.attribute("show"), Some("0" | "false")))
                    || truth("hidden")))
            || (lower.starts_with("xl/")
                && (truth("hidden") && matches!(tag, "definedName" | "protection")
                    || truth("zeroHeight")))
        {
            r.add(
                "office_hidden",
                "high",
                loc,
                "Hidden text, slide, object or spreadsheet structure indicated.",
                "Review hidden content and formatting in the original application.",
            );
        }
        if matches!(lower.as_str(), "word/footnotes.xml" | "word/endnotes.xml")
            && tag == "t"
            && node.text().is_some_and(|s| !s.trim().is_empty())
        {
            r.add(
                "word_notes",
                "review",
                loc,
                "Footnotes or endnotes contain text.",
                "Review notes in the source document.",
            );
        }
        if matches!(tag, "oleObject" | "OLEObject" | "object" | "altChunk")
            || (lower.ends_with(".rels")
                && node.attribute("Type").is_some_and(|t| {
                    matches!(
                        t.rsplit('/').next(),
                        Some("oleObject" | "package" | "aFChunk" | "externalLink")
                    )
                }))
        {
            r.add(
                "office_embedded",
                "high",
                loc,
                "Object or embedded package reference exists.",
                "Inspect separately without activating embedded content.",
            );
        }
        if lower == "docprops/core.xml"
            && matches!(
                tag,
                "creator"
                    | "lastModifiedBy"
                    | "description"
                    | "keywords"
                    | "title"
                    | "subject"
                    | "category"
                    | "contentStatus"
                    | "identifier"
                    | "language"
                    | "version"
                    | "revision"
                    | "created"
                    | "modified"
                    | "lastPrinted"
            )
            && node.text().is_some_and(|t| !t.trim().is_empty())
        {
            r.add(
                "office_author",
                "review",
                loc,
                "Core properties contain author, description, title, date or other document metadata.",
                "Review document properties in a copy.",
            );
        }
        if lower.starts_with("word/")
            && matches!(
                tag,
                "ins"
                    | "del"
                    | "moveFrom"
                    | "moveTo"
                    | "commentRangeStart"
                    | "delText"
                    | "rPrChange"
                    | "pPrChange"
                    | "tblPrChange"
                    | "sectPrChange"
                    | "commentReference"
            )
        {
            r.add(
                "word_revisions",
                "high",
                loc,
                "Tracked revisions, moved text or comment references exist.",
                "Review and resolve tracked edits on the copy.",
            );
        }
        if lower.starts_with("xl/")
            && matches!(tag, "headerFooter" | "definedName")
            && node
                .descendants()
                .any(|n| n.is_text() && n.text().is_some_and(|t| !t.trim().is_empty()))
        {
            r.add(
                "excel_auxiliary_content",
                "review",
                loc,
                "Spreadsheet has named ranges/formulas or print header/footer text.",
                "Review named ranges and print-only content independently.",
            );
        }
        if lower == "xl/workbook.xml"
            && tag == "sheet"
            && matches!(node.attribute("state"), Some("hidden" | "veryHidden"))
        {
            r.add(
                "excel_hidden_sheet",
                "high",
                loc,
                "Workbook contains hidden or very hidden worksheet(s).",
                "Inspect and remove confidential sheets only from a separate copy.",
            );
        }
        if lower.starts_with("xl/worksheets/")
            && matches!(tag, "row" | "col")
            && matches!(node.attribute("hidden"), Some("1" | "true"))
        {
            r.add(
                "excel_hidden_cells",
                "review",
                loc,
                "Worksheet contains hidden rows or columns.",
                "Unhide and inspect data before sharing.",
            );
        }
        if lower.ends_with(".rels")
            && (node
                .attribute("TargetMode")
                .is_some_and(|m| m.eq_ignore_ascii_case("external"))
                || node.attribute("Target").is_some_and(|t| {
                    t.contains(':') || t.starts_with("//") || t.starts_with("\\\\")
                }))
        {
            r.add(
                "office_external_link",
                "review",
                loc,
                "External relationship exists; URL not exposed or accessed.",
                "Review external relationships before sharing.",
            );
        }
        if lower.starts_with("ppt/notesSlides/".to_ascii_lowercase().as_str())
            && tag == "t"
            && node.text().is_some_and(|t| !t.trim().is_empty())
        {
            r.add(
                "powerpoint_notes",
                "review",
                loc,
                "Speaker notes contain text.",
                "Review speaker notes before sharing.",
            );
        }
    }
    // Text split among XML nodes can hide a credential; explicitly not full DLP.
    privacy_hints(r, s, loc);
}
pub fn demo() -> Vec<Report> {
    const TEXT: &[u8] = b"# Synthetic example only\napi_key = DEMO_NOT_A_REAL_KEY\n";
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    use std::io::Write;
    for (name, body) in [
        ("[Content_Types].xml", "<Types/>"),
        (
            "xl/workbook.xml",
            r#"<workbook><sheets><sheet name="Public"/><sheet name="Hidden" state="veryHidden"/></sheets></workbook>"#,
        ),
        (
            "docProps/core.xml",
            "<coreProperties><creator>Demo Person</creator></coreProperties>",
        ),
    ] {
        z.start_file(name, options).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    let demo = z.finish().unwrap().into_inner();
    vec![
        inspect("Demo budget.xlsx", &demo),
        inspect("Demo configuration.env", TEXT),
        inspect(
            "Demo redaction.pdf",
            b"%PDF-1.4\n% synthetic lexical test\n/Author (Demo Person) /Subtype /Redact\n%%EOF",
        ),
    ]
}
