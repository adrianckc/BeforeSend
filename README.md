# BeforeSend

> Local 1.1.0-rc.1 candidate: [folder/ZIP inspection](docs/SHARE_BUNDLE_CANDIDATE.md) and [Office core-property candidate](docs/OFFICE_COPY_CANDIDATE.md). See [optional file-type advisory and verification](docs/ADVISORY_CANDIDATE.md). The release link below remains public Stable 1.0.0. The candidate is not published or signed.

**Check before sharing.** Inspect selected files for privacy risks before emailing, publishing, or uploading to AI. Batch-clean eligible images and verify separate copies. The Rust app works offline, with no account or model API. It leaves source bytes in place.

[Download Windows x64](https://github.com/adrianckc/BeforeSend/releases/tag/v1.0.0) · [Windows quickstart and optional Send To shortcut](docs/QUICKSTART.md) · [香港繁中](README.zh-HK.md) · [Validation and open gates](docs/ROADMAP_VALIDATION.md)

![Windows WebView2 demo with synthetic files](docs/rc-demo.png)

## Get started

Download the unsigned Windows x64 ZIP from Releases, verify against the separate SHA-256 file and extract the folder. Open beforesend-desktop.exe, then try the built-in example. Requires WebView2 and the VC++ x64 runtime. Do not disable security software. **Partial** always means incomplete coverage. High risk and partial can occur together.

The CLI is available separately in the same Windows ZIP:

```powershell
.\beforesend.exe --demo
.\beforesend.exe scan C:\Example\photo.jpg C:\Example\document.xlsx
.\beforesend.exe scan-summary C:\Example\photo.jpg C:\Example\document.xlsx
.\beforesend.exe clean-image C:\Example\photo.jpg C:\Example\photo.cleaned.jpg
.\beforesend.exe clean-batch C:\Example\NewCopies C:\Example\a.png C:\Example\b.jpg
.\beforesend.exe ocr C:\Example\a.png
.\beforesend.exe mask C:\Example\a.png C:\Example\masked.png 12,20,36,18 50,50,8,8
.\beforesend.exe pdf-text C:\Trusted\python.exe C:\Trusted\Lib\site-packages C:\Example\file.pdf
```

For the local candidate, scan a selected folder with `scan-folder FOLDER` or `scan-folder-summary FOLDER`; create a reviewed single-file Office core-property copy using `clean-office INPUT NEW_OUTPUT REVIEWED_SHA256`. These operations do not certify privacy.

Exit 0: no configured findings and no reported coverage limitations. Exit 2: review needed or partial coverage. Exit 1: command misuse or copy refusal/failure. For clean-image, exit 0 indicates selected metadata removed, re-inspection and read-back succeeded; it does not assert complete privacy. A zero finding count never certifies safety.

### Commands

- **clean-batch** takes an explicit existing local folder followed by 1–50 selected files. All scan snapshots precede copying. Progress goes to stderr. Enter q and press Return to cancel between copies. The desktop shows **Batch copies** after selecting multiple files. Results follow selection order. Each supported image targets stem.cleaned.ext with no automatic renaming. Review copied_partial, collision, unsupported, failed and cancelled individually. Only verified copies have output reports. Copy commands return 0 on successful writes and 1 on any refusal, failure or cancellation. Never share failed or incomplete outputs.
- **ocr** uses Windows OCR on one eligible image and returns partial even for recognized text. Only hints enter the report. No language packs are installed. **mask** accepts 1–32 rectangles in original pixels, X,Y,width,height from the top left. On the desktop, drag on the scaled preview or enter precise coordinates. The new opaque PNG is flattened onto white with black masks, stripped of metadata and decoded again for pixel checks. Color profiles are discarded. Inspect at full size including margins. Other areas are never certified. Both commands require Windows, a supported single-frame image, at most 8 million pixels and at most 8192 per side. OCR also has OS limits.
- **pdf-text** is CLI-only. Explicitly supply absolute local paths to a trusted Python executable and a trusted package directory containing **pypdf 7.4.2** (other versions refused before import). No path discovery or installation. On POSIX, explicitly supply the real interpreter path (not a venv symlink) and the trusted local package directory; symbolic links and linked ancestors are refused. The embedded helper uses isolated mode with site initialization disabled. Tested with CPython 3.14 and pypdf 7.4.2 (BSD-3-Clause), neither bundled. The pinned version includes the fix for [GHSA-rvrg-hgq3-7xhv](https://github.com/py-pdf/pypdf/security/advisories/GHSA-rvrg-hgq3-7xhv). This is not a complete security audit. Uses stdin and stdout, 8 MiB PDF input, 32 pages, 512 KiB extracted UTF-8, 256 MiB process memory limit on Windows x64 or address space on Linux, 10 s process timeout. Failure to enforce limits skips extraction. Text is transient. Empty pages, encrypted, malformed, unsupported or limited documents remain partial. Do not use a runtime or packages supplied by a document sender.
- **scan** and **scan-summary** never launch helpers. Detection includes direct adjacent OOXML text runs in supported paragraphs and shared strings, selected hidden text/slide structures, revisions, notes, comments, embeds and relationship hints. Checks for one- or two-letter Hong Kong ID formats with modulo-11 checksum, labelled or +852 phone numbers and credential-like assignments are heuristics. Split fields, scripts, unlabelled numbers, different layouts and encodings can evade checks. Valid checksums can match unrelated text.

## What it checks

| Type | Configured checks | Important gaps |
|---|---|---|
| JPEG | APP1 EXIF/XMP, EXIF GPS/device/creator/date, APP13, comments | Pre-scan metadata only, no pixel/OCR or trailing scan analysis |
| PNG | EXIF/GPS, text and timestamp chunks, CRC, transparency/animation hints and basic chunk boundaries | No pixel decoding or compressed text expansion |
| DOCX | Core properties, revisions, comments, embedded objects, external links | No render, full content DLP, macro execution or all Office internals |
| XLSX | Hidden and very hidden sheets, hidden rows/columns, core properties, embeds, external links | No full spreadsheet or data-cache analysis |
| PPTX | Speaker-note text, comments, core properties, embeds, external links | No slide rendering or complete content analysis |
| PDF | Raw metadata, Redact, attachment and encryption keyword **hints** | **Default scan does not decode streams. Optional pdf-text inspects available text only. Redaction is never verified. Always partial.** Keywords can yield false positives and misses. |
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
- Transparent pixels may still contain nonvisible RGB data. The scanner flags alpha/transparency and the copy **does not** erase pixel content, steganography, visible text or other retained metadata. Use the separate Windows mask command for manually selected regions.
- No existing filename is overwritten. Output alternate-data-stream and reserved Windows device filenames are refused. Check the original and output digests, re-inspect the new output, and confirm the source has not changed between inspection/copy. Refusals create no output before writing; I/O failures may leave an incomplete new file, explicitly reported as not shareable. A source that changes after writing triggers a rescan warning.
- JPEG and PNG outputs remain **PARTIAL** coverage because full decoded content is not scanned. Only supported metadata blocks were removed. No complete anonymity claim. In public Stable 1.0.0, PDF and Office remain inspect-only. The local Office candidate adds only the bounded core-property copy described above.

It never follows external document relationships or executes embedded content. For PDF redaction, use a trusted redaction tool and independent validation. For Office, use Document Inspector on a separate copy. For image cleanup, export a separate copy with a trusted editor and verify.

### Limits and privacy

- 50 explicitly selected files per batch; 32 MiB per file, 500 members per ZIP, 2 MiB per member, 12 MiB aggregate expanded bytes per top-level file, bounded archive depth. Up to 4096 image segments or chunks. OOXML parts have a 100,000-node parse budget and a post-parse depth check of 128. Excess ZIP central directory signatures may cause conservative refusal. Reports cap at 200 findings and 50 limitation messages per file.
- Files are processed locally; no network client, telemetry, model API or remote content in the UI. Native WebView2 runtime/OS can independently make maintenance requests. Use local copies: UNC and known offline/reparse attributes are rejected, but mapped drives, provider-specific hydration and filesystem races are not fully classified.
- The app only intentionally writes explicitly requested new copies or manually saved reports. Windows and WebView2 may maintain ordinary runtime state. Detailed reports include filenames and hashes, which may themselves be identifying; summary counts may also disclose context.
- Reports distinguish `review`, `partial`, and `no_findings`. A partial report can still contain high-risk findings.
- No claim of complete DLP, malware detection, anonymization or airtight sandboxing. Treat hostile files with a separate isolated environment; parser errors and limits are reported, not certified clean.

## Build and test

Rust 1.92+ (Windows tested with 1.101.0 MSVC), Windows Visual Studio Build Tools for the desktop, and WebView2 Runtime for launching the app.

```sh
cargo test --locked --offline
cargo build --release --locked --offline
```

Offline builds require the locked cache. The CLI is tested on Windows and Linux. Windows-only OCR, masking and desktop UI require Windows. The desktop is Windows-only. You can also start the desktop with beforesend-desktop.exe --open FILE for an explicit local path. See [validation evidence](docs/ROADMAP_VALIDATION.md) and [historical checks](docs/VERIFICATION.md). Cross-platform CI and fresh Windows hosted-runner portable/native sample export gates passed on the release candidate; final release CI records are linked in Releases. A stable version is not a production security certification.

## License

Original BeforeSend code is dual-licensed at your choice under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Copyright 2026 Adrian Choy. Third-party dependencies and the bundled WebView2 static loader retain their own terms; see [Notices](Notices/ThirdParty.txt) and the SDK license/notice in the same directory.

Contributions are welcome. See [SECURITY.md](SECURITY.md) before reporting a vulnerability. Please use synthetic samples in public issues.
