**EonMakers AI Agent**

[English](../../README.md) · [简体中文](../zh-Hans/README.md) · **繁體中文** · [Español](../es/README.md) · [Português (Brasil)](../pt-BR/README.md) · [Bahasa Indonesia](../id/README.md) · [हिन्दी](../hi/README.md)

# 我們的使命

**AI 時代的教育需要一種新的形式，而它還沒有出現。**

我們正在一起創造它。

**燃料耗盡前，你能讓火星車安全著陸嗎？** 把這個問題做成一款人人都能玩的遊戲。透過 EonMakers 和電腦上的 AI 應用程式，你還可以打造互動實驗室、製作短片，或用一張圖解釋一個概念。從一句話開始，不需要寫程式的經驗。

**[開始第一個專案](#1-選擇-ai-應用程式)** · [我已有 AI 應用程式](#2-連接-eonmakers)

## 每日免費點數

**300 點能做什麼？** 大約能產生 **68 秒的 720p 影片**，或 **14.3 分鐘的旁白**。挑一種最適合表達你想法的方式。

| 產出內容 | 300 點 |
|---|---:|
| 影片 · H3 · 720p | **≈ 68秒** |
| 圖片 · FLUX.2 \[klein\] 4B · 768 × 512 | **≈ 270張圖片** |
| 語音 · Qwen3 TTS | **≈ 14.3分鐘** |
| 音樂 · MiniMax Music 3 | **≈ 12分鐘** |
| 音效 · MOSS | **≈ 7.4分鐘** |

*根據 L4 測試結果估算，每項都假設將 300 點全部用在同一個模型上。實際產出會有所不同。*

產生圖片時，本機代理程式預設先試用 **Codex CLI**，再嘗試 **agy CLI**。如果兩者都無法完成要求，就改用 **FLUX.2**。 圖片數量僅以 FLUX.2 連續將文字轉成 768 × 512 圖片的測試結果估算。產生更大的圖片或使用參考圖編輯時，可能消耗更多點數。

**誰可以領取？** 每日免費點數僅提供給為 EonMakers 帶來有價值貢獻的創作者。領取資格與點數額度可能依[使用條款](https://eonmakers.org/terms-zh-hant/)調整。

登入後造訪 [EonMakers.com](https://eonmakers.com/)，每天最多可領取 **300 點**。只開啟 AI 應用程式無法領取。

<details>
<summary>每日上限與費用如何計算</summary>

- 每天第一次造訪時，餘額最多補到 **1,000 點**，包含執行中任務預留的點數。餘額為 850 點時可領取 150 點。若已有 1,000 點以上，即使稍後花掉一些，當天也無法再領取。
- 每天 UTC 零時重設。已領取的點數不會過期，錯過的天數無法補領。
- 在電腦上規劃專案、打造實驗室或製作遊戲不消耗 EonMakers 點數。AI 應用程式可能另行收費。
- 在雲端生成圖片、語音、音樂、音效和影片，每處理 6 秒消耗 1 點，包括製作樣片時產生的素材。失敗或取消的任務不收費。用免費點數製作的影片沒有 EonMakers 浮水印。
- 第一次下載一般素材需 1 點，自訂角色需 5 點。再次下載相同版本免費。

</details>

## 1. 選擇 AI 應用程式

在 Mac、Windows 或 Linux 電腦上安裝以下任一款應用程式並登入。若已有能處理本機檔案的 AI 應用程式，也可以直接使用。

- [Codex](https://openai.com/codex/) · 使用 ChatGPT 帳號。
- [Claude](https://claude.com/download) · 登入並選擇 **Code**。
- [Google Antigravity](https://antigravity.google/download) · 使用 Google 帳號。

## 2. 連接 EonMakers

建立一個名為 EonMakers 的空資料夾，在裡面開始新對話。貼上以下訊息並按 Enter。

```text
請從以下網址幫我安裝 EonMakers Local Agent。
https://github.com/eonmakers/eonmakers-agent
按照儲存庫裡的說明，使用最新穩定版，將 EonMakers 加入這個應用程式。
請在瀏覽器中開啟登入頁面，顯示供我核對的驗證碼。
請幫我處理技術步驟，準備好後告訴我。
```

仔細檢查下載和安裝請求。在瀏覽器中登入，核對網頁和應用程式上的驗證碼。只有在你親自提出請求且兩處驗證碼一致時，才點選 **Create key and connect**。切勿將金鑰貼到聊天中。

## 3. 動手創作

選一段提示詞貼到 AI 應用程式，也可以換成你最想教給別人的主題。

**遊戲**

```text
請用 EonMakers 做一款火星著陸遊戲。
給我有限的燃料和一個推力控制器。
每次嘗試後，顯示著陸速度的變化。
請一步步引導我，讓我先看預覽。
上傳檔案或使用點數前，先徵得我的同意。
```

**實驗室**

```text
請用 EonMakers 做一個日晷。
讓我拖曳太陽，先看影子猜時間，再揭曉答案。
請一步步引導我，讓我先看預覽。
上傳檔案或使用點數前，先徵得我的同意。
```

**短片**

```text
請用 EonMakers 做一部關於人類第一通電話的一分鐘短片。
從電線裡傳來的人聲開始。
先給我看劇本。
請一步步引導我，讓我先看預覽。
上傳檔案或使用點數前，先徵得我的同意。
```

**海報**

```text
請用 EonMakers 做一張海報，按相同比例畫出歷史上最高的幾座塔，旁邊畫一個人當作對照。
請一步步引導我，讓我先看預覽。
上傳檔案或使用點數前，先徵得我的同意。
```

試用預覽，告訴應用程式你想修改的地方。製作短片時，先看樣片再決定是否生成影片。

## 4. 分享作品

你可以將作品留在電腦上，也可以提交給 EonMakers 審核。準備好後，貼上以下請求。

```text
請檢查我的專案，逐項列出會提交給 EonMakers 的內容。
等我同意後再送審。
```

在 [EonMakers.com](https://eonmakers.com/projects/) 的**專案**頁面查看審核結果。

## 需要協助？

```text
遇到問題了。
請用簡單的話說明發生什麼事，並幫我修復。
如果需要我操作，請一步步告訴我具體要點哪裡。
```

[到 Discord 提問](https://discord.gg/myf9RRhfxN)

## 創作須知

- 在本機創作不需要 EonMakers 帳號。雲端服務需要帳號，並可能消耗點數。
- 作品歸你所有。發佈到社群平台時，包括已開啟營利功能的頻道，請在貼文或說明中附上 [eonmakers.org](https://eonmakers.org/) 連結。投稿須遵守[創作者條款](https://eonmakers.org/terms-zh-hant/)。其他商業用途須事先取得[書面許可](mailto:support@ntense.ai)。
- 下載的素材保留各自的授權條款。請讓應用程式確認使用權限及署名要求。

[使用手冊](../../MANUAL.md) · [AI 助手安裝指南](../../AGENTS.md) · [參與貢獻](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) · [授權條款](../../LICENSE)

你保有所貢獻程式碼的所有權，並授予 Ntense AI Pty Ltd 使用、修改、散布及商業化該程式碼的非專屬授權。授權條款涵蓋程式碼、文件、代理程式指令和提示詞，允許非商業使用、非商業研究、評估及上述分享。

## 開放權重模型致謝

感謝以下團隊分享模型權重，讓 EonMakers 的創作工具得以運作。

- **影片** · [MiniMax H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) (MiniMax)
- **語音** · [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS) (Alibaba Qwen)
- **音樂** · [MiniMax Music 3](https://huggingface.co/MiniMaxAI/MiniMax-Music3) (MiniMax)
- **音效** · [MOSS-SoundEffect v2.0](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) (OpenMOSS)
- **圖片** · [FLUX.2 \[klein\] 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8) (Black Forest Labs)

---

*The Source Code of Civilization*<br>
Decode civilization. Create the future.

Copyright © 2026 Ntense AI Pty Ltd.
