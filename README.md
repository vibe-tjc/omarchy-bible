# 聖經（omarchy-bible）

Omarchy 上的桌面聖經閱讀器：離線、中英對照、以閱讀為主。

A local-first Bible reader for Omarchy. Traditional Chinese CUV 1919 神版 alongside the King James Version.

## 安裝

Omarchy／Arch 建議裝 AUR 的預編套件（上架後）：

```bash
yay -S omarchy-bible-bin
```

或從 [Releases](https://github.com/vibe-tjc/omarchy-bible/releases) 下載 Linux 的 `omarchy-bible-*-x86_64.tar.gz`，或 macOS（Apple Silicon）的 `omarchy-bible-*-macos-arm64.tar.gz`。

從原始碼跑（Linux 與 macOS）：

```bash
cargo run -p omarchy-bible
```

套件格式與發佈流程見 [docs/packaging.md](docs/packaging.md)。開發細節見 [docs/development.md](docs/development.md)。

## 經文

- 中文：**和合本 1919 神版**（公有領域）
- 英文：**King James Version**（公有領域）
- 全書 66 卷都在本機，開啟後不需要網路
- **沒有**收錄《新標點和合本》（CUNP），該譯本仍受香港聖經公會／聯合聖經公會著作權保護

## 功能

**閱讀**
- 點左上角的書卷名稱，依序選書卷、章、節。單章書卷會直接列出節號。點節號會捲到該節並標示經文，點「讀整章」則從章首開始
- 點章數（例如「1/50」）可略過選卷。選到一半可以返回重選，按 `Esc` 取消會保留原本的閱讀位置
- 用 `‹` `›` 或 `[` `]` 翻章，到卷首卷尾會跨卷
- 點「跳轉」輸入「約3:16」「John 3:16」或卷號「1:3:5」，成功後輸入欄會收起
- 點「和合本」或「KJV」讀單一譯本。「對照」會逐節左右並排，閱讀區變窄時改為中文在上、英文在下
- 點「專注」收起工具列，仍可用 `[` `]` 翻章。按 `Esc` 或點「退出專注」還原
- 搜尋、分享與希伯來文共用右側面板，窄視窗會把面板移到經文下方

**搜尋**
- 標題列「搜尋」，或按 `/`
- 預設搜你正在看的譯本；也可以改搜全部譯本
- 中文依原文片段（例如「神愛世人」），英文不區分大小寫
- 點結果會跳到那一章並標出經節

**設定**
- 標題列「設定」
- 主題：深色、淺色、跟隨系統
- 字級：小／中／大，或逐步加減
- `Esc` 關閉開著的面板

**分享經文**
- 點「分享」預設選取整章；若透過選節、跳轉或搜尋定位到某一節，就只選那一節
- 點節號或經文加入或移除該節，實心圓代表已選；出處自動合併，例如「詩篇 23:1，5–6」
- 選要帶的經文：和合本、KJV，舊約還有希伯來文
- 選要貼到哪裡：訊息、文件（帶格式）、筆記、試算表（每節一列）；排列可選逐節對照或整段分列，節數可開關
- 下方預覽就是「複製」會放進剪貼簿的內容

**希伯來文**
- 在分享模式以外，點舊約節號查看希伯來文原文與逐詞對齊（原文／音譯／直譯／意譯，由右至左）
- 點一個詞看 Strong's 編號、詞形與詞性；按 `Esc` 或點「關閉」收起面板

**其他**
- 介面是原生元件：Linux 用 GTK 4，macOS 用 AppKit（[Native Shell](https://nsh.dev)）
- `Ctrl+Q` 或 `Cmd+Q` 離開
