**EonMakers AI Agent**

[English](../../README.md) · **简体中文** · [繁體中文](../zh-Hant/README.md) · [Español](../es/README.md) · [Português (Brasil)](../pt-BR/README.md) · [Bahasa Indonesia](../id/README.md) · [हिन्दी](../hi/README.md)

# 我们的使命

**AI 时代的教育需要一种新的形式，而它还没有出现。**

我们正在一起创造它。

**燃料耗尽前，你能让火星车安全着陆吗？** 把这个问题做成一款人人都能玩的游戏。用 EonMakers 和电脑上的 AI 应用，你还可以搭建互动实验室、制作短片，或用一张图讲清一个想法。从一句话开始，不需要编程经验。

**[开始第一个项目](#1-选择-ai-应用)** · [我已有 AI 应用](#2-连接-eonmakers)

## 每日免费积分

**300 积分能做什么？** 大约能生成 **68 秒的 720p 视频**，或 **14.3 分钟的旁白**。选一种最适合讲解你这个想法的方式。

| 生成内容 | 300 积分 |
|---|---:|
| 视频 · H3 · 720p | **≈ 68秒** |
| 图片 · FLUX.2 \[klein\] 4B · 768 × 512 | **≈ 270张图片** |
| 语音 · Qwen3 TTS | **≈ 14.3分钟** |
| 音乐 · MiniMax Music 3 | **≈ 12分钟** |
| 音效 · MOSS | **≈ 7.4分钟** |

*根据 L4 测试结果估算，每项均假设将 300 积分全部用于同一个模型。实际产量会有所不同。*

生成图片时，本地智能体默认先尝试 **Codex CLI**，再尝试 **agy CLI**。如果两者都无法完成请求，就改用 **FLUX.2**。 图片数量仅按 FLUX.2 连续根据文字生成 768 × 512 图片估算。生成更大的图片或使用参考图编辑时，可能消耗更多积分。

**谁可以领取？** 每日免费积分仅面向为 EonMakers 作出有价值贡献的创作者。领取资格和积分额度可能会根据[使用条款](https://eonmakers.org/terms-zh/)调整。

登录后访问 [EonMakers.com](https://eonmakers.com/)，每天最多可领取 **300 积分**。仅打开 AI 应用无法领取。

<details>
<summary>每日上限和费用如何计算</summary>

- 每天首次访问时，余额最多补到 **1,000 积分**，包括正在运行的任务占用的积分。余额为 850 时，可领取 150。如果已有 1,000 或更多，当天即使稍后消费也无法再领取。
- 每天 UTC 零点重置。已领取的积分不会过期，错过的天数不能补领。
- 在电脑上策划项目、搭建实验室或制作游戏不消耗 EonMakers 积分。AI 应用可能另行收费。
- 云端生成图片、语音、音乐、音效和视频，每处理 6 秒消耗 1 积分，包括制作样片时生成的素材。失败或取消的任务不收费。免费积分生成的视频没有 EonMakers 水印。
- 首次下载普通素材消耗 1 积分，自定义角色消耗 5 积分。再次下载同一版本免费。

</details>

## 1. 选择 AI 应用

在 Mac、Windows 或 Linux 电脑上安装以下任一应用并登录。如果你已有能处理本地文件的 AI 应用，也可以直接使用。

- [Codex](https://openai.com/codex/) · 使用 ChatGPT 账号。
- [Claude](https://claude.com/download) · 登录并选择 **Code**。
- [Google Antigravity](https://antigravity.google/download) · 使用 Google 账号。

## 2. 连接 EonMakers

新建一个名为 EonMakers 的空文件夹，在里面开始新对话。粘贴下面的内容并按回车键。

```text
请从下面的地址帮我安装 EonMakers Local Agent。
https://github.com/eonmakers/eonmakers-agent
按照仓库里的说明，使用最新稳定版，将 EonMakers 添加到这个应用。
请在浏览器中打开登录页面，并显示供我核对的验证码。
请帮我完成技术步骤，准备好后告诉我。
```

仔细检查下载和安装请求。在浏览器里登录，核对网页和应用中的验证码。只有在你本人发起请求且两处验证码一致时，才点击 **Create key and connect**。切勿把密钥粘贴到聊天中。

## 3. 动手创作

选一段提示词粘贴到 AI 应用中。也可以换成你最想教给别人的内容。

**游戏**

```text
请用 EonMakers 做一个火星着陆游戏。
给我有限的燃料和一个推力调节器。
每次尝试后，展示着陆速度的变化。
请一步步引导我，给我看预览。
上传文件或消耗积分前，先征得我的同意。
```

**实验室**

```text
请用 EonMakers 做一个日晷。
让我拖动太阳，先看影子猜时间，再揭晓答案。
请一步步引导我，给我看预览。
上传文件或消耗积分前，先征得我的同意。
```

**短片**

```text
请用 EonMakers 做一部关于人类第一次打电话的一分钟短片。
从电线里传来的人声开始。
先给我看剧本。
请一步步引导我，给我看预览。
上传文件或消耗积分前，先征得我的同意。
```

**海报**

```text
请用 EonMakers 做一张海报，按相同比例画出历史上最高的几座塔，旁边画一个人作为参照。
请一步步引导我，给我看预览。
上传文件或消耗积分前，先征得我的同意。
```

试用预览，告诉应用你想改哪里。如果制作短片，请先看样片，再决定是否生成视频。

## 4. 分享作品

你可以把作品留在电脑上，也可以提交给 EonMakers 审核。准备好后，粘贴下面的请求。

```text
请检查我的项目，具体列出会提交给 EonMakers 的内容。
等我确认后再提交审核。
```

在 [EonMakers.com](https://eonmakers.com/projects/) 的**项目**页面查看审核结果。

## 需要帮助？

```text
出了点问题。
请用简单的话解释发生了什么，并帮我修复。
如果需要我操作，请一步步告诉我具体点哪里。
```

[在 Discord 上提问](https://discord.gg/myf9RRhfxN)

## 创作须知

- 本地创作不需要 EonMakers 账号。云服务需要账号，并可能消耗积分。
- 作品归你所有。发布到社交平台时，包括已开通收益的频道，请在帖子或简介中附上 [eonmakers.org](https://eonmakers.org/) 链接。投稿须遵守[创作者条款](https://eonmakers.org/terms-zh/)。其他商业用途须事先获得[书面许可](mailto:support@ntense.ai)。
- 下载的素材保留各自的许可条款。请让应用核对使用权限和署名要求。

[用户手册](../../MANUAL.md) · [AI 助手安装指南](../../AGENTS.md) · [参与贡献](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) · [许可证](../../LICENSE)

你保留所贡献代码的所有权，并授予 Ntense AI Pty Ltd 使用、修改、分发和商业化该代码的非独占许可。许可证涵盖代码、文档、智能体指令和提示词，允许非商业使用、非商业研究、评估及上述分享。

## 开放权重模型致谢

感谢以下团队分享模型权重，为 EonMakers 的创作工具提供支持。

- **视频** · [MiniMax H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) (MiniMax)
- **语音** · [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS) (Alibaba Qwen)
- **音乐** · [MiniMax Music 3](https://huggingface.co/MiniMaxAI/MiniMax-Music3) (MiniMax)
- **音效** · [MOSS-SoundEffect v2.0](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) (OpenMOSS)
- **图片** · [FLUX.2 \[klein\] 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8) (Black Forest Labs)

---

*The Source Code of Civilization*<br>
Decode civilization. Create the future.

Copyright © 2026 Ntense AI Pty Ltd.
