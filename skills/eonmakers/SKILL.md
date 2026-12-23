---
name: eonmakers
description: Make video clips, speech, music and sound effects, and cut videos, with the eon command, for educational films, games and labs. Use when the user asks for generated media, a narrated clip, a character's voice, a score or a sound effect, or wants to delete parts of a video.
---

# EonMakers

The `eon` command does the work and holds the instructions. Read only what the current step needs.

1. Run `eon guide` to see the topics.
2. Before making media, read `eon guide media` once. Then read the guide for what you are making, such as `eon guide speech`.
3. Run `eon media COMMAND --help` for options, and `eon media models MODEL` for limits.

Some commands open a page in the user's browser. Run the command again to show it. It reuses the page that is running, so never start another or change the port unless the user asks. Stop it with `eon web stop` when they have finished.

If `eon` is not found, tell the user it needs installing. If it asks for an address or a key, ask the user to set them. Never print a key or put one in a file you share.
