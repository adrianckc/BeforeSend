# BeforeSend 1.1.0-rc.1 — local candidate, not a release
## Opt-in Windows GUI
1. Run the candidate desktop EXE in a separate folder. Select local files as usual. The native privacy report appears first.
2. Select **Check file type (optional)** and choose only a trusted local Python executable with Magika 1.0.3 installed. Example: a Python 3.12 virtual environment you created yourself; choose its Scripts/python.exe. Do not select a random interpreter or installer.
3. Review the separate advisory. It checks possible extension/type mismatches with a confidence threshold of 0.95; no warning is not a guarantee. Native findings, status, parser choice and cleanup eligibility do not change. Re-scan if source changed. Max 8 MiB per file, 64 MiB total, 50 files.
4. No automatic installation, download, upload, or persistent interpreter path. User-selected Python and its packages execute as trusted local software, not in a security sandbox. Existing privacy summary intentionally remains identical.
5. Candidate CLI and desktop are unsigned. Do not weaken antivirus or SmartScreen. Existing public 1.0.0 Stable remains unchanged.

To prepare an isolated interpreter using approved official Python and package sources (not installed automatically):
```powershell
py -3.12 -m venv .venv
& .venv/Scripts/python.exe -m pip install -r requirements-advisory.txt
```

## Local verification
Previous frozen synthetic holdout: 368 cases (320 ordinary across 16 types, 24 uncertain and 24 PDF routing controls). The native Rust helper matched the prior classifier results on all 368, including 160 warnings, no false warnings among 160 correctly named ordinary files, no warnings on 24 uncertainty controls; baseline native reports and source digests unchanged. This dataset is reused; not an independent external benchmark. PDF Inspector was excluded, and no new PDF recognition is implemented.

On the existing Windows PC: 67 regular Rust tests including the junction test (required an isolated test execution permitted to create the synthetic fixture), one explicit 368-case native Magika integration test, fmt/clippy with warnings denied, and optimized release build. Actual native WebView2 GUI/IPC: opt-in interpreter selection, local advisory, fallback with missing package, source mutation refusal, en/zh-HK and dark mode, small viewport no horizontal body overflow, clear old advisory on new selection, identical share summary, no HTTP(S) page requests or JS errors observed. Not a full network audit. Existing extracted portable SHA-256/CLI check, batch/collision/cancellation/pixel-mask regressions, seven PDF helper cases and the existing actual native batch, OCR, mask, new-copy and both-save flows also passed. Genuine Windows PE version metadata was read back for both candidate binaries; both unsigned.

Use the existing test scripts and run the explicit integration test with **BEFORESEND_ADVISORY_PYTHON** set to the trusted local interpreter. For native GUI verification use **BEFORESEND_NO_MAGIKA_PYTHON** as a trusted interpreter without the package and run tests/verify-advisory-native.py on an isolated Windows test desktop. Do not test private files. Clean independent Windows/Linux CI, external ambiguous holdout, dependency/security review and human beta remain release gates.

## Signing readiness
Windows MSVC builds embed matching ProductName and ProductVersion version resources using the existing Windows SDK rc.exe. Set BEFORESEND_RC to a trusted installed absolute rc.exe only if needed; no automatic SDK installation. Non-MSVC targets do not embed this Windows resource. The verified local candidate is not a SignPath approved build or signed product. Formal release requires explicit approval.

## Boundary and alias follow-up (2027-01-01 HKT)
A separately generated local synthetic challenge set tested 23 families: 92 correctly named ordinary files, 92 intentionally mismatched names and 24 uncertain controls. The initial candidate produced 15 false advisory warnings on the 92 correct names (legitimate `.jpe`, `.jfif`, `.db`, `.xsl`, `.xslt`, `.ndjson`, `.cfg`, `.conf`, `.pyw`, `.bash` variants); one malformed PNG produced an overconfident classification. The revised candidate explicitly handles these aliases, suppresses degenerate and contradictory signature cases, and preserves native safety decisions. Native ODF declared package markers are identified conservatively but intentionally do not imply valid or safe contents. JPEG alias recognition does not expand clean-copy eligibility.

| Local synthetic comparison | Original candidate on set A | Revised on set A | Revised on fresh set B |
| --- | ---: | ---: | ---: |
| False advisory warnings, ordinary correct names | 15/92 | 0/92 | 0/92 |
| Correct ordinary mismatch warnings | 88/92 | 88/92 | 88/92 |
| Uncertain controls producing mismatch warnings | 1/24 | 0/24 | 0/24 |
| Native false extension warnings on correct names | 10/92 | 0/92 | 0/92 |

Four deliberately misnamed HTML samples in each revised set remained inconclusive at the unchanged 0.95 threshold. These are generated challenges, not a real-world generalization guarantee. Both revised runs retained all 208 source hashes and byte-identical native reports within each run; all 11 batches completed, eight rejected boundary conditions and exact 8 MiB acceptance behaved as expected. The prior frozen 368-fixture native helper replay independently matched 368/368, including 160 mismatch warnings. The two new challenge sets were local-only, frozen before inference (truth manifests SHA-256 `c696376c6a3d21f0c8623bc683b0fb6353d02c718a91ebea33e7fa622e67c04b` and `5ece7a4e519e6e15eca8a7a8c939c6a61e08ea4d1810b51f4e82aad61fae1bc4`); their full corpus is not included in this commit. The revised regular Windows regression suite passed 72 tests, including the junction guard. External real-world validation and human beta, signing, and new candidate CI remain separate gates. No Stable changes or release were made.
