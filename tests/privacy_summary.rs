use beforesend::{
    inspect,
    summary::{save_new_json, summarize},
};
use std::{
    fs,
    io::{Cursor, Write},
};
fn codes(r: &beforesend::Report) -> Vec<&str> {
    r.findings.iter().map(|f| f.code).collect()
}
fn archive(name: &str, body: &[u8]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file(name, zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(body).unwrap();
    z.finish().unwrap().into_inner()
}
#[test]
fn email_matches_and_hides_value() {
    let r = inspect("demo.csv", b"person+test@example.invalid,anonymized");
    assert!(codes(&r).contains(&"possible_email"));
    assert!(
        !serde_json::to_string(&r)
            .unwrap()
            .contains("person+test@example.invalid")
    );
}
#[test]
fn incomplete_email_not_matched() {
    assert!(
        !codes(&inspect(
            "a.txt",
            b"name@localhost or just @example.invalid"
        ))
        .contains(&"possible_email")
    );
}
#[test]
fn test_card_matches_and_hides_value() {
    for card in [
        "4111111111111111",
        "4111 1111 1111 1111",
        "4111-1111-1111-1111",
    ] {
        let r = inspect(
            "a.txt",
            format!("Synthetic sandbox card fixture: {card}").as_bytes(),
        );
        assert!(codes(&r).contains(&"possible_payment_card"), "{card}");
        assert!(!serde_json::to_string(&r).unwrap().contains(card));
    }
}
#[test]
fn invalid_card_not_matched() {
    for sample in [
        "4111111111111112",
        "0000000000000000",
        "12345",
        "123456789012345678901",
        "4111111111111111 0000",
        "9-4111111111111111-999",
    ] {
        assert!(
            !codes(&inspect("a.txt", sample.as_bytes())).contains(&"possible_payment_card"),
            "{sample}"
        );
    }
}
#[test]
fn office_and_nested_archive_hints() {
    let z = archive("private-contact.txt", b"demo@example.invalid");
    let r = inspect("private-customer.zip", &z);
    assert_eq!(r.status(), "partial");
    assert!(codes(&r).contains(&"possible_email"));
    let z = archive("word/document.xml", b"<w><p>demo@example.invalid</p></w>");
    assert!(codes(&inspect("a.docx", &z)).contains(&"possible_email"));
}
#[test]
fn summary_no_dynamic_data_and_counts_overlap() {
    let secret = "DEMO_PRIVATE_IDENTIFIER";
    let zip = archive(
        &format!("{secret}/contact.txt"),
        b"mail=demo@example.invalid\npassword=DEMO_NOT_REAL_12345",
    );
    let r = inspect(&format!("{secret}.zip"), &zip);
    let good = inspect("another-private.txt", b"hello");
    assert_eq!(r.status(), "partial");
    let json = serde_json::to_string(&summarize(&[r.clone(), good])).unwrap();
    assert!(!json.contains(secret));
    assert!(!json.contains(&r.sha256));
    assert!(!json.contains("another-private.txt"));
    assert!(!json.contains("demo@example.invalid"));
    assert!(!json.contains("DEMO_NOT_REAL_12345"));
    let s = summarize(&[r, inspect("x.txt", b"hello")]);
    assert_eq!(s.report_count, 2);
    assert_eq!(s.reports_with_findings, 1);
    assert_eq!(s.reports_with_high_findings, 1);
    assert_eq!(s.reports_with_coverage_limits, 1);
    assert_eq!(s.reports_no_configured_findings_or_reported_limits, 1);
    assert_eq!(s.finding_count, 2);
    assert_eq!(s.high_finding_count, 1);
    assert_eq!(s.findings_by_code["possible_email"], 1);
}
#[test]
fn summary_no_limit_text_and_no_size_fields() {
    let r = inspect("private-filename.exe", b"MZ uninspected");
    let mut r = r;
    r.limitations
        .push("secret private path never export".into());
    let s = serde_json::to_value(summarize(&[r])).unwrap();
    assert_eq!(s["report_count"], 1);
    assert_eq!(s["reports_with_coverage_limits"], 1);
    for key in [
        "file",
        "bytes",
        "sha256",
        "location",
        "limitations",
        "detail",
    ] {
        assert!(s.get(key).is_none());
    }
    assert!(!s.to_string().contains("secret private path"));
}
#[test]
fn summary_empty_is_explicit() {
    let s = summarize(&[]);
    assert_eq!(s.report_count, 0);
    assert_eq!(s.finding_count, 0);
}
#[test]
fn save_new_report_denies_existing_and_wrong_suffix() {
    let d = std::env::temp_dir().join(format!(
        "beforesend-summary-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&d).unwrap();
    let p = d.join("share.json");
    save_new_json(&p, b"{\"test\":true}").unwrap();
    assert!(save_new_json(&p, b"other").is_err());
    assert_eq!(fs::read(&p).unwrap(), b"{\"test\":true}");
    assert!(save_new_json(&d.join("wrong.txt"), b"{}").is_err());
    assert!(save_new_json(&d.join("CON.json"), b"{}").is_err());
    assert!(save_new_json(&d.join("a.json:stream.json"), b"{}").is_err());
    assert!(!d.join("wrong.txt").exists());
    fs::remove_file(&p).unwrap();
    fs::remove_dir(&d).unwrap();
}
