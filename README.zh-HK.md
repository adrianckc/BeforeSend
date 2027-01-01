# BeforeSend 檔案分享前私隱檢查

> 本機候選功能：[資料夾／ZIP 私隱審核](docs/SHARE_BUNDLE_CANDIDATE.md)、[Office 核心屬性副本及驗收限制](docs/OFFICE_COPY_CANDIDATE.md)。Stable 未變；副本不代表已完全匿名化。

> 本機 1.1.0-rc.1 候選版：[選擇性檔案類型提示及驗收](docs/ADVISORY_CANDIDATE.md)。以下的公開 Stable 1.0.0 連結不變。候選版尚未公開及簽署。

將準備寄出、公開上載或餵給 AI 的文件拖入程式，查看潛在私隱風險及檢查限制。Rust 本機唯讀掃描，沒有帳戶或 AI API。

- JPEG / PNG：EXIF、GPS、裝置資料、文字 Metadata。
- Word / Excel / PowerPoint：指定 OOXML 結構，包括作者、修訂、隱藏工作表、隱藏行列、備註、嵌入物件、外部連結。
- ZIP：可疑檔名、危險路徑、有限度的成員檢查。
- UTF-8 文字：憑證格式提示，不展示檢測到的值。
- PDF 預設只查原始關鍵字。可經 CLI 明確指定可信的本機 Python 及 pypdf 套件目錄，用 pdf-text 抽取部分文字。無法驗證遮蓋是否完整。

## 1.0.0 正式版

程式未簽署。請從 [GitHub Release](https://github.com/adrianckc/BeforeSend/releases/tag/v1.0.0) 下載並核對 ZIP 的 SHA-256，解壓後開啟 beforesend-desktop.exe，按「繁中」及「試用範例」。需要已安裝的 WebView2 及 Visual C++ x64 Runtime。每次最多 50 個檔案，每個上限 32 MiB。介面可切換深淺色，部分錯誤、原生對話框及匯出報告保留英文。

- 多選圖片可批次另存，須選定現有資料夾。遇到同名檔案會拒絕覆寫。取消會在檔案之間生效，已完成的複本會保留。
- Windows 文字辨識只提供線索。手動遮蓋會將透明部分鋪白，另存無透明度的新 PNG 並核對黑色像素。請以原尺寸檢查邊界及其他位置。
- 香港身份證校驗碼、電話、電郵、付款卡及憑證格式僅屬提示，可能有誤報或遺漏。即使未有發現，亦不代表檔案安全。

[快速入門及手動設定「傳送到」](docs/QUICKSTART.md) · [驗收紀錄](docs/ROADMAP_VALIDATION.md) · [Windows／Linux 候選版 CI](https://github.com/adrianckc/BeforeSend/actions/runs/52809053664)

![原生 Windows 繁中深色介面，使用合成資料](docs/rc-dark.png)

v0.2 支援逐一選擇符合條件的 JPEG/PNG，按 Create image copy 另存新檔，可移除指定 EXIF/GPS、XMP、文字及時間等 Metadata；保留編碼圖像及 ICC。原檔不變、拒絕覆寫、清理後重新核對。非正常 EXIF 旋轉、Progressive JPEG、多段掃描、APNG、損壞 CRC 或尾隨資料會拒絕清理。透明像素仍可能藏有 RGB，像素及保留 Metadata 未全面驗證，結果仍標示 PARTIAL。Office/PDF 暫不提供清理。不等於完整 DLP、惡意程式掃描或安全認證。JSON 報告可能包含檔名、壓縮檔成員路徑及雜湊，分享前請覆核。

原創程式 MIT OR Apache-2.0 雙重授權；第三方授權保持不變。詳見 [英文文件](README.md)。


## v0.3 分享摘要及文字私隱提示

- **Save share summary**：只匯出整批報告數量、風險、涵蓋限制及固定檢查代碼；不匯出檔名、ZIP 成員路徑、雜湊、檔案大小、原文或動態限制文字。前後對比計作兩份報告。統計資料仍可能透露背景，分享前要人工確認。
- **Save detailed JSON**：原有詳細報告供本機核對，可能包含敏感檔名及路徑。
- 增加疑似電郵地址及通過 Luhn 校驗的 13–19 位數字（疑似付款卡）。只是提示，並非確認付款卡或完整個資偵測；可能誤報或漏報。PDF、圖片像素、加密內容及跨 XML 片段仍未全面分析。
- 高風險結果獨立於涵蓋限制，顯示 HIGH + PARTIAL，避免被 PARTIAL 標籤掩蓋。
- CLI：`beforesend scan-summary FILE [FILE...]`，保留原有 exit code。兩種 JSON 儲存均只建立新 .json 檔，不覆蓋現有檔案。

可選 PDF 文字解析必須明確指定本機可信 Python 及 pypdf 7.4.2；其他版本會拒絕，未包含套件，也不會自動下載。
