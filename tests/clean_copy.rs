use beforesend::clean::{clean_image_file, strip_image};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
fn chunk(tag: &[u8; 4], v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(v.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(v);
    out.extend_from_slice(&crc32fast::hash(&out[4..]).to_be_bytes());
    out
}
fn png(extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
    d.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
    for e in extra {
        d.extend(e)
    }
    d.extend(chunk(
        b"IDAT",
        &[0x78, 0x9c, 0x63, 0x60, 0x60, 0x60, 0, 0, 0, 4, 0, 1],
    ));
    d.extend(chunk(b"IEND", &[]));
    d
}
fn marker(tag: u8, v: &[u8]) -> Vec<u8> {
    let mut d = vec![0xff, tag];
    d.extend_from_slice(&((v.len() + 2) as u16).to_be_bytes());
    d.extend_from_slice(v);
    d
}
fn jpeg(extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut d = vec![0xff, 0xd8];
    d.extend(marker(0xe0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    for e in extra {
        d.extend(e)
    }
    d.extend(marker(0xc0, &[8, 0, 1, 0, 1, 1, 1, 0x11, 0]));
    d.extend(marker(0xda, &[1, 1, 0, 0, 63, 0]));
    d.extend([0x23, 0xff, 0x00, 0x12, 0xff, 0xd9]);
    d
}
fn exif_with_orientation(v: u16) -> Vec<u8> {
    let mut d = b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    d.extend(v.to_le_bytes());
    d.extend([0, 0, 0, 0, 0, 0]);
    d
}
#[test]
fn png_copy_retains_all_non_target_chunks() {
    let data = png(vec![
        chunk(b"tEXt", b"Author\0Synthetic"),
        chunk(b"iTXt", b"Comment\0\0\0\0\0demo"),
        chunk(b"zTXt", b"Title\0\0demo"),
        chunk(b"tIME", &[0x07, 0xea, 1, 1, 0, 0, 0]),
        chunk(b"gAMA", &[0, 0, 0xb1, 0x8f]),
    ]);
    let (out, removed) = strip_image(&data).unwrap();
    assert_eq!(out, png(vec![chunk(b"gAMA", &[0, 0, 0xb1, 0x8f])]));
    assert_eq!(removed.len(), 4);
}
#[test]
fn png_invalid_crc_refused() {
    let mut d = png(vec![chunk(b"tEXt", b"key\0value")]);
    d[20] ^= 1;
    assert!(strip_image(&d).is_err());
}
#[test]
fn png_trailing_refused() {
    let mut d = png(vec![chunk(b"tEXt", b"key\0value")]);
    d.push(1);
    assert!(strip_image(&d).is_err());
}
#[test]
fn png_apng_refused() {
    assert!(
        strip_image(&png(vec![
            chunk(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0]),
            chunk(b"tEXt", b"A\0B")
        ]))
        .is_err()
    );
}
#[test]
fn png_orientation_refused() {
    assert!(strip_image(&png(vec![chunk(b"eXIf", &exif_with_orientation(6))])).is_err());
}
#[test]
fn png_exif_normal() {
    let (out, removed) =
        strip_image(&png(vec![chunk(b"eXIf", &exif_with_orientation(1))])).unwrap();
    assert_eq!(out, png(vec![]));
    assert_eq!(removed, vec!["PNG eXIf"]);
}
#[test]
fn png_unknown_critical_refused() {
    assert!(strip_image(&png(vec![chunk(b"ABCD", b"bad")])).is_err());
}
#[test]
fn empty_target_refused() {
    assert!(strip_image(&png(vec![])).is_err());
    assert!(strip_image(&jpeg(vec![])).is_err());
}
#[test]
fn jpeg_comment_and_exif_copies_encoded_scan() {
    let mut ex = b"Exif\0\0".to_vec();
    ex.extend(exif_with_orientation(1));
    let (out, removed) = strip_image(&jpeg(vec![
        marker(0xe1, &ex),
        marker(0xfe, b"demo comment"),
    ]))
    .unwrap();
    assert_eq!(out, jpeg(vec![]));
    assert_eq!(removed.len(), 2);
}
#[test]
fn jpeg_orientation_refused() {
    let mut ex = b"Exif\0\0".to_vec();
    ex.extend(exif_with_orientation(6));
    assert!(strip_image(&jpeg(vec![marker(0xe1, &ex)])).is_err());
}
#[test]
fn jpeg_nonstandard_app1_refused() {
    assert!(strip_image(&jpeg(vec![marker(0xe1, b"Unknown stuff")])).is_err());
}
#[test]
fn jpeg_mpf_refused() {
    assert!(strip_image(&jpeg(vec![marker(0xe2, b"MPF\0"), marker(0xfe, b"demo")])).is_err());
}
#[test]
fn jpeg_trailing_refused() {
    let mut d = jpeg(vec![marker(0xfe, b"demo")]);
    d.extend([0xff, 0xff]);
    assert!(strip_image(&d).is_err());
}
#[test]
fn jpeg_progressive_refused() {
    let mut d = jpeg(vec![marker(0xfe, b"demo")]);
    let i = d.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    d[i + 1] = 0xc2;
    assert!(strip_image(&d).is_err());
}
#[test]
fn jpeg_additional_scan_refused() {
    let mut d = jpeg(vec![marker(0xfe, b"demo")]);
    let i = d.len() - 2;
    d.splice(i..i, marker(0xda, &[1, 1, 0, 0, 63, 0]));
    assert!(strip_image(&d).is_err());
}
static N: AtomicU64 = AtomicU64::new(0);
fn dir() -> PathBuf {
    loop {
        let p = std::env::temp_dir().join(format!(
            "beforesend-copy-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        if fs::create_dir(&p).is_ok() {
            return p;
        }
    }
}
#[test]
fn create_new_preserves_source_and_existing_destination() {
    let d = dir();
    let input = d.join("source.png");
    let output = d.join("copy.png");
    let b = png(vec![chunk(b"tEXt", b"Author\0Demo")]);
    fs::write(&input, &b).unwrap();
    let first = clean_image_file(&input, &output, None).unwrap();
    assert_eq!(fs::read(&input).unwrap(), b);
    assert_eq!(fs::read(&output).unwrap(), png(vec![]));
    assert_eq!(first.output.status(), "partial");
    assert!(clean_image_file(&input, &output, None).is_err());
    assert!(clean_image_file(&input, &input, None).is_err());
    assert_eq!(fs::read(&input).unwrap(), b);
    fs::remove_file(input).unwrap();
    fs::remove_file(output).unwrap();
    fs::remove_dir(d).unwrap();
}
#[test]
fn source_changed_or_bad_extension_writes_nothing() {
    let d = dir();
    let input = d.join("source.png");
    let wrong = d.join("copy.jpg");
    let output = d.join("copy.png");
    fs::write(&input, png(vec![chunk(b"tEXt", b"Author\0Demo")])).unwrap();
    assert!(clean_image_file(&input, &output, Some("wrong hash")).is_err());
    assert!(!output.exists());
    assert!(clean_image_file(&input, &wrong, None).is_err());
    assert!(!wrong.exists());
    fs::remove_file(input).unwrap();
    fs::remove_dir(d).unwrap();
}
#[test]
fn unsupported_format_writes_nothing() {
    let d = dir();
    let input = d.join("source.pdf");
    let output = d.join("copy.pdf");
    fs::write(&input, b"%PDF-1.4").unwrap();
    assert!(clean_image_file(&input, &output, None).is_err());
    assert!(!output.exists());
    fs::remove_file(input).unwrap();
    fs::remove_dir(d).unwrap();
}

#[test]
fn output_ads_and_reserved_device_paths_refused() {
    let d = dir();
    let input = d.join("source.png");
    let bytes = png(vec![chunk(b"tEXt", b"Author\\0Demo")]);
    fs::write(&input, &bytes).unwrap();
    assert!(clean_image_file(&input, &d.join("source.png:copy.png"), None).is_err());
    assert!(clean_image_file(&input, &d.join("NUL.png"), None).is_err());
    assert_eq!(fs::read(&input).unwrap(), bytes);
    fs::remove_file(input).unwrap();
    fs::remove_dir(d).unwrap();
}
