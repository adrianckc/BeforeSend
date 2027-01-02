# BeforeSend heuristic learning pilot — local candidate, not a release

Base: Office candidate e037a82911cc5c6d24804ede79f8019590da1d01 (2027-01-02 HKT). Preserve optional Magika, native privacy checks, and source-copy guarantees. Candidate focus: Hong Kong Chinese contact labels. The existing native PHONE rule recognizes +852 and English labels; plain Chinese labels with a colon are not covered. We will use synthetic text fixtures only. The labels are independent of the regex's output, but authored in this same session, not an independently collected customer corpus.

Development + holdout must be frozen before evaluating; compare baseline, naive any 8-digit number, and a narrowly labelled candidate. Do not suppress existing findings, change the status floor, enable a cloud classifier or add permissions. A new valid phone hint should not reproduce the matched text; no source change. Existing tests and a separate grouped holdout must pass before promotion. Neither human beta nor Office rendering or 300-file independent corpus is replaced by this pilot.
## Results and gate

Windows native Rust executable, isolated rustc/cargo 1.101.0; official Rustup SHA-256 verified and no global PATH modification. Existing candidate dependencies locked. The first native run observed two missed labelled cases in development. The new rule retains the original pattern and adds one separate explicit Chinese-label pattern. No model call at runtime; no classifier or copy workflow changes.

| Split | Original TP/FN/FP/TN | Naive unlabelled number TP/FN/FP/TN | Proposed TP/FN/FP/TN |
|---|---|---|---|
| Development (6) | 2/2/0/2 | 4/0/1/1 | 4/0/0/2 |
| Frozen holdout (16) | 2/7/0/7 | 9/0/4/3 | 9/0/0/7 |

Every case verifies original bytes unchanged and no complete sensitive source text returned. This is classification of the specific possible_hk_phone finding only, not a whole-file privacy verdict (other findings may be present). Candidate and fixtures were frozen before the first holdout evaluation; fixture origin is synthetic, not an independent production sample. The narrow proposal passes this pilot, eligible for human review and separate CI, not auto release. All real-world format and Office human beta gates remain.

Frozen fixture SHA-256 (Windows original bytes):
- development: 2e9edce667cdc57468b54680f95dd965d409dfd7a50c15fc0d29f06fcea95718
- holdout: 6870d9f5cb38efe2b0ce2d4e9a2af3c1fae7eb3e5154dcd69bcd1bb5bafc8b6e
- candidate privacy.rs: 7b2f349558ff378d1f77c4b5a54f4c401ad574ff7ae8e4529f8433af02d3789e

Reproduce regression with cargo test --locked --test heuristic_phone_lab; both test splits enforce expected results by default. Run full cargo test --locked and standard CI before a release.
## Local verification
2027-01-02: cargo fmt --all --check passed; cargo test --locked --offline 83 passed / 1 intentionally ignored optional live Magika test. Two mandatory new Rust tests cover all 22 synthetic cases. No Windows GUI, real Word rendering or volunteer beta test was performed in this round; the same-product Office ZIP remains a separate verification gate. No remote pushes, release or deployed change.

## Candidate CI supplementary checks
Git blob SHA-256 (canonical committed fixture bytes, distinct from the original Windows checkout where newline conversion applies):
- development.json: 645d16f0ae92d06cb26c7d128700cafa8d53e9c82ebb640b796b04c714852988
- holdout.json: 1ce83552fe3c213895da234dd4ce2a17af81758c36cc7f1e7e0e12c7815dd86a

The native office_copy regression tests the same labelled dummy number split across formatting runs, separate Word paragraphs, an order reference, one rich shared string, separate spreadsheet shared strings, and a metadata-cleaned copy. The finding still appears on the copy without exposing the dummy number, the source is unchanged, and the document XML is identical. These are six synthetic extraction/copy scenarios, not actual Office visual rendering, not a new frozen holdout, and not a substitute for human beta.
