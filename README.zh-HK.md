# BeforeSend 檔案分享前私隱檢查

將準備寄出、公開上載或餵給 AI 的文件拖入程式，查看潛在私隱風險及檢查限制。Rust 本機唯讀掃描，沒有帳戶或 AI API。

- JPEG / PNG：EXIF、GPS、裝置資料、文字 Metadata。
- Word / Excel / PowerPoint：指定 OOXML 結構，包括作者、修訂、隱藏工作表、隱藏行列、備註、嵌入物件、外部連結。
- ZIP：可疑檔名、危險路徑、有限度的成員檢查。
- UTF-8 文字：憑證格式提示，不展示檢測到的值。
- PDF：**僅原始位元組關鍵字提示**，不解碼串流、不驗證遮蓋文字或完整 Redaction。

下載 Windows x64 Preview ZIP：[Releases](https://github.com/adrianckc/BeforeSend/releases)。需要 Microsoft Edge WebView2 Runtime 及 Visual C++ x64 Redistributable。執行檔未簽署，請核對 SHA-256，不要停用防毒軟件。

打開 `beforesend-desktop.exe`，先按 **Try sample**。目前桌面介面為英文。每次最多50檔、每檔32 MiB，壓縮檔有額外限額。任何未檢查部分均標示 partial。

v0.2 支援逐一選擇符合條件的 JPEG/PNG，按 Create image copy 另存新檔，可移除指定 EXIF/GPS、XMP、文字及時間等 Metadata；保留編碼圖像及 ICC。原檔不變、拒絕覆寫、清理後重新核對。非正常 EXIF 旋轉、Progressive JPEG、多段掃描、APNG、損壞 CRC 或尾隨資料會拒絕清理。透明像素仍可能藏有 RGB，像素及保留 Metadata 未全面驗證，結果仍標示 PARTIAL。Office/PDF 暫不提供清理。不等於完整 DLP、惡意程式掃描或安全認證。JSON 報告可能包含檔名、壓縮檔成員路徑及雜湊，分享前請覆核。

原創程式 MIT OR Apache-2.0 雙重授權；第三方授權保持不變。詳見 [英文文件](README.md)。
