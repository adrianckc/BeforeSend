# BeforeSend • Windows quickstart

1. Download the ZIP from [Releases](https://github.com/adrianckc/BeforeSend/releases/tag/v1.0.0) and check it with `Get-FileHash .\BeforeSend-1.0.0-windows-x64.zip -Algorithm SHA256`. Compare the separate checksum, then extract to a trusted local folder. Unsigned program. Keep security controls enabled. Requires installed WebView2 and the VC++ x64 runtime.
2. Open `beforesend-desktop.exe`. Try **Try sample**, **繁中** or **Dark**. Drop up to 50 local files. Read high findings first. Partial means there are gaps, even when no finding appears.
3. Select a JPEG or PNG for **Create image copy** (metadata only), **Windows OCR** (local text hints), or **Mask regions**. Drag a rectangle or enter X, Y, width and height in original pixels. Add margins, undo if needed, then save to a fresh PNG. Reopen at full size and review every area. Never share an incomplete output.
4. For multiple selected files use **Batch copies**. Pick an existing local folder. Each eligible image becomes name.cleaned.ext. A duplicate name is refused. Cancel stops before the next image. Keep or discard previous outputs yourself.
5. **Save share summary** exports counts and fixed codes only. Detailed JSON may identify files. Review either export before forwarding.

## Optional Explorer shortcut

Only if you want this integration, manually open `shell:sendto` in File Explorer. Create a shortcut named BeforeSend targeting `"C:\your trusted folder\beforesend-desktop.exe" --open` with your actual path. Right-click local files → Show more options → Send to → BeforeSend. Remove that shortcut to undo. No registry changes, installer or automatic menu edits. Explorer may limit very long selections. The app also accepts `--open` directly.

## 香港繁中速讀

按「繁中」切換介面。先試用範例，再拖放本機檔案，優先覆核高風險項目。檢查不完整代表仍有未覆蓋範圍。另存移除中繼資料的圖片會保留像素。如要遮蓋，請選「遮蓋範圍」，預留邊距，另存新 PNG 並以原尺寸覆核。批次另存不會覆寫同名檔案。分享摘要只列統計及固定代碼，詳細報告可能包含可識別資料。

Optional PDF text extraction is CLI-only and requires a trusted local Python plus exactly pypdf 7.4.2. The default scanner needs neither.
