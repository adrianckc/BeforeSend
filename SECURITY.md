# Security

BeforeSend is a local privacy preflight and limited opt-in image-copy tool, not safe-file certification or a hostile-document sandbox. The inspection path is read-only, and image copy creates a separate new file only. It uses bounded reads and does not intentionally execute document content, extract archives to disk or follow external links. It may miss sensitive values, unsupported encodings and document representations. Use a separate isolated environment for untrusted or suspicious files.

Please do not upload real private documents, credentials or exploit payloads to public GitHub issues. For a reproducible concern, first share a minimized synthetic example or a description without private content via a GitHub security advisory private report (when enabled). If unavailable, open a public issue asking for a private reporting channel, without vulnerability detail. Do not post secrets.

Only the latest stable version is maintained. No security SLA is promised.

## Scope and limits

Rejects known UNC/device prefixes, alternate streams, offline or reparse components and symlinks in checked paths. Exclusive creation prevents replacing existing names. Directory checks and read-back cannot prevent concurrent path swaps, mapped drives, unexpected provider behavior or changes after verification. Use a trusted, private, local destination. Never forward incomplete files.

Limits bound selected reads, expanded ZIP data, image dimensions, XML nodes, output counts and optional PDF extraction. They cannot bound every allocation or CPU path in third-party parsers or native codecs. Avoid untrusted interpreter and package directories. Image previews, OCR and rendering use installed Windows components. A successful mask verifies chosen black pixels, with no guarantee about other content. Do not rely on colors, overlays or OCR alone to redact information.
