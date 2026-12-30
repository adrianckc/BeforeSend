# Preview verification, 30 December 2026 HKT

Local Windows x64 (Rust 1.101.0 MSVC). Scope: preview only.

- 25 independent Rust integration regression tests passed: text/secret matching and masked output, Office structure, ZIP bounds/traversal/depth, malformed inputs, PNG chunks/CRC, JPEG metadata, PDF raw keywords, SHA-256, demo.
- Six generated standard-format files (Pillow, openpyxl, python-docx, zipfile) passed expected-code checks using the actual release CLI. GPS detected in both JPEG and PNG, hidden worksheet/row in Excel, core properties in Word, PDF keyword hint, and credential plus nested spreadsheet findings in ZIP. All six input hashes remained unchanged; matched demo credential value absent from JSON. Reproduce via `python tests/generate-fixtures.py` with these optional packages installed.
- Actual Windows desktop WebView2 demo exercised through a temporary loopback-only test endpoint: three synthetic reports, five findings, two partial reports. Save button enabled; no page errors or HTTP request observed during the sample interaction. Screenshot is the actual UI with synthetic data. Not a full network packet capture. Native file picker/drop and JSON-save flow not yet independently end-to-end tested.
- Cargo.lock: 299 registry package/version pairs checked against public OSV querybatch on the same date; no returned vulnerability IDs. This does not verify OS, runtime, package provenance or unknown vulnerabilities.
- Windows-filtered Cargo metadata: 116 dependency entries inventoried with upstream license texts. Microsoft.Web.WebView2 1.0.3800.47 official SDK's x64 loader hash matched corresponding crate static loader; SDK terms and notices, Rust library copyright report included. This is a technical inventory, not a legal opinion.
- Windows executable unsigned. Runtime and supported VC++ Redistributable are prerequisites, not included. Linux CI is intended to validate CLI and offline tests, not the GUI.

Known limitations: see README. No result implies safe sharing, complete redaction testing, hostile file isolation, complete PII or credentials detection, or production readiness.

- Final build: cargo fmt and cargo clippy --all-targets -- -D warnings passed; 25/25 tests rechecked, actual generated-file fixture test and Windows demo rechecked.
