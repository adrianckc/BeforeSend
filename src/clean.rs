//! Bounded, deliberately conservative metadata-copy writer.
/// No image re-encoding, no destructive edits, no full anonymization claim.
use crate::{FILE_LIMIT, Report, inspect, read_source};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

#[derive(Debug, Serialize)]
pub struct CopyReport {
    pub source: Report,
    pub output: Report,
    pub removed: Vec<String>,
    pub scope: &'static str,
}

fn reject(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}
fn orientation_ok(raw: &[u8]) -> io::Result<()> {
    let x = exif::Reader::new().read_raw(raw.to_vec()).map_err(|_| {
        reject("Invalid EXIF; refusing to alter an image with unknown orientation.")
    })?;
    for field in x.fields().filter(|f| f.tag == exif::Tag::Orientation) {
        if field.value.get_uint(0) != Some(1) {
            return Err(reject(
                "EXIF orientation is not normal; lossless stripping could change displayed orientation. Use an image editor to normalize orientation first.",
            ));
        }
    }
    Ok(())
}
pub fn strip_image(data: &[u8]) -> io::Result<(Vec<u8>, Vec<String>)> {
    if data.len() > FILE_LIMIT {
        return Err(reject("Image exceeds 32 MiB."));
    }
    let (out, removed) = image_payload(data)?;
    if removed.is_empty() {
        return Err(reject(
            "No supported metadata blocks were found; no copy created.",
        ));
    }
    Ok((out, removed))
}
pub(crate) fn image_payload(data: &[u8]) -> io::Result<(Vec<u8>, Vec<String>)> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        strip_png(data)
    } else if data.starts_with(b"\xff\xd8") {
        strip_jpeg(data)
    } else {
        Err(reject("Only eligible JPEG and PNG images can be cleaned."))
    }
}
fn strip_png(d: &[u8]) -> io::Result<(Vec<u8>, Vec<String>)> {
    let mut out = d[..8].to_vec();
    let mut removed = vec![];
    let mut pos = 8;
    let mut header = false;
    let mut idat = false;
    let mut idat_ended = false;
    let mut chunks = 0usize;
    while pos + 12 <= d.len() {
        chunks += 1;
        if chunks > 4096 {
            return Err(reject("Too many PNG chunks."));
        }
        let n = u32::from_be_bytes(d[pos..pos + 4].try_into().unwrap()) as usize;
        let end = pos
            .checked_add(12)
            .and_then(|x| x.checked_add(n))
            .filter(|x| *x <= d.len())
            .ok_or_else(|| reject("Truncated PNG chunk."))?;
        let tag = &d[pos + 4..pos + 8];
        let payload = &d[pos + 8..end - 4];
        if !tag.iter().all(|x| x.is_ascii_alphabetic()) || tag[2].is_ascii_lowercase() {
            return Err(reject("Invalid PNG chunk type."));
        }
        if crc32fast::hash(&d[pos + 4..end - 4])
            != u32::from_be_bytes(d[end - 4..end].try_into().unwrap())
        {
            return Err(reject("PNG checksum mismatch."));
        }
        if !header && tag != b"IHDR" {
            return Err(reject("PNG IHDR missing."));
        }
        if idat && tag != b"IDAT" {
            idat_ended = true
        }
        let label = match tag {
            b"IHDR" => {
                if header || n != 13 || payload[..4] == [0; 4] || payload[4..8] == [0; 4] {
                    return Err(reject("Invalid PNG header."));
                }
                if !matches!(
                    (payload[9], payload[8]),
                    (0, 1 | 2 | 4 | 8 | 16) | (2 | 4 | 6, 8 | 16) | (3, 1 | 2 | 4 | 8)
                ) || payload[10] != 0
                    || payload[11] != 0
                    || payload[12] > 1
                {
                    return Err(reject("Invalid PNG encoding parameters."));
                }
                header = true;
                None
            }
            b"IDAT" => {
                if idat_ended {
                    return Err(reject("Non-contiguous PNG image data."));
                }
                idat = true;
                None
            }
            b"IEND" => {
                if n != 0 || !idat || end != d.len() {
                    return Err(reject("Invalid PNG end or trailing bytes."));
                }
                out.extend_from_slice(&d[pos..end]);
                return Ok((out, removed));
            }
            b"acTL" | b"fcTL" | b"fdAT" => {
                return Err(reject("Animated PNG is not supported for cleanup."));
            }
            b"eXIf" => {
                orientation_ok(payload)?;
                Some("PNG eXIf")
            }
            b"tEXt" => Some("PNG tEXt"),
            b"zTXt" => Some("PNG zTXt"),
            b"iTXt" => Some("PNG iTXt"),
            b"tIME" => Some("PNG tIME"),
            b"PLTE" => None,
            _ if tag[0].is_ascii_uppercase() => {
                return Err(reject("Unrecognized critical PNG chunk."));
            }
            _ => None,
        };
        if let Some(s) = label {
            removed.push(s.to_string());
        } else {
            out.extend_from_slice(&d[pos..end]);
        }
        pos = end;
    }
    Err(reject("Incomplete PNG structure."))
}

fn strip_jpeg(d: &[u8]) -> io::Result<(Vec<u8>, Vec<String>)> {
    let mut out = vec![0xff, 0xd8];
    let mut removed = vec![];
    let mut pos = 2;
    let mut sof = false;
    let mut components = 0usize;
    let mut count = 0usize;
    while pos < d.len() {
        count += 1;
        if count > 4096 {
            return Err(reject("Too many JPEG segments."));
        }
        let start = pos;
        if d[pos] != 0xff {
            return Err(reject("Invalid JPEG marker."));
        }
        while pos < d.len() && d[pos] == 0xff {
            pos += 1;
        }
        if pos >= d.len() {
            break;
        }
        let marker = d[pos];
        pos += 1;
        if marker == 0xd9
            || marker == 0xd8
            || marker == 0x00
            || (0xd0..=0xd7).contains(&marker)
            || marker == 0x01
            || pos + 2 > d.len()
        {
            return Err(reject("Unsupported JPEG marker or truncated image."));
        }
        let n = u16::from_be_bytes(d[pos..pos + 2].try_into().unwrap()) as usize;
        if n < 2 || pos + n > d.len() {
            return Err(reject("Truncated JPEG segment."));
        }
        let end = pos + n;
        let payload = &d[pos + 2..end];
        let label = match marker {
            0xc0 => {
                if sof
                    || payload.len() < 6
                    || payload[0] != 8
                    || payload[1..3] == [0, 0]
                    || payload[3..5] == [0, 0]
                {
                    return Err(reject("Invalid or unsupported baseline JPEG."));
                }
                components = payload[5] as usize;
                if !matches!(components, 1 | 3 | 4) || payload.len() != 6 + 3 * components {
                    return Err(reject("Unsupported JPEG component layout."));
                }
                sof = true;
                None
            }
            0xda => {
                if !sof
                    || payload.len() != 1 + 2 * components + 3
                    || payload[0] as usize != components
                    || payload[payload.len() - 3..] != [0, 63, 0]
                {
                    return Err(reject(
                        "Only single-scan sequential baseline JPEG is supported.",
                    ));
                }
                // The retained compressed image bytes must end directly at EOI. Never
                // silently ignore progressive scans or metadata following an image scan.
                let mut i = end;
                while i < d.len() {
                    if d[i] != 0xff {
                        i += 1;
                        continue;
                    }
                    let mut j = i + 1;
                    while j < d.len() && d[j] == 0xff {
                        j += 1
                    }
                    if j >= d.len() {
                        break;
                    }
                    match d[j] {
                        0x00 | 0xd0..=0xd7 => i = j + 1,
                        0xd9 if j + 1 == d.len() => {
                            out.extend_from_slice(&d[start..]);
                            return Ok((out, removed));
                        }
                        _ => {
                            return Err(reject(
                                "Additional JPEG scans, markers, or trailing bytes. Cleanup refused.",
                            ));
                        }
                    }
                }
                return Err(reject("JPEG EOI missing."));
            }
            0xe0 => {
                if !payload.starts_with(b"JFIF\0")
                    || payload.len() != 14
                    || payload[12] != 0
                    || payload[13] != 0
                {
                    return Err(reject(
                        "Nonstandard JPEG APP0 or thumbnail. Cleanup refused.",
                    ));
                }
                None
            }
            0xe1 if payload.starts_with(b"Exif\0\0") => {
                orientation_ok(&payload[6..])?;
                Some("JPEG EXIF")
            }
            0xe1 if payload.starts_with(b"http://ns.adobe.com/xap/1.0/\0")
                || payload.starts_with(b"http://ns.adobe.com/xmp/extension/\0") =>
            {
                if String::from_utf8_lossy(payload)
                    .to_ascii_lowercase()
                    .contains("orientation")
                {
                    return Err(reject(
                        "JPEG XMP contains orientation information. Normalize in an image editor before cleaning.",
                    ));
                }
                Some("JPEG XMP")
            }
            0xe2 if payload.starts_with(b"ICC_PROFILE\0") => None,
            0xed if payload.starts_with(b"Photoshop 3.0\0") => Some("JPEG Photoshop/IPTC"),
            0xee if payload.starts_with(b"Adobe") => None,
            0xfe => Some("JPEG comment"),
            0xc4 | 0xdb | 0xdd => None, // tables and restart interval
            _ => {
                return Err(reject(
                    "Unsupported JPEG segment or layout. Cleanup refused rather than risking output corruption.",
                ));
            }
        };
        if let Some(s) = label {
            removed.push(s.to_string())
        } else {
            out.extend_from_slice(&d[start..end])
        }
        pos = end;
    }
    Err(reject("Incomplete JPEG structure."))
}

pub(crate) fn output_path(path: &Path) -> io::Result<std::path::PathBuf> {
    // Resolve the parent first; never follow an existing destination file.
    #[cfg(windows)]
    if matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if !matches!(p.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
    {
        return Err(reject("UNC and device output paths are not supported."));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    crate::check_local(parent)?;
    let parent = fs::canonicalize(parent)?;
    #[cfg(windows)]
    if matches!(parent.components().next(),Some(std::path::Component::Prefix(p)) if !matches!(p.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::VerbatimDisk(_)))
    {
        return Err(reject("Resolved output directory is not local."));
    }
    let name = path
        .file_name()
        .ok_or_else(|| reject("A new output filename is required."))?;
    if !crate::portable_file_name(name) {
        return Err(reject(
            "Alternate stream, reserved device or invalid output filename.",
        ));
    }
    Ok(parent.join(name))
}
pub fn clean_image_file(
    source: &Path,
    destination: &Path,
    expected_sha: Option<&str>,
) -> io::Result<CopyReport> {
    let bytes = read_source(source)?;
    if bytes.len() > FILE_LIMIT {
        return Err(reject("Image exceeds 32 MiB."));
    }
    let src_name = source.file_name().unwrap_or_default().to_string_lossy();
    let dst_name = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let before = inspect(&src_name, &bytes);
    if expected_sha.is_some_and(|h| h != before.sha256) {
        return Err(reject("Source changed since inspection; scan again."));
    }
    let valid_ext = |name: &str| match before.format {
        "JPEG" => matches!(crate::ext(name).as_str(), "jpg" | "jpeg"),
        "PNG" => crate::ext(name) == "png",
        _ => false,
    };
    if !valid_ext(&src_name) || !valid_ext(&dst_name) {
        return Err(reject(
            "Source and destination extensions must match supported image format.",
        ));
    }
    let (clean, removed) = strip_image(&bytes)?;
    let after = inspect(&dst_name, &clean);
    if after.findings.iter().any(|f| {
        matches!(
            f.code,
            "gps"
                | "exif_identity"
                | "jpeg_app1"
                | "jpeg_extra"
                | "png_exif"
                | "png_text"
                | "png_time"
        )
    }) {
        return Err(reject(
            "Re-inspection found remaining targeted metadata; no copy written.",
        ));
    }
    let output = output_path(destination)?;
    // create_new refuses all existing names, including the source, hard links and
    // existing symlink targets. Never truncate or change a source.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)?;
    file.write_all(&clean)
        .and_then(|_| file.sync_all())
        .map_err(|_| {
            reject("Failed writing the new copy; an incomplete copy may remain. Do not share it.")
        })?;
    drop(file);
    let reread = read_source(&output)
        .map_err(|_| reject("Could not re-read newly written copy. Do not share it."))?;
    if reread != clean {
        return Err(reject("Output read-back mismatch. Do not share this copy."));
    }
    if read_source(source).map_err(|_| {
        reject("Could not re-read source after writing. Copy exists; rescan before sharing.")
    })? != bytes
    {
        return Err(reject(
            "Source changed during cleanup. New copy exists but should be rescanned before sharing.",
        ));
    }
    Ok(CopyReport {
        source: before,
        output: after,
        removed,
        scope: "Selected metadata blocks removed; original image coding bytes retained. Output re-inspected and read back. Not full anonymization: pixels, preserved metadata, and filesystem attributes are not certified.",
    })
}
