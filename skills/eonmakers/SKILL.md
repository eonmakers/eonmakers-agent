---
name: eonmakers
description: Make films, explainer videos, lessons, interactive labs, browser games, 3D models, video clips, speech, music and sound effects, and cut videos, with the eon command. Use when the user asks for any of these, a narrated clip, a character's voice, a score, or a 3D model of something in a video.
---

# EonMakers

The `eon` command does the work and holds the instructions. Read only what the current step needs.

1. Run `eon guide` to see the topics.
2. Read the guide for the task: `film`, `motion` (explainers), `lesson`, `lab`, `game`, `model` or `cut`. Before making media, read `media` once, and before a 3D model, `library`. To send work to EonMakers: `work`.
3. `--help` gives any command's options, and `eon media models MODEL` a model's limits.

Some commands open a page in the user's browser. Run the command again to show it. It reuses the page that is running, so never start another or change the port unless the user asks. Stop it with `eon web stop` when they have finished.

If `eon` is not found, tell the user it needs installing. If it asks for an address or a key, ask the user to set them. Never print a key or put one in a file you share.
