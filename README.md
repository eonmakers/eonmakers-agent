# EonMakers AI Agent

**Coming soon**

*The Source Code of Civilization*
Decode civilization. Create the future.

EonMakers AI Agent will help you turn a moment in history into an educational video, a 3D game or an interactive lab that others can learn from.

Imagine you’re responsible for a grain store in ancient Uruk. Grain comes in, workers collect their shares and the next harvest is months away. How would you keep track of what’s left? In our first learning experience, you invent a system of your own before comparing it with the methods early scribes used.

Our goal is to help you build experiences like this with tools you choose. You won’t need to buy tokens from EonMakers. Optional cloud services, including video, speech and music through [ntense.ai](https://ntense.ai/), may have their own charges.

We’ll publish the agent, setup instructions and examples here when they’re ready. In the meantime, [explore EonMakers](https://eonmakers.com/).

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
