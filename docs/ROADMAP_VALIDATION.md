# BeforeSend local validation • 31 December 2026 HKT

All stages use the supplied isolated feature/v1-roadmap snapshot f12f1428b96b647d881377e45f087961b3b6b02e, tree 0af6e056c2cbbe1a57367c1ff9cb4955df16a73f. Clean starting status. The import identifies public v0.3.0 0a4dc9527cf9a51cef84ffcdd3403843615a5a77. That object is absent here (git diff returned bad object), so upstream equality remains unverified. No remote operations. Windows x64 MSVC, cached Rust, synthetic data. Baseline cargo test --locked --offline passed 53 tests and cargo build --locked --offline passed. Changed paths below are relative to the preceding checkpoint and include this log each time.

## v0.4 • batch

- Changed src/{batch.rs,lib.rs,main.rs,bin/beforesend-desktop.rs,ui.html}, tests/clean_copy.rs. Existing single-copy writer and aggregate schema unchanged.
- cargo test --locked --offline passed 55/55, cargo build --locked --offline passed. Fixed trailing whitespace after first cargo fmt diagnostic. python -P -B .local/native.py v04 passed after correcting the isolated desktop launch and folder Edit ID 1152. Real WebView2 --open twice on one generated PNG, native folder dialog, new file + collision, original bytes unchanged, demo. Evidence .local/v04-batch.png.
- clean-batch EXISTING_FOLDER FILE... takes the selection in order, appends .cleaned before the extension, returns 0 for all copies written and 1 on any refusal/cancellation. q then Enter cancels between writes, after initial scans. Verified digest mismatch, non-directory output, cancel callback, duplicate basenames, existing output and unsupported input. No rollback, failed writes can leave incomplete files. Reports count originals and verified copies separately. Mid-write failure injection and live cancel timing still untested.

## v0.5 • read-only documents

- Changed src/{lib.rs,privacy.rs,main.rs,pdf_text.rs,pdf_helper.py}, tests/{preflight.rs,verify-pdf.py}. cargo test --locked --offline 57/57 after replacing an unavailable traversal API with a direct-child walk. cargo build --locked --offline passed. python -P -B tests/verify-pdf.py debug passed 5/5 (compressed text positive and match omission, relative runtime refusal, 33 pages, encrypted, malformed, all partial and byte-identical).
- Optional pdf-text ABS_PYTHON ABS_PACKAGES FILE uses existing pypdf 6.10.2 (BSD-3-Clause per installed metadata), no bundling. 8 MiB input, 32 pages, 512 KiB text, 10 s process, 256 MiB Windows x64 job process memory or Linux address-space cap. Fail closed if cap unavailable. Interpreter, its environment and package tree must be trusted. Resource constraints are not a sandbox. Default PDF scan remains lexical. Neither mode verifies redaction.
- Direct paragraph/shared-string runs only. Hard breaks and other containers interrupt joins. Namespaces, rendering, complex fields, revisions, alternate encodings, caches and embedded contents have gaps. HKID checksums, labelled HK phone, credentials, email and card hints can miss or falsely match. No Office or PDF writes.

## v0.6 • opt-in Windows pixels

- Changed Cargo.toml, Cargo.lock (existing windows 0.62.2 and flate2 1.2.0 now direct on Windows, both MIT OR Apache-2.0 in existing notices), src/{pixels.rs,lib.rs,clean.rs,main.rs,ui.html,bin/beforesend-desktop.rs}, tests/verify-pixels.py. cargo check --offline then cargo build/test --locked --offline passed, 57/57.
- python -P -B tests/verify-pixels.py debug exercised an installed Windows OCR recognizer. A generated image produced possible_email at Windows OCR with no matched address serialized. Pillow independently checked RGB, transparent and translucent colors on white, no metadata, black rectangle including a corner pixel, adjacent pixel, unchanged source, output hash, overwrite refusal and six invalid coordinates. python -P -B .local/native.py v06 passed real native batch, choose, OCR on blank image, coordinate input, undo, Save dialog and independent output check. Evidence .local/v06-editor.png.
- CLI ocr FILE and mask INPUT OUTPUT.png X,Y,W,H [...] and desktop actions only on Windows. Up to 32 rectangles, full-resolution pixel coordinates, one supported frame, <=8 MP, <=8192 per side, further OS OCR limits. Preview may be scaled. Verify margins and every outside region. Color management and exact translucent rounding not guaranteed. OS codecs and recognizer run in process without hard timeout. No language packs installed or downloaded. No PDF/image OCR by default.

## v0.7 • Windows desktop

- Changed src/ui.html, tests/windows-roadmap.py, docs/QUICKSTART.md. No registry, shortcut or shell edits. Documented manual Send To shortcut removal and setup. Language/theme are session-only. Findings, advice, primary controls and common limitations localized. Raw technical errors, certain copy messages, dialog titles and exported evidence remain English. CSP unchanged. New IPC operations accept fixed commands or bounded rectangle arrays, no paths.
- cargo build --locked --offline passed. python -P -B tests/windows-roadmap.py v07 passed on a dedicated non-switched Windows desktop using a loopback WebView2 endpoint, synthetic --open, folder copy/collision, summary, demo, theme, language, native chooser, OCR, add/undo/back, pointer mask, native save, single copy and both report exports. Drag test initially rounded outward by one pixel at a fractional canvas origin. Retested with pointer coordinates inside the intended first and last pixels, same exact rectangle assertion. No page errors or page HTTP requests observed during actions. This does not measure runtime network activity.
- Opened .local/baseline-{start,demo}.png, v04-batch, v06-editor, v07-{demo,dark,small,editor,batch}. Native WebView2 1080×760, plus 760×560 simulated viewport. Branding, large slogan and choose button originally dominated. Compact heading, choose and report now lead. First finding and limitation visible sooner. Lower generic template feel from removing the oversized intro. Plain text on the teal/cream palette, separate high and partial counts and grouped editor work well. Some technical labels remain dense. Not a formal accessibility audit. OS-level drag/drop, Send To, screen readers and high DPI pending.

## v1.0 gate • 1.0.0-rc.1 only

Changed Cargo.toml and Cargo.lock, src/{lib.rs,main.rs,batch.rs,clean.rs,pdf_text.rs,pixels.rs,bin/beforesend-desktop.rs}, tests/{clean_copy.rs,preflight.rs,verify-pixels.py,verify-rc.py,windows-roadmap.py}, README.md, README.zh-HK.md, PRIVACY.md, SECURITY.md, Notices/Windows-inventory.tsv, docs/{RELEASE_NOTES.md,rc-demo.png,rc-dark.png}. No CI workflow edits, installation, registry integration, commit, push or publication.

### Local acceptance evidence

Windows x64, rustc 1.101.0 (4fe83d837), MSVC. CARGO_NET_OFFLINE=true, candidate cache, test scratch under .local. No online advisory query.

| Command | Observed |
| --- | --- |
| `cargo fmt --all -- --check` and `cargo clippy --locked --offline --all-targets -- -D warnings` | Passed after fixing two lint diagnostics in pixels.rs |
| `cargo test --locked --offline` | **64 passed, 0 failed**, 23 copy, 32 preflight, 9 summary. Includes all 53 baseline cases. Real Windows junction, truncation sweeps, binary spoofing, malformed and deep XML, PNG encoding and chunk quotas, ZIP expansion/directory limits, finding and limitation caps. |
| `cargo build --release --locked --offline` | Passed, both x64 executables. Only app version and direct edges to two already-locked packages changed. |
| `python -P -B tests/generate-fixtures.py` | DOCX, XLSX, PDF, JPEG, PNG, ZIP. Six expected-code checks and unchanged source hashes. |
| `python -P -B tests/verify-clean-copy.py` | Independent Pillow JPEG/PNG pixels, ICC, GPS, comments, read-back, metadata, transparency and refusal cases passed. |
| `python -P -B tests/verify-share-summary.py` | Three reports, exact counts and codes, no dynamic identifiers, unchanged hashes and original exit semantics. |
| `python -P -B tests/verify-pdf.py release` | Five partial cases passed including actual compressed-text detection, password protection and page cap. |
| `python -P -B tests/verify-pixels.py release` | Installed Windows OCR positive asserted, no address reproduced. Independent decoded masks, outside pixels, alpha, EXIF, hashes, six bad regions and no overwrite passed. |
| `python -P -B tests/windows-roadmap.py rc` | Isolated real desktop flow repeated on release binaries. Batch and aggregate, mask via drag, undo and back, OCR, single copy, both JSON exports, high + partial ZIP, expected static codes and identifier omissions passed. Covers the earlier smoke journey without using the active desktop or replacing its screenshots. Opened synthetic demo, editor and emulated narrow screenshots. |
| `python -P -B tests/verify-rc.py` | CLI progress, mixed outcomes, q cancellation on 50 inputs, successful batch, invalid usage, quota refusals, JPEG mask and 9 MP refusal passed. |
| `cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc --locked --offline` | 116 registry dependencies including build dependencies, all names/versions found in existing notices. SPDX expressions exported to inventory. 299 locked registry entries across platforms. No third-party version changes. This is an inventory check, not legal clearance or an updated security audit. |

Installed test environment used Python 3.14.0, Pillow 12.2.0, pypdf 6.10.2, Playwright 1.60.0, openpyxl 3.1.5, python-docx 1.2.0 and reportlab 4.4.9. No test packages bundled. Only pdf-text uses a Python runtime in product operation.

Local CLI wall time for scan-summary, five sequential launches including startup and JSON output, warm filesystem possible. 1 MiB UTF-8 took 100.51, 21.00, 19.94, 20.13, 19.76 ms (median 20.13 ms). Fifty selections of the same 90×50 PNG took 50.59, 53.72, 54.53, 55.36, 52.67 ms (median 53.72 ms). This is a narrow baseline on this host, not a throughput guarantee.

### Unverified gates

- `wsl.exe --list --verbose` identified Harness2-Lab (WSL2) and the Podman appliance. The Linux x86_64 lab returned no cargo, rustc or cc via command -v. No installations or use of the separate Podman appliance. Native Linux tests including the Unix symlink case and PDF memory limit are pending.
- CI was not triggered. Verify the import against public 0a4dc95 when authorized, run the existing Windows and Ubuntu jobs and validate on a fresh Windows x64 machine with WebView2, VC++ and variable OCR/runtime availability. Check actual Explorer drag/drop and optional Send To, high DPI, keyboard/screen reader, language fallback, cancellation timing, interrupted writes and missing prerequisites. Do not mark stable before those gates are reviewed.
- UNC/device prefixes are checked before I/O, no real network path probed. No exhaustive provider, hardlink, mapped-drive, TOCTOU, disk-full or fuzz validation. In-process codecs, third-party parsers, optional runtime trust, unscanned content, false positives, outside-mask pixels and unsigned binaries remain material limits.
- Packaging target is dist/1.0.0-rc.1/BeforeSend-1.0.0-rc.1-windows-x64.zip plus detached SHA-256. Includes executable pair, source and tests, Cargo manifests, documentation, licenses and notices. Detached hash is kept outside the archive.

### Post-package receipt (workspace only)

- Created the new ZIP using Python zipfile in exclusive mode with an explicit source/document allowlist. 3,078,526 bytes. SHA-256 `145a7f45454ce68515ac875fdfa9a995ab835d0c3e1bea8e230336d476f17f1e`. PowerShell Get-FileHash matched the detached checksum.
- ZipFile.testzip passed. All 48 payload files compared byte-for-byte with the candidate at packaging time and all 48 SHA256SUMS.txt entries verified after local extraction. Extracted CLI --help showed 1.0.0-rc.1 and --demo returned three reports with exit 2. python -P -B .local/packaged-smoke.py rc (roadmap smoke pointed at the extracted desktop executable) passed on this same host. No clean-machine inference. This receipt follows the archived checkpoint so the ZIP never contains its own hash.
- git diff --check passed. Working changes remain uncommitted in the isolated candidate only.

## 1.0.0-rc.2 security gate (31 December 2026 HKT)

The root independently compared the original public Git tree and isolated baseline tree: both 0af6e056c2cbbe1a57367c1ff9cb4955df16a73f. RC1 original 64/64 tests were independently repeated; Windows junction fixture needed normal host permissions, no test weakened. RC1 is superseded, not distributed. Latest upstream pypdf advisory [GHSA-rvrg-hgq3-7xhv](https://github.com/py-pdf/pypdf/security/advisories/GHSA-rvrg-hgq3-7xhv) confirms decoded-stream resource exhaustion fixed in 7.4.1; local old 6.10.2 is affected. [PyPI 7.4.2](https://pypi.org/project/pypdf/7.4.2/) published wheel SHA-256 50c057d2928b337757944aff50d9da4f72666381f9f94f3684f490f1380bd3f7, independently verified; only unpacked in candidate scratch, not installed globally or bundled. Helper refuses unreviewed package versions before import, and checks runtime module version. This is a limited advisory review, not a vulnerability-free claim.

RC2 actual independent Windows results: 64/64 Rust tests, rustfmt, Clippy all targets warnings denied and release build passed. Optional PDF tests: 7/7, including real compressed text with verified 7.4.2 package, old and missing package refusal before import, encrypted, malformed, page cap, runtime path refusal. Native isolated WebView2 release smoke re-run: batch, aggregate, single copy, both exports, high+partial ZIP, Windows OCR, mask, undo, native save, demo all passed. Six real-format generated synthetic files, independent Pillow copy and aggregate checks passed. RC2 CLI batch and masking tests passed; 1 MiB text median 21.13 ms, 50 tiny PNG selections 54.20 ms including startup. No original changed, global pypdf unchanged. Candidate CI now includes Clippy and optional PDF extraction on clean Windows/Linux runners, not yet run.

RC2 package receipt (workspace only): dist/1.0.0-rc.2/BeforeSend-1.0.0-rc.2-windows-x64.zip, 3081425 bytes, SHA-256 d57506f2655179ed886f0fa06705aa8a00636c81988da5ffa8e641eaba2e957b. All 49 payloads read-back verified against the source, ZIP CRC checked, independent extracted CLI version and 3-report demo passed. RC2 supersedes RC1. Public publication and stable gates pending.

Candidate CI run 52799950038: Ubuntu fmt, Clippy, all Rust tests and release build passed; positive PDF fixture refused the Python venv symlink. The path-security guard is correct. Test now explicitly supplies the canonical interpreter, retains relative-path refusal, and adds an independent POSIX symlink refusal test. No product guard changed. 299 locked Rust versions and pypdf 7.4.2 queried to OSV independently on 31 December 2026 HKT, zero returned IDs; not a full security assurance.
