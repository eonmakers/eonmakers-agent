# EonMakers AI Agent

**Coming soon**

*The Source Code of Civilization*
Decode civilization. Create the future.

EonMakers AI Agent will help you turn a moment in history into an educational video, a 3D game or an interactive lab that others can learn from.

Imagine you’re responsible for a grain store in ancient Uruk. Grain comes in, workers collect their shares and the next harvest is months away. How would you keep track of what’s left? In our first learning experience, you invent a system of your own before comparing it with the methods early scribes used.

Our goal is to help you build experiences like this with tools you choose. You won’t need to buy tokens from EonMakers. Optional cloud services, including video, speech and music through [ntense.ai](https://ntense.ai/), may have their own charges.

## Install and connect

Download the archive for your computer from [GitHub Releases](https://github.com/eonmakers/eonmakers-agent/releases). Choose a prerelease only if you want to test a beta. Check the archive against the release’s `SHA256SUMS`, extract it and put `eon` (Windows: `eon.exe`) on your PATH. Run `eon --version` and `eon skills install` to set up your AI tools.

Run `eon login` in your own terminal. Sign in on EonMakers, check the eight characters against your terminal, then click **Create key and connect**. Allow local network access if the browser asks. Only approve a request you started. A connected agent can spend your credits. A login expires after five minutes if you leave it unfinished.

Over SSH or on a computer without a browser, open [Agent & APIs](https://eonmakers.com/ai-agent/) on a trusted device. Click **Create key**, copy the key once, then paste it at the hidden prompt on the machine that will use it. SSH selects this mode automatically. You can also run `eon login --paste`. Keep keys out of chat, shell commands and shared files.

The CLI uses `https://api.eonmakers.com/v1` and keeps the saved key in a private file at `~/.eon/auth/key`. The file contains the key in plain text. Protect your OS account and backups. Run `eon auth-status` to see the active source without displaying the key. `eon logout` forgets the saved login on this device. Revoke old or lost keys on the website.

### Manual settings

The shell environment takes priority, followed by the closest `.env` in this directory or its parents, then the saved login. Set both values together. A partial override stops the command to protect your saved key.

```dotenv
NTENSE_MEDIA_BASE_URL=https://api.eonmakers.com/v1
NTENSE_API_KEY=replace-with-your-own-key
```

Use a private, ignored file. Remove both settings to return to the saved login. Run `eon media models` to check access without requesting a render.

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

Contributions are welcome. You keep ownership of what you contribute. By contributing, you grant Ntense AI Pty Ltd a **non-exclusive** licence to use, modify, distribute and commercialise it. Read the [contributing guide](CONTRIBUTING.md) before you start.

## Licence

**Non-commercial use, research and evaluation only.**

Copyright © 2026 Ntense AI Pty Ltd. Ntense AI Pty Ltd is the licensor.

One [licence](LICENSE) covers this whole project: the source code, documentation, agent instructions and prompts. Third-party materials keep their own terms.

We don’t claim ownership of the work you create with the agent. Using the agent to create commercial work needs our permission first.

For commercial use or redistribution, contact [support@ntense.ai](mailto:support@ntense.ai).
