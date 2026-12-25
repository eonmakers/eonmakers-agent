# Explainer videos: motion graphics and whiteboards

For an idea that is best drawn: animated diagrams, type and real screens, or a pen on a whiteboard, timed to a voice or a song. 1920 × 1080 unless the plan says otherwise. For acted scenes use `eon guide film`. For a lesson of several minutes, up to 15, that also has clips, 3D or footage, start with `eon guide lesson`.

```sh
eon motion new lesson
eon motion new lesson --board
eon motion check lesson/plan.json
eon motion sound lesson/plan.json
eon motion stills lesson/plan.json --out stills.jpg
eon motion render lesson/plan.json --out final.mp4
```

1. **Plan** in words, scenes and sounds: `eon guide motion-plan`. For a whiteboard also read `eon guide board`; it needs no page. Show the user the script before anything is recorded.
2. **Check.** Fix every error.
3. **Sound.** Records the lines, writes the music, adds the effects and mixes them in `made/`. The recorded voice decides all the timing, so do this before the pictures. It names any line that came out badly. Only changed lines are recorded again.
4. **Page.** Write `scene.html`: `eon guide motion-page`.
5. **Stills.** Look at the sheet, and fix every problem the command prints. `--at 3.2,8` looks at other moments.
6. **Render.** Writes the video, captions (`.vtt`) and a cover (`.jpg`). `--max-size 20` keeps it under 20 MB. `--cover 12` picks the cover's moment. `--only idea` draws one scene again and keeps the others.

Look at the finished video with `eon media frames final.mp4 --out sheet.jpg`. You cannot hear it, so ask the user to listen to the voice and mix.

## What kind of video

Decide first, because it sets the script's shape.

- **Teaching** (the usual): a concrete problem → the idea in one plain sentence, within the first quarter → watch it work on one example → where the learner meets it → one thing to do or remember. At most three new terms, each shown when first said. Show the real thing the learner will meet, such as the command, page or log, large enough to read. Mark made-up values as examples.
- **Comparing two things**: the same example both ways, then the one rule that decides.
- **Steps**: a token travels along a track, one station a step, with the place it can fail.
- **Story**: setup, want, obstacle, turn, end. One person to follow.
- **Launch**: the problem, the product in a line, three moments of use, what to do next. Only claims the user gave you.
- **Numbers**: the question, one chart built piece by piece, the surprise, the point.
- **Song**: the song is the whole sound, and scenes follow its parts.

## Script

Write for the ear: short sentences, one idea each. 2.5 words are about a second. Open with a question, a problem or a striking picture, not a title. With two speakers, let the second ask what a learner would ask.

## One picture or clip of a page

This turns any HTML file into a picture or a silent clip, for a diagram or a screen to use in a film.

```sh
eon motion page card.html --out card.png --width 1280 --height 720 --scale 2
eon motion page demo.html --out demo.mp4 --seconds 6
```

Chrome or Edge must be installed. The program uses it without a window and leaves the user's own browser alone.
