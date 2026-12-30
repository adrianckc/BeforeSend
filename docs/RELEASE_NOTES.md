# BeforeSend 1.0.0 • Windows x64 release

Unsigned Windows binaries. See the documented security and coverage limits. Windows x64 needs an installed Microsoft Edge WebView2 Runtime and supported Visual C++ x64 runtime. Extract the package into a trusted local folder. Read [QUICKSTART.md](QUICKSTART.md) before use.

## Changes since 0.3.0

- Batch JPEG and PNG metadata copies with scan digests, per-file results, progress, cancellation between copies and exclusive new files.
- More OOXML run, hidden-content, relationship and annotation checks. Hong Kong ID checksum, contact and credential hints. Optional bounded text extraction using explicitly selected local Python and pypdf.
- Windows OCR on demand, manual rectangular masks, flattening to opaque RGB PNG and independent read-back checks. Outside content remains unverified.
- English and Hong Kong Traditional Chinese controls and findings, dark mode, manual Send To instructions, stricter file and archive checks.

Default scans remain read-only. Never treat zero findings as an assurance. PDF and Office are inspection only. No bundled interpreter or OCR model. Avoid hostile files. Review incomplete outputs, changing paths, mapped drives and parser limits in [SECURITY.md](../SECURITY.md).

## Acceptance

The [validation record](ROADMAP_VALIDATION.md) records local Windows acceptance, repository baseline comparison, 64 Rust regression tests, Windows and Linux hosted-runner build/lint/test and PDF fixtures, and fresh Windows portable extraction, actual rendered sample, native save and independent aggregate JSON verification ([candidate CI](https://github.com/adrianckc/BeforeSend/actions/runs/52809053664)). The full Windows native regression is validated locally, including explicit output paths; the fresh hosted runner retained its default dialog location, so the actual newly produced summary was verified there. No clean consumer-device installer, missing-WebView2 setup, all-language OCR, Explorer drag/drop/Send To, high DPI or screen-reader guarantee. This is a bounded stable release, not safety certification. Final version acceptance is recorded in the public CI and release attachments.

Original Rust, embedded helper and UI under MIT OR Apache-2.0. See both root licenses, Notices/Windows-inventory.tsv, Notices/ThirdParty.txt, Rust and WebView2 notices. Python and pypdf are external optional prerequisites, with separate terms. The Python test tools are not runtime requirements.

Optional PDF helper deliberately requires reviewed pypdf 7.4.2; older or unreviewed versions are refused before package import. No dependency is installed automatically.
