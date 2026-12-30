# BeforeSend

**Know what goes with your files.** A local-first file privacy preflight and limited image metadata-copy tool, written in Rust. Check selected attachments before emailing them, publishing them, or feeding them to an AI tool. No account or model API.

[Download the Windows x64 preview](https://github.com/adrianckc/BeforeSend/releases) · [中文簡介](README.zh-HK.md) · [Coverage and limitations](#what-it-checks)

![Actual Windows desktop app showing a synthetic high-risk and partial report with aggregate summary export](docs/preview-share-summary.png)

[Previous image-copy walkthrough](docs/preview-clean-copy.png)

## Get started

1. Download the Windows x64 ZIP from Releases and verify its SHA-256 against the published checksum.
2. Extract the whole folder. Open `beforesend-desktop.exe` as a normal Windows user. This is an **unsigned early preview**; inspect the source and verify the download. Do not disable security software. Requires the Microsoft Edge WebView2 Runtime and the supported Microsoft Visual C++ x64 Redistributable. Neither is bundled.
3. Click **Try sample** for three intentionally synthetic examples. Then choose or drop local copies of your own files. Review both findings and limitations.
4. Select one eligible JPEG or PNG and click **Create image copy**. Choose a new filename; the original remains unchanged. Review both reports and all limits.
5. Save a detailed JSON report locally, or select **Save share summary** for aggregate-only findings. Detailed reports include filenames, member paths and hashes; finding messages omit matched values. The aggregate summary excludes these identifiers but counts may disclose context. Both require new output filenames.

The CLI is available separately in the same Windows ZIP:

```powershell
.\beforesend.exe --demo
.\beforesend.exe scan C:\Example\photo.jpg C:\Example\document.xlsx
.\beforesend.exe scan-summary C:\Example\photo.jpg C:\Example\document.xlsx
.\beforesend.exe clean-image C:\Example\photo.jpg C:\Example\photo.cleaned.jpg
```

Exit 0: no configured findings and no reported coverage limitations. Exit 2: review needed or partial coverage. Exit 1: command misuse or copy refusal/failure. For clean-image, exit 0 indicates selected metadata removed, re-inspection and read-back succeeded; it does not assert complete privacy. A zero finding count never certifies safety.

## What it checks

| Type | Configured checks | Important gaps |
|---|---|---|
| JPEG | APP1 EXIF/XMP, EXIF GPS/device/creator/date, APP13, comments | Pre-scan metadata only, no pixel/OCR or trailing scan analysis |
| PNG | EXIF/GPS, text and timestamp chunks, CRC, transparency/animation hints and basic chunk boundaries | No pixel decoding or compressed text expansion |
| DOCX | Core properties, revisions, comments, embedded objects, external links | No render, full content DLP, macro execution or all Office internals |
| XLSX | Hidden and very hidden sheets, hidden rows/columns, core properties, embeds, external links | No full spreadsheet or data-cache analysis |
| PPTX | Speaker-note text, comments, core properties, embeds, external links | No slide rendering or complete content analysis |
| PDF | Raw metadata, Redact, attachment and encryption keyword **hints** | **No PDF stream decoding, text extraction or redaction integrity verification. Always partial.** Keywords can yield false positives and misses. |
| ZIP | Suspicious filenames, traversal/ambiguous paths and supported member checks inside strict budgets | Not an extractor; unknown/encrypted/oversize/deeper members are skipped and reported |
| UTF-8 text | Credential-like assignments, private-key markers, email-address hints, Luhn-valid payment-card-like numbers | Heuristics only; false positives and misses expected. |

The v0.2 preview added a **narrow, lossless image metadata-copy mode**. It does not change, delete or replace the original, and does not guarantee safe sharing.

## Share summary and privacy hints (v0.3)

- The local detailed report is evidence for your own review, not suitable for forwarding unchanged. The **share summary** exports aggregate report/finding counts, high-risk counts, coverage-limit counts and producer-defined finding codes only. It does not serialize filenames, member paths, SHA-256, raw byte sizes, source snippets or dynamic limitation strings. Counts may still reveal context; review before sending. A before/after comparison counts as two reports, not two original files.
- High-risk findings and coverage limits are independent. A partially inspected report with high-risk findings displays **HIGH + PARTIAL**; high-risk reports start expanded. The original status and detailed JSON semantics remain unchanged.
- UTF-8 supported text, selected OOXML XML and supported uncompressed PNG text payloads are inspected for email-address-like patterns and 13–19 digit numbers (optionally spaces/hyphens) passing a Luhn checksum. Findings not quoting the matched values are heuristics, not proof of personal data or a payment card. Unrelated numbers may match; obfuscated, internationalized, split XML, binary, encrypted, compressed, image and PDF contents may be missed. Detailed report paths/filenames can themselves contain sensitive values.
- Summary and detailed file saving refuse existing outputs, non-JSON output names and known reserved device/alternate streams. No automatic sending or copying to clipboard. If a write fails, an incomplete new file may remain.
- CLI `scan-summary` preserves the original scan exit codes; only its JSON output changes. It does not clean source files.

## Image copies (v0.2)

- JPEG: supported single-scan baseline layouts only. Remove EXIF, XMP (where orientation is not indicated), Photoshop/IPTC and comments; retain image coding bytes, JFIF/ICC/Adobe structures. Reject progressive/multi-scan JPEG, unknown segment types, MPO/MPF and trailing bytes, non-normal or unparseable EXIF orientation, and unsupported thumbnails.
- Static PNG: remove EXIF, textual chunks (tEXt/zTXt/iTXt) and tIME. Keep encoded IDAT data, color profiles and other retained chunks. Reject invalid CRC, trailing bytes, APNG, unknown critical chunks and non-normal EXIF orientation.
- Transparent pixels may still contain nonvisible RGB data. The scanner flags alpha/transparency and the copy **does not** erase pixel content, steganography, visible text or other retained metadata. Use separate pixel-redaction tools for that purpose.
- No existing filename is overwritten. Output alternate-data-stream and reserved Windows device filenames are refused. Check the original and output digests, re-inspect the new output, and confirm the source has not changed between inspection/copy. Refusals create no output before writing; I/O failures may leave an incomplete new file, explicitly reported as not shareable. A source that changes after writing triggers a rescan warning.
- JPEG and PNG outputs remain **PARTIAL** coverage because full decoded content is not scanned. Only supported metadata blocks were removed. No complete anonymity claim. PDF and Office remain inspect-only.

It never follows external document relationships or executes embedded content. For PDF redaction, use a trusted redaction tool and independent validation. For Office, use Document Inspector on a separate copy. For image cleanup, export a separate copy with a trusted editor and verify.

### Limits and privacy

- 50 explicitly selected files per batch; 32 MiB per file, 500 members per ZIP, 2 MiB per member, 12 MiB aggregate expanded bytes per top-level file, bounded archive depth. Reports cap at 200 findings and 50 limitation messages per file.
- Files are processed locally; no network client, telemetry, model API or remote content in the UI. Native WebView2 runtime/OS can independently make maintenance requests. Use local copies: UNC and known offline/reparse attributes are rejected, but mapped drives, provider-specific hydration and filesystem races are not fully classified.
- The app only intentionally writes an explicitly selected new image copy or a manually saved report. Windows and WebView2 may maintain ordinary runtime state. Detailed reports include filenames and hashes, which may themselves be identifying; summary counts may also disclose context.
- Reports distinguish `review`, `partial`, and `no_findings`. A partial report can still contain high-risk findings.
- No claim of complete DLP, malware detection, anonymization or airtight sandboxing. Treat hostile files with a separate isolated environment; parser errors and limits are reported, not certified clean.

## Build and test

Rust 1.92+ (Windows tested with 1.101.0 MSVC), Windows Visual Studio Build Tools for the desktop, and WebView2 Runtime for launching the app.

```sh
cargo test --locked
cargo build --release --locked
```

The CLI builds on Windows/Linux; desktop is Windows-only. You can also start the desktop with beforesend-desktop.exe --open FILE for an explicit local path. See [verification](docs/VERIFICATION.md). This release is a candidate preview, not production assurance.

## License

Original BeforeSend code is dual-licensed at your choice under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Copyright 2026 Adrian Choy. Third-party dependencies and the bundled WebView2 static loader retain their own terms; see [Notices](Notices/ThirdParty.txt) and the SDK license/notice in the same directory.

Contributions are welcome. See [SECURITY.md](SECURITY.md) before reporting a vulnerability. Please use synthetic samples in public issues.
