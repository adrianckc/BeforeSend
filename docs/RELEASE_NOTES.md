# BeforeSend 1.0.0-rc.2 • local Windows x64 candidate

For local evaluation only. Unsigned. Windows x64 needs an installed Microsoft Edge WebView2 Runtime and supported Visual C++ x64 runtime. Extract the package into a trusted local folder. Read [QUICKSTART.md](QUICKSTART.md) before use.

## Changes since 0.3.0

- Batch JPEG and PNG metadata copies with scan digests, per-file results, progress, cancellation between copies and exclusive new files.
- More OOXML run, hidden-content, relationship and annotation checks. Hong Kong ID checksum, contact and credential hints. Optional bounded text extraction using explicitly selected local Python and pypdf.
- Windows OCR on demand, manual rectangular masks, flattening to opaque RGB PNG and independent read-back checks. Outside content remains unverified.
- English and Hong Kong Traditional Chinese controls and findings, dark mode, manual Send To instructions, stricter file and archive checks.

Default scans remain read-only. Never treat zero findings as an assurance. PDF and Office are inspection only. No bundled interpreter or OCR model. Avoid hostile files. Review incomplete outputs, changing paths, mapped drives and parser limits in [SECURITY.md](../SECURITY.md).

## Acceptance

The [checkpoint](ROADMAP_VALIDATION.md) describes local evidence. Pending upstream baseline comparison, approved Windows and Linux CI, Linux native verification, and clean Windows machine acceptance with and without optional runtimes. Do not publish this candidate as stable.

Original Rust, embedded helper and UI under MIT OR Apache-2.0. See both root licenses, Notices/Windows-inventory.tsv, Notices/ThirdParty.txt, Rust and WebView2 notices. Python and pypdf are external optional prerequisites, with separate terms. The Python test tools are not runtime requirements.

Optional PDF helper deliberately requires reviewed pypdf 7.4.2; older or unreviewed versions are refused before package import. No dependency is installed automatically.
