# BeforeSend 1.1 Office beta checklist

This is an unsigned local candidate, not Stable. Test only synthetic or genuinely disposable documents; do not upload test reports or real sensitive files. A qualified warning or refusal is correct: passing core metadata removal is not anonymization.

| Test | Expected observation |
|---|---|
| Ordinary Word | Scan includes original synthetic author/title; create an explicit new DOCX; reopen the copy in Word, compare two pages, header/footer, table, Chinese text and page breaks. No repair message. |
| Ordinary Excel | Scan original, export a new XLSX, compare cells, formula output, chart, print preview and sheets. No repair message. |
| Ordinary PowerPoint | Compare slide text/image, theme, transitions and print layout. No repair message. |
| AUTHOR field / hidden sheet | Refusal with no output; do not override it. |
| PowerPoint speaker notes | Warning persists in output assessment; review notes manually. Copy is PARTIAL. |
| Existing destination and changed source | Refusal; original and existing destination remain unchanged. |
| Report and language switch | Check English and Traditional Chinese; verify that detailed report contains no extracted secrets. Local paths/names may still be sensitive. |
| Save As / reopening | Office may regenerate metadata on a later save; scan the file actually being shared. |
| Usability | Record time to inspect, interpret and choose a new copy; identify unclear warnings, unwelcome prompts, or unexpected behavior. |

Record only synthetic fixture type, product build commit/version, Office version, exact operation, expected/observed result and pass/fail/blocked. Never include personal file names, actual metadata or private content. No automatic sharing.
Acceptance: no content/layout/function regression in supported cases; no overwrite, misleading green, lost warning, or accepted prohibited copy; any critical failure blocks release. Human beta cannot be represented by automated tests.
