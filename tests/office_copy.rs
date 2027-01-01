use beforesend::{inspect, inspect_file, office_copy::clean_office_file};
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
        let p = std::env::temp_dir().join(format!(
            "beforesend-office-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("original.docx"));
        let _ = fs::remove_file(self.0.join("review-copy.docx"));
        let _ = fs::remove_dir(&self.0);
    }
}
const TYPES:&[u8]=br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;
const RELS:&[u8]=br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;
const CORE:&[u8]=br#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator>demo@example.invalid</dc:creator></cp:coreProperties>"#;
const DOC:&[u8]=br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Visible demo body.</w:t></w:r></w:p></w:body></w:document>"#;
fn make(doc: &[u8], extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in [
        ("[Content_Types].xml", TYPES),
        ("_rels/.rels", RELS),
        ("docProps/core.xml", CORE),
        ("word/document.xml", doc),
    ]
    .iter()
    .chain(extra.iter())
    {
        z.start_file(*name, opts).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}
#[test]
fn core_copy_source_bound_and_member_payloads_unchanged() {
    let f = Fixture::new();
    let src = f.0.join("original.docx");
    let dst = f.0.join("review-copy.docx");
    let bytes = make(DOC, &[]);
    fs::write(&src, &bytes).unwrap();
    let report = inspect_file(&src);
    assert!(report.findings.iter().any(|f| f.code == "office_author"));
    assert!(clean_office_file(&src, &dst, &"0".repeat(64)).is_err() && !dst.exists());
    let r = clean_office_file(&src, &dst, &report.sha256).unwrap();
    assert_eq!(r.output.status(), "partial");
    assert!(!r.output.findings.iter().any(|f| f.code == "office_author"));
    assert_eq!(fs::read(&src).unwrap(), bytes);
    let out = fs::read(&dst).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(&out)).unwrap();
    let mut d = Vec::new();
    use std::io::Read;
    z.by_name("word/document.xml")
        .unwrap()
        .read_to_end(&mut d)
        .unwrap();
    assert_eq!(d, DOC);
    assert!(clean_office_file(&src, &dst, &report.sha256).is_err());
    assert_eq!(fs::read(&dst).unwrap(), out);
}
#[test]
fn refuses_high_risk_and_malformed_parts() {
    let f = Fixture::new();
    let src = f.0.join("original.docx");
    let dst = f.0.join("review-copy.docx");
    for bytes in [
        make(b"<wrong/>", &[]),
        make(DOC, &[("_xmlsignatures/sig1.xml", b"<Signature/>")]),
        make(DOC, &[("word/media/unsafe.xml", b"<!DOCTYPE x><x/>")]),
        make(DOC, &[("word/vbaProject.bin", b"synthetic")]),
        make(
            DOC,
            &[("word/extra.xml", b"<x>password=TEST_SYNTHETIC_42</x>")],
        ),
    ] {
        fs::write(&src, &bytes).unwrap();
        let r = inspect_file(&src);
        assert!(clean_office_file(&src, &dst, &r.sha256).is_err());
        assert!(!dst.exists());
        assert_eq!(fs::read(&src).unwrap(), bytes);
    }
}
#[test]
fn inspection_detects_new_office_metadata_without_values() {
    let bytes = make(
        DOC,
        &[
            (
                "docProps/custom.xml",
                b"<properties>synthetic@example.invalid</properties>",
            ),
            ("word/printerSettings/printerSettings1.bin", b"demo"),
            (
                "docProps/app.xml",
                b"<Properties><Company>DEMO ORGANIZATION</Company></Properties>",
            ),
        ],
    );
    let r = inspect("demo.docx", &bytes);
    for code in [
        "office_custom_data",
        "office_printer_settings",
        "office_extended_properties",
    ] {
        assert!(r.findings.iter().any(|f| f.code == code), "{code}");
    }
    let json = serde_json::to_string(&r).unwrap();
    assert!(!json.contains("synthetic@example.invalid") && !json.contains("DEMO ORGANIZATION"));
}
