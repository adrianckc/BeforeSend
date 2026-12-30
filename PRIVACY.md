# Privacy

BeforeSend reads only explicitly chosen files and its bundled in-memory synthetic demo. It does not intentionally upload file content, use an online AI model, run telemetry, extract archives to disk, or write back to source files. The opt-in image-copy action writes only a new, explicitly selected output filename; it refuses existing paths and verifies the selected metadata removal on read-back. It does not remove information in pixels or every possible retained metadata field. The built-in UI loads local HTML and blocks network connections through Content Security Policy. WebView2 and the operating system are separate components and may maintain runtime state or update services.

The optional JSON report holds basenames, archive member paths, SHA-256 digests, findings and coverage limits; it excludes matched credential values. Filenames, member paths and hashes can still disclose information. Report and image copy saving are opt-in and never overwrite an existing file. Please select local copies; remote providers and Windows filesystem behavior are not fully under the application's control.

No scan establishes that a document is free from private information.
