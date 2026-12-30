# Security

BeforeSend is an early read-only preflight preview, not safe-file certification or a hostile-document sandbox. It uses bounded reads and does not intentionally execute document content, extract archives to disk or follow external links. It may miss sensitive values, unsupported encodings and document representations. Use a separate isolated environment for untrusted or suspicious files.

Please do not upload real private documents, credentials or exploit payloads to public GitHub issues. For a reproducible concern, first share a minimized synthetic example or a description without private content via a GitHub security advisory private report (when enabled). If unavailable, open a public issue asking for a private reporting channel, without vulnerability detail. Do not post secrets.

Only the latest preview is maintained. No security SLA is promised.
