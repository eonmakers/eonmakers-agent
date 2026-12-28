# The parts of a lab: medium, art, sound, voice and film

## Choose by what the visitor touches

| The idea is about | Use |
|---|---|
| Words, choices, matching, small tables | HTML and CSS |
| Diagrams, graphs, geometry, up to a few hundred parts | SVG |
| Many moving things, drawing, physics, waves | 2D canvas |
| Grids, spreading, growth, populations, a playful world | Pixel art on a canvas |
| Every point computed: heat, light, fluids | Pixel data up to about 300 × 300, a WebGL shader beyond |
| Size, turning, fitting together, standing inside | three.js, only when depth is the lesson |
| A place or face that must feel real | A film clip around the lab |

Mixing is normal. Keep libraries in the folder, note their licence, and load nothing from other sites.

- The science is in its own file, with no drawing. Random worlds come from a seed.
- Words are in one list for each language. Nothing to read is inside a picture.
- Pick the nearest thing within a finger's width, so that touch targets are larger than the drawing.
- One animation loop, steps of at most 0.05 s, and none while the tab is hidden. Draw the canvas at the screen's own sharpness, at most 3.
- A canvas is silent to a screen reader. Label it, put results in real text with `aria-live`, and let the keys do what a finger can.
- Leave the ground clear under buttons and captions, or a needed piece will hide there.

## Pixel art

1. Make one picture with an image tool (`eon guide image`): "sprite sheet for a 16-bit video game, exactly four separate objects in one row, same scale, wide gaps, seen straight from the side, big chunky pixels, few flat colours, dark outlines, light from the upper left, completely flat pure green (#00FF00) background, no ground, no shadows, no text". For green things, such as trees, check the result: green objects can lose colour with the background.
2. Turn it into real pixels, which image tools do not draw. Objects 25 to 40 pixels tall read well:

```sh
eon media sprites sheet.png --out sprites.png --height 34 --colours 24 --count 4
eon media cutout robot.png --out robot.webp --width 600
```

3. Look at `sprites.large.png`. `sprites.json` has the sizes.
4. Draw on a small canvas and enlarge it by a whole number, with `image-rendering: pixelated`. Keep text sharp and normal. Draw fire, water and light in code, so that they move.

`cutout` clears a green background without making pixels.

## 3D

`stage3d.js` sets up light, camera, turning by finger and quality on phones. Copy `three.module.js` and `three.core.js` from the `build` folder of the `three` package beside it. Its first lines show how to load them. To make a model: `eon guide model-script`, or `eon guide model` for a real thing seen in a video or photos.

The visitor must move or change something in space, because a model that only spins is a picture. Start at the best angle, limit the camera, and snap loose parts into place. Use soft shadows, one warm and one cool light, and real materials. Stay under 150,000 triangles on a phone. Show a still picture and a line of text where 3D is missing.

## Sound and music

- `eon guide sound` for effects. Every action has one. Vary the pitch of repeated sounds by 10 to 20%.
- Let people hear the result: the pitch rises with the number, the roar grows with the fire. Make such sounds in code.
- `eon guide music` for one light loop, quiet under speech.
- Start after the first touch. The mute button is always in sight and remembered. Every sound has a visible twin.
- Keep a small sound made in code as a stand-in while files load.

## Voice

- One character, such as a ranger or a glassblower, says a line of 5 to 15 words at a turning point. Dry humour beats cheering. The same words are on screen, and a new line stops the old one.
- **Recorded lines only**, made with `eon guide speech`. Never use the device's own voice, not even as a stand-in.
- Every language has its words on screen. Voice follows where `eon media models ntense/speech` lists the language. For the others, hide the listen button and tell the user.

## Film

- 3 to 8 s for the hook, for "this is real", or as a reward, never for what the visitor steers. `eon guide video`.
- It starts muted, and one touch cuts to the lab on the same action: the film's lightning becomes theirs.
- The lab works without it. Keep it under 25 MB, and say in the "about" text that it is made by AI.

```sh
eon media flash media/opening.mp4
```
