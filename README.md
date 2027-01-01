**EonMakers AI Agent**

**English** · [简体中文](docs/zh-Hans/README.md) · [繁體中文](docs/zh-Hant/README.md) · [Español](docs/es/README.md) · [Português (Brasil)](docs/pt-BR/README.md) · [Bahasa Indonesia](docs/id/README.md) · [हिन्दी](docs/hi/README.md)

# Our mission

**Education needs a new form for the AI age, and it hasn’t appeared yet.**

We’re building it together.

**Could you land a rover on Mars before the fuel runs out?** Build the game, try a landing, then hand the controls to a friend. With EonMakers and an AI app on your computer, you can turn a question into a game, a lab or a short film. Start with one sentence. No coding experience needed.

**[Make your first project](#1-choose-an-ai-app)** · [I already have an AI app](#2-connect-eonmakers)

## Your free daily credits

**What could you make with 300 credits?** You could generate about **68 seconds of 720p video** for a short film or **14.3 minutes of narration** for a lesson.

| Output | 300 credits |
|---|---:|
| Video · H3 · 720p | **≈ 68 sec** |
| Images · FLUX.2 \[klein\] 4B · 768 × 512 | **≈ 270 images** |
| Speech · Qwen3 TTS | **≈ 14.3 min** |
| Music · MiniMax Music 3 | **≈ 12 min** |
| Sound effects · MOSS | **≈ 7.4 min** |

*L4 benchmark estimates for 300 credits spent on a single model. Actual output varies.*

By default, the Local Agent tries **Codex CLI** first for images, then **agy CLI**. If neither can handle the request, it falls back to **FLUX.2**. The estimate assumes you generate 768 × 512 images from text in one run with FLUX.2. Larger images and edits with references can use more credits.

**Who can receive credits?** Free daily credits are reserved for creators who make valuable contributions to EonMakers. Eligibility and amounts may change under our [Terms](https://eonmakers.org/terms/).

Visit [EonMakers.com](https://eonmakers.com/) while signed in to claim **up to 300 credits a day**. Opening your AI app alone won’t claim them.

<details>
<summary>How the daily limit and prices work</summary>

- Your first visit of the day adds up to 300 credits, stopping at **1,000**. Credits reserved for running jobs count toward that limit. If you have 850, you get 150. If you have 1,000 or more, you get none that day, even if you spend some later.
- The day resets at midnight UTC. Credits you receive don’t expire. Missed days don’t accumulate.
- Planning, building a lab or making a game locally costs no EonMakers credits. Your AI app may charge separately.
- Cloud images, speech, music, sound and video cost 1 credit per 6 seconds of processing, including media made for a mockup. Failed or cancelled jobs cost nothing. Video made with free credits has no EonMakers watermark.
- An asset costs 1 credit on first download, or 5 for a custom character. Downloading the same version again is free.

</details>

## 1. Choose an AI app

On a Mac, Windows or Linux computer, install one of these apps and sign in. If you already have an AI app that can work with local files, use it.

- [Codex](https://openai.com/codex/) · Use your ChatGPT account.
- [Claude](https://claude.com/download) · Sign in and choose **Code**.
- [Google Antigravity](https://antigravity.google/download) · Use your Google account.

## 2. Connect EonMakers

Create an empty folder called EonMakers. Open it in your AI app, start a chat, then copy and paste this message and press Enter.

```text
Set up EonMakers Local Agent for me from
https://github.com/eonmakers/eonmakers-agent
Follow the setup instructions there. Use the latest stable release and add
EonMakers to this app. Open the sign-in page in my browser and show me the
code to check. Handle the technical steps for me and tell me when it’s
ready.
```

Review any download or installation requests. In your browser, sign in and check that the code matches the one in your app. Click **Create key and connect** only if you started the request and both codes match. Never paste your key into a chat.

## 3. Make something

Choose a prompt and paste it into your AI app. Change the subject to something you’d love to teach.

**Game**

```text
Use EonMakers to make a Mars landing game. Give me one tank of fuel and a
throttle. After each attempt, show how my landing speed changed.
Guide me one step at a time. Show me a preview and ask before uploading
files or spending credits.
```

**Lab**

```text
Use EonMakers to make a sundial. Let me drag the Sun across the sky and
guess the time from the shadow before revealing the answer.
Guide me one step at a time. Show me a preview and ask before uploading
files or spending credits.
```

**Film**

```text
Use EonMakers to make a one-minute film about the first telephone call.
Start with a voice coming through a wire. Show me the script first.
Guide me one step at a time. Show me a preview and ask before uploading
files or spending credits.
```

**Poster**

```text
Use EonMakers to make a poster of the tallest towers in history. Draw them
to the same scale with a person beside them.
Guide me one step at a time. Show me a preview and ask before uploading
files or spending credits.
```

Try the preview and tell your app what to change. For a film, review the mockup before approving video generation.

## 4. Share your work

Keep it on your computer or send it to EonMakers for review. When you’re ready, paste this request.

```text
Check my project and show me exactly what you’ll send to EonMakers. Wait
for my approval before submitting it for review.
```

Check **Projects** on [EonMakers.com](https://eonmakers.com/projects/) for the decision.

## Need a hand?

```text
Something went wrong. Explain what happened in plain words and help me fix
it. If I need to do something, tell me exactly where to click, one step at
a time.
```

[Ask on Discord](https://discord.gg/myf9RRhfxN)

## Good to know

- You can work locally without an EonMakers account. Cloud services require an account and can use credits.
- You own your work. For social posts, including on monetised channels, link to [eonmakers.org](https://eonmakers.org/) in the post or description. Submissions follow our [creator terms](https://eonmakers.org/terms/). Other commercial use requires [written permission](mailto:support@ntense.ai).
- Downloaded assets retain their own licences. Ask your app to check permissions and attribution.

[User manual](MANUAL.md) · [Setup guide for AI assistants](AGENTS.md) · [Contributing](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) · [Licence](LICENSE)

You keep ownership of code you contribute and grant Ntense AI Pty Ltd a non-exclusive licence to use, modify, distribute and commercialise it. The licence covers code, documentation, agent instructions and prompts. It permits non-commercial use, non-commercial research, evaluation and the sharing described above.

## Open-weight model credits

Thank you to the teams who shared the model weights behind EonMakers’ media tools.

- **Video** · [MiniMax H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) (MiniMax)
- **Speech** · [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS) (Alibaba Qwen)
- **Music** · [MiniMax Music 3](https://huggingface.co/MiniMaxAI/MiniMax-Music3) (MiniMax)
- **Sound effects** · [MOSS-SoundEffect v2.0](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) (OpenMOSS)
- **Images** · [FLUX.2 \[klein\] 4B](https://huggingface.co/black-forest-labs/FLUX.2-klein-4b-fp8) (Black Forest Labs)

---

*The Source Code of Civilization*<br>
Decode civilization. Create the future.

Copyright © 2026 Ntense AI Pty Ltd.
