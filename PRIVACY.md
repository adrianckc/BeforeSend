# Privacy

BeforeSend reads only explicitly chosen files and its bundled in-memory synthetic demo. It does not intentionally upload file content, use an online AI model, run telemetry, extract archives to disk, or write back to source files. The built-in UI loads local HTML and blocks network connections through Content Security Policy. WebView2 and the operating system are separate components and may maintain runtime state or update services.

The optional JSON report holds basenames, archive member paths, SHA-256 digests, findings and coverage limits; it excludes matched credential values. Filenames, member paths and hashes can still disclose information. Report saving is opt-in and never overwrites an existing file. Please select local copies; remote providers and Windows filesystem behavior are not fully under the application's control.

No scan establishes that a document is free from private information.
