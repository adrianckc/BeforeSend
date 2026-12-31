# Privacy

BeforeSend reads only explicitly chosen files and its bundled in-memory synthetic demo. It does not intentionally upload file content, use an online AI model, run telemetry, extract archives to disk, or write back to source files. The opt-in metadata-copy action writes only new filenames in a chosen folder or a new individually selected file; it refuses existing paths and verifies the selected metadata removal on read-back. It does not remove information in pixels or every possible retained metadata field. The built-in UI loads local HTML and blocks network connections through Content Security Policy. WebView2 and the operating system are separate components and may maintain runtime state or update services.

The optional JSON report holds basenames, archive member paths, SHA-256 digests, findings and coverage limits; finding messages omit matched credential, email and card-like values (filenames/member paths may contain them). Filenames, member paths and hashes can still disclose information. Report and image copy saving are opt-in and never overwrite an existing file. Please select local copies; remote providers and Windows filesystem behavior are not fully under the application's control.

No scan establishes that a document is free from private information.

For external review, the optional aggregate-only share summary excludes filenames, member paths, hashes, byte sizes, snippets and dynamic limitation text. It contains only counts, fixed finding codes and scope; counts may still reveal context. Nothing is sent automatically. Review before sharing.

Windows OCR explicitly processes the chosen image locally. The mask editor displays a flattened preview inside WebView2 and saves a new opaque RGB PNG only on request. Outside-region pixels may still reveal information. OCR text and optional PDF text are processed in memory. No claim of secure memory erasure or control over OS caches is made.

The explicit pdf-text command starts the selected local Python runtime with the supplied package directory. The helper receives PDF bytes over a pipe. Use trusted software on a trusted local drive. Neither the runtime nor third-party packages are sandboxed by BeforeSend.

Optional PDF helper enforces reviewed pypdf 7.4.2. It is not bundled and no automatic installation/download is performed. Resource caps do not constitute a sandbox.


Candidate optional file-type check: the user explicitly chooses a trusted local Python interpreter with Magika 1.0.3 installed. The helper receives bounded file bytes over standard input, not filenames, hashes or paths; no automatic package download or network call is made. The chosen interpreter and its installed modules are not sandboxed. Its labels are displayed separately and cannot change native reports, export counts, parser selection or image-copy eligibility. A missing classifier, malformed output, timeout, or changed source leaves the native report unchanged.
