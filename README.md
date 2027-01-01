# EonMakers AI Agent

**Public beta**

*The Source Code of Civilization*
Decode civilization. Create the future.

EonMakers AI Agent helps you turn a moment in history into an educational video, a 3D game or an interactive lab that others can learn from.

Imagine you’re responsible for a grain store in ancient Uruk. Grain comes in, workers collect their shares and the next harvest is months away. How would you keep track of what’s left? You could build a lab where learners invent their own system and compare it with the methods early scribes used.

You can work locally without an EonMakers account. During preview, you need an approved account for cloud services. Generating media or downloading assets can cost credits.

**Using an AI assistant?** Ask it to read [AGENTS.md](AGENTS.md) before starting your project. For example, “Help me make a one-minute film about how early scribes kept track of grain. Show me the storyboard before spending credits.”

## Set up with an AI assistant

Paste this into Codex, Claude, Google Antigravity or another AI app that can work with files on your computer:

> Set up EonMakers Local Agent for me from https://github.com/eonmakers/eonmakers-agent and do the technical steps yourself.

The app may ask before it downloads or installs something. Your browser opens once so that you can sign in and connect.

**Steps for the assistant**

1. Use only the [releases of this repository](https://github.com/eonmakers/eonmakers-agent/releases). Take the newest stable release. If there is none, tell the user that it is a beta and take the newest one that has files for their computer.
2. Download the archive for their system and `SHA256SUMS`. Stop if the checksum does not match.
3. Put `eon` (Windows: `eon.exe`) in a folder the user owns, such as `~/.local/bin` or `%LOCALAPPDATA%\Programs\eon`. Never use administrator rights. Ask before you add that folder to their PATH.
4. Run `eon --version`, then `eon skills install`. If a later session cannot find `eon`, use its full path.
5. Read `eon guide start` and connect their account as it describes. Only the user may sign in and approve the key.
6. Tell the user that EonMakers is ready. If the app must be restarted to find the new skill, say so. Ask what they would like to make.

## Install and connect

To do it yourself, download the archive for your computer from [GitHub Releases](https://github.com/eonmakers/eonmakers-agent/releases). Choose a prerelease only if you want to test a beta. Check the archive against the release’s `SHA256SUMS`, extract it and put `eon` (Windows: `eon.exe`) on your PATH. Run `eon --version` and `eon skills install` to set up your AI tools.

Run `eon login`. Sign in on EonMakers, check that the eight characters match the ones `eon login` shows, then click **Create key and connect**. Allow local network access if the browser asks. Only approve a request you started. A connected agent can spend your credits. A login expires after five minutes if you leave it unfinished.

Over SSH or on a computer without a browser, open [Agent & APIs](https://eonmakers.com/ai-agent/) on a trusted device. Click **Create key**, copy the key once, then paste it at the hidden prompt on the machine that will use it. SSH selects this mode automatically. You can also run `eon login --paste`. Keep keys out of chat, shell commands and shared files.

The CLI uses `https://api.eonmakers.com/v1` and keeps the saved key in a private file at `~/.eon/auth/key`. The file contains the key in plain text. Protect your OS account and backups. Run `eon auth-status` to see the active source without displaying the key. `eon logout` forgets the saved login on this device. Revoke old or lost keys on the website.

### Manual settings

The shell environment takes priority, followed by the closest `.env` in this directory or its parents, then the saved login. Set both values together. A partial override stops the command to protect your saved key.

```dotenv
NTENSE_MEDIA_BASE_URL=https://api.eonmakers.com/v1
NTENSE_API_KEY=replace-with-your-own-key
```

Use a private, ignored file. Remove both settings to return to the saved login. Run `eon media models` to check access without requesting a render.

## Local pictures

For a new image or edit, the local assistant follows `eon guide image`. It tries Codex CLI first, agy CLI second and the FLUX API last. An explicit tool or model choice overrides the default. If that choice is unavailable, the assistant reports it and waits. The assistant checks for a usable output before continuing. The direct `eon media image` command requests the API and can spend credits. Use `--dry-run` to inspect that request offline.

## Source code

This repository contains the EonMakers AI Agent source code, setup instructions and examples.

## Contribution reports

Run `eon work steps` to list the supported techniques. Set `buildSteps` in `contribution.json` to the steps you actually used in order. Include at least one technique and one check. For example, `["blender", "blender-render", "ffmpeg", "test-playback"]` describes an animation rendered in Blender, encoded in FFmpeg and checked by playing it back. The dashboard explains each step using fixed text. Keep personal details, prompts, paths, credentials, service addresses and logs out of the package.

To report model use, put a contribution-only `usage.json` next to `contribution.json`, outside `items/`. Use public provider and model identifiers. The numbers below are illustrative.

```json
{"models":[{"provider":"openai","model":"gpt-5","input":800,"cached":200,"output":50,"reasoning":10}]}
```

Count uncached input, cached reads and cache writes (`cacheWrite`) separately. Include reasoning in output. You can also select JSON or JSONL exports from Codex, Claude, Gemini, OpenCode and OpenAI-compatible clients. Use one complete single-project session per file. Pass `--usage FILE` once for each export instead of the default file. The importer reads your selected files locally and sends only provider and model IDs and counts in the usage report. It never searches your account history.

```sh
eon work submit tides --dry-run
eon work submit tides
```

Review the preview and obtain approval before submitting. Only administrators can see the usage report in Ops. Requesters see the educational explanation. Missing measurements or prices remain unknown. Estimates are for reference only and do not change credits or revenue shares.

The Rust importer is independent. Thanks to [ccusage](https://github.com/ccusage/ccusage) for its work on usage reporting and the meter used by the cloud builder. [Models.dev](https://models.dev/) provides the reference price catalogue.

## Contributing

Contributions are welcome. You keep ownership of what you contribute. By contributing, you grant Ntense AI Pty Ltd a **non-exclusive** licence to use, modify, distribute and commercialise it. Read the [contributing guide](https://github.com/eonmakers/eonmakers-agent/blob/dev/CONTRIBUTING.md) before you start.

## Licence

The [licence](LICENSE) covers the source code, documentation, agent instructions and prompts. Ntense AI Pty Ltd permits non-commercial use, non-commercial research, evaluation and the sharing described below.

### Your work

We don’t claim ownership of the work you create with the EonMakers Agent. You may post it publicly on social media, including on a monetised channel, with a link to [eonmakers.org](https://eonmakers.org/) in the post or its description. You may also submit it to [eonmakers.com](https://eonmakers.com/) under our creator terms.

Before using the agent for other commercial work, please get our written permission. Contact [support@ntense.ai](mailto:support@ntense.ai) for commercial use, redistribution of the agent or hosting it as a service.

### Assets you use

Assets you download from [EonMakers.com](https://eonmakers.com/) through the agent keep their original licences. You may use, modify or share each asset only as its licence allows. Include any required credits and notices. If you plan to share your work, choose assets whose licences allow that use.

Copyright © 2026 Ntense AI Pty Ltd.

### CPU tasks during the pilot

Use local FFmpeg and browser checks for ordinary accounts. A co-maker claim is for your local
agent. Run <code>eon work checkout LINK</code> in a new project folder. Cloud Builder cannot
take over an assignment link.

Remote CPU calls require an active builder key or an authorized render admin key.
Use <code>eon media cpu thumbnail clip.mp4 --out frame.jpg</code> or
<code>eon media cpu trim clip.mp4 --start 2 --duration 6 --out part.mp4</code>.
The 32 MiB input limit applies across all files. For the isolated browser, use
<code>eon media cpu preview request.json --out sheet.json</code> with a preview request containing
the item name, page and files with relative paths and base64 bodies. The command polls through
the configured API and releases the task. Choose a new output path. If the service restarts
before retrieval, rerun the command. It does not resume a lost media job automatically.
