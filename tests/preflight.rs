use beforesend::{FILE_LIMIT, demo, inspect, inspect_file};
use std::io::{Cursor, Write};
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, body) in entries {
        z.start_file(*path, o).unwrap();
        z.write_all(body).unwrap();
    }
    z.finish().unwrap().into_inner()
}
fn codes(r: &beforesend::Report) -> Vec<&str> {
    r.findings.iter().map(|f| f.code).collect()
}
fn chunk(t: &[u8; 4], body: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut crc = crc32fast::Hasher::new();
    crc.update(t);
    crc.update(body);
    out.extend_from_slice(t);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc.finalize().to_be_bytes());
}
fn sample_png() -> Vec<u8> {
    let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], &mut d);
    chunk(b"tEXt", b"Author\0Synthetic Author", &mut d);
    chunk(
        b"IDAT",
        &[
            0x78, 0x9c, 0x63, 0x60, 0x60, 0x60, 0x00, 0x00, 0x00, 0x04, 0x00, 0x01,
        ],
        &mut d,
    );
    chunk(b"IEND", &[], &mut d);
    d
}
#[test]
fn clean_text_no_match() {
    let r = inspect("a.txt", b"Hello world");
    assert_eq!(r.status(), "no_findings");
}
#[test]
fn secrets_masked() {
    let secret = "DEMO_ONLY_12345";
    let r = inspect("a.env", format!("password={secret}").as_bytes());
    assert!(codes(&r).contains(&"possible_secret"));
    assert!(!serde_json::to_string(&r).unwrap().contains(secret));
}
#[test]
fn malformed_utf8() {
    assert_eq!(inspect("a.txt", b"\xff").status(), "partial");
}
#[test]
fn unsupported() {
    assert_eq!(inspect("a.exe", b"MZtest").status(), "partial");
}
#[test]
fn oversize() {
    assert_eq!(
        inspect("huge.txt", &vec![0; FILE_LIMIT + 1]).status(),
        "partial"
    );
}
#[test]
fn missing_file() {
    assert_eq!(
        inspect_file(std::path::Path::new("no-such-fixture-29b5.txt")).status(),
        "partial"
    );
}
#[test]
fn jpeg_app1() {
    let r = inspect("photo.jpg", b"\xff\xd8\xff\xe1\x00\x08Exif\0\0\xff\xda");
    assert!(codes(&r).contains(&"jpeg_app1"));
    assert_eq!(r.status(), "partial");
}
#[test]
fn jpeg_truncated() {
    assert_eq!(
        inspect("p.jpg", b"\xff\xd8\xff\xe1\xff\xff").status(),
        "partial"
    );
}
#[test]
fn image_mismatch() {
    assert!(
        inspect("p.zip", &sample_png())
            .limitations
            .iter()
            .any(|l| l.contains("Extension"))
    );
}
#[test]
fn png_text() {
    assert!(codes(&inspect("p.png", &sample_png())).contains(&"png_text"));
}
#[test]
fn png_crc() {
    let mut b = sample_png();
    b[20] ^= 1;
    assert!(
        inspect("p.png", &b)
            .limitations
            .iter()
            .any(|l| l.contains("checksum"))
    );
}
#[test]
fn pdf_redaction_is_partial() {
    let r = inspect(
        "redacted.pdf",
        b"%PDF-1.4\n/Author (Synthetic) /Subtype /Redact /EmbeddedFile",
    );
    assert_eq!(r.status(), "partial");
    for c in ["pdf_redact_hint", "pdf_metadata_hint", "pdf_embedded_hint"] {
        assert!(codes(&r).contains(&c));
    }
}
#[test]
fn pdf_no_false_safe() {
    assert_eq!(inspect("blank.pdf", b"%PDF-1.4").status(), "partial");
}
#[test]
fn excel_hidden() {
    let d = zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        (
            "xl/workbook.xml",
            b"<w:sheets xmlns:w='urn:test'><w:sheet state='veryHidden'/></w:sheets>",
        ),
        (
            "xl/worksheets/sheet1.xml",
            b"<worksheet><row hidden='1'/></worksheet>",
        ),
    ]);
    let r = inspect("sheet.xlsx", &d);
    assert!(codes(&r).contains(&"excel_hidden_sheet"));
    assert!(codes(&r).contains(&"excel_hidden_cells"));
}
#[test]
fn word_revision() {
    let d = zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        (
            "word/document.xml",
            b"<w:document xmlns:w='urn:test'><w:del/><w:ins/></w:document>",
        ),
        ("word/comments.xml", b"<comments/>"),
        (
            "docProps/core.xml",
            b"<coreProperties><creator>Demo</creator></coreProperties>",
        ),
    ]);
    let r = inspect("word.docx", &d);
    for c in ["word_revisions", "office_comments", "office_author"] {
        assert!(codes(&r).contains(&c));
    }
}
#[test]
fn office_dtd_rejected() {
    let d = zip(&[
        ("[Content_Types].xml", b"<Types/>"),
        (
            "word/document.xml",
            b"<!DOCTYPE a [<!ENTITY x SYSTEM 'file:///test'>]><a>&x;</a>",
        ),
    ]);
    assert!(
        inspect("word.docx", &d)
            .limitations
            .iter()
            .any(|l| l.contains("DTD"))
    );
}
#[test]
fn office_external_link() {
    let d=zip(&[("[Content_Types].xml",b"<Types/>"),("word/document.xml",b"<document/>"),("word/_rels/document.xml.rels",b"<Relationships><Relationship TargetMode='External' Target='https://example.invalid'/></Relationships>")]);
    let r = inspect("word.docx", &d);
    assert!(codes(&r).contains(&"office_external_link"));
    assert!(
        !serde_json::to_string(&r)
            .unwrap()
            .contains("example.invalid")
    );
}
#[test]
fn archive_nested() {
    let d = zip(&[
        ("reports/photo.png", &sample_png()),
        (".env", b"password=DEMO_PLACEHOLDER"),
        ("normal.txt", b"hello"),
    ]);
    let r = inspect("bundle.zip", &d);
    for c in ["png_text", "sensitive_filename", "possible_secret"] {
        assert!(codes(&r).contains(&c));
    }
}
#[test]
fn archive_traversal() {
    let d = zip(&[("../demo.txt", b"demo"), ("C:/demo.txt", b"")]);
    assert!(codes(&inspect("bundle.zip", &d)).contains(&"archive_unsafe_path"));
}
#[test]
fn archive_budget() {
    let huge = vec![b'a'; 2 * 1024 * 1024 + 1];
    let d = zip(&[("big.txt", &huge)]);
    assert!(
        inspect("bundle.zip", &d)
            .limitations
            .iter()
            .any(|l| l.contains("budget"))
    );
}
#[test]
fn archive_bad() {
    assert_eq!(inspect("bundle.zip", b"PK\x03\x04bad").status(), "partial");
}
#[test]
fn archive_depth() {
    let a = zip(&[("a.txt", b"hello")]);
    let b = zip(&[("a.zip", &a)]);
    let c = zip(&[("b.zip", &b)]);
    assert!(
        inspect("c.zip", &c)
            .limitations
            .iter()
            .any(|l| l.contains("deeper"))
    );
}
#[test]
fn missing_office_package_parts() {
    let a = zip(&[("a.xml", b"<a/>")]);
    assert!(
        inspect("a.docx", &a)
            .limitations
            .iter()
            .any(|l| l.contains("expected Office"))
    );
}
#[test]
fn demo_case() {
    let d = demo();
    assert_eq!(d.len(), 3);
    assert!(codes(&d[0]).contains(&"excel_hidden_sheet"));
    assert!(codes(&d[1]).contains(&"possible_secret"));
    assert!(codes(&d[2]).contains(&"pdf_redact_hint"));
}
#[test]
fn stable_sha() {
    assert_eq!(
        inspect("a.txt", b"abc").sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
