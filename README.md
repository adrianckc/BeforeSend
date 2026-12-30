# BeforeSend

**Know what goes with your files.** A local-first, read-only file privacy preflight, written in Rust. Check selected attachments before emailing them, publishing them, or feeding them to an AI tool. No account or model API.

[Download the Windows x64 preview](https://github.com/adrianckc/BeforeSend/releases) · [中文簡介](README.zh-HK.md) · [Coverage and limitations](#what-it-checks)

![Actual Windows desktop app displaying three synthetic demo reports](docs/preview.png)

## Get started

1. Download the Windows x64 ZIP from Releases and verify its SHA-256 against the published checksum.
2. Extract the whole folder. Open `beforesend-desktop.exe` as a normal Windows user. This is an **unsigned early preview**; inspect the source and verify the download. Do not disable security software. Requires the Microsoft Edge WebView2 Runtime and the supported Microsoft Visual C++ x64 Redistributable. Neither is bundled.
3. Click **Try sample** for three intentionally synthetic examples. Then choose or drop local copies of your own files. Review both findings and limitations.
4. Save an optional JSON report to a new path. It includes filenames, member paths and hashes; review those before sharing. It does not print detected credential values.

The CLI is available separately in the same Windows ZIP:

```powershell
.\beforesend.exe --demo
.\beforesend.exe scan C:\Example\photo.jpg C:\Example\document.xlsx
```

Exit 0: no configured findings and no reported coverage limitations. Exit 2: review needed or partial coverage. Exit 1: command misuse. A zero finding count never certifies safety.

## What it checks

| Type | Configured checks | Important gaps |
|---|---|---|
| JPEG | APP1 EXIF/XMP, EXIF GPS/device/creator/date, APP13, comments | Pre-scan metadata only, no pixel/OCR or trailing scan analysis |
| PNG | EXIF/GPS, text chunks, CRC and basic chunk boundaries | No pixel decoding or compressed text expansion |
| DOCX | Core properties, revisions, comments, embedded objects, external links | No render, full content DLP, macro execution or all Office internals |
| XLSX | Hidden and very hidden sheets, hidden rows/columns, core properties, embeds, external links | No full spreadsheet or data-cache analysis |
| PPTX | Speaker-note text, comments, core properties, embeds, external links | No slide rendering or complete content analysis |
| PDF | Raw metadata, Redact, attachment and encryption keyword **hints** | **No PDF stream decoding, text extraction or redaction integrity verification. Always partial.** Keywords can yield false positives and misses. |
| ZIP | Suspicious filenames, traversal/ambiguous paths and supported member checks inside strict budgets | Not an extractor; unknown/encrypted/oversize/deeper members are skipped and reported |
| UTF-8 text | Credential-like assignments and private-key markers | Regex heuristics only; many secrets and other PII can be missed |

This preview is **inspect-only**; it does not sanitize, edit, delete, repair or guarantee safe sharing. It never follows external document relationships or executes embedded content. For PDF redaction, use a trusted redaction tool and independent validation. For Office, use Document Inspector on a separate copy. For image cleanup, export a separate copy with a trusted editor and verify.

### Limits and privacy

- 50 explicitly selected files per batch; 32 MiB per file, 500 members per ZIP, 2 MiB per member, 12 MiB aggregate expanded bytes per top-level file, bounded archive depth. Reports cap at 200 findings and 50 limitation messages per file.
- Files are processed locally; no network client, telemetry, model API or remote content in the UI. Native WebView2 runtime/OS can independently make maintenance requests. Use local copies: UNC and known offline/reparse attributes are rejected, but mapped drives, provider-specific hydration and filesystem races are not fully classified.
- The app does not intentionally persist report content except when you choose **Save JSON report**. Windows and WebView2 may maintain ordinary runtime state. Reports include filenames and hashes, which may themselves be identifying.
- Reports distinguish `review`, `partial`, and `no_findings`. A partial report can still contain high-risk findings.
- No claim of complete DLP, malware detection, anonymization or airtight sandboxing. Treat hostile files with a separate isolated environment; parser errors and limits are reported, not certified clean.

## Build and test

Rust 1.92+ (Windows tested with 1.101.0 MSVC), Windows Visual Studio Build Tools for the desktop, and WebView2 Runtime for launching the app.

```sh
cargo test --locked
cargo build --release --locked
```

The CLI builds on Windows/Linux; desktop is Windows-only. See [verification](docs/VERIFICATION.md). This release is a candidate preview, not production assurance.

## License

Original BeforeSend code is dual-licensed at your choice under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Copyright 2026 Adrian Choy. Third-party dependencies and the bundled WebView2 static loader retain their own terms; see [Notices](Notices/ThirdParty.txt) and the SDK license/notice in the same directory.

Contributions are welcome. See [SECURITY.md](SECURITY.md) before reporting a vulnerability. Please use synthetic samples in public issues.
