# The page of an explainer video

`scene.html` draws the whole video. Anything that moves in a browser works: CSS, SVG, canvas, WebGL, GSAP, Lottie. Start from the example that `eon motion new` writes, keep how it follows the time, and replace its look, its kit and its `SCENES`.

## Design before code

- **Draw a metaphor.** Ask what the subject is like, and draw that: version control as save points in a game, a pipeline as a factory line. Boxes joined by thin lines are the most common way to look cheap.
- **Follow one example** from the first scene to the last, such as Sam's web page, and change it on screen.
- **Keep one object that grows** through every scene: a track, a map, a counter.
- **Fill the frame.** The main thing takes about 40% of it. Show code, screens and pages at a size people can read.
- **Choose exact values** and keep them: 3 to 6 colours, two or three fonts, one way things enter, one move between scenes.
- **Give it a craft rule**, such as a strict grid, two-colour print, or lines that draw before they fill.
- **Something changes every 4 s** or sooner.
- **The last scene holds its point** at full strength to the last frame.

Avoid white cards with soft shadows, small grey labels, a title over an empty half, on-screen text that repeats the voice, and every scene laid out the same way.

## Time

- `MOTION.timeline` has the times of scenes and lines. `MOTION.plan` is the plan.
- `MOTION_TIME.phrase("idea-1", "load balancer")` is when those words are said. `MOTION_TIME.line(id)` and `MOTION_TIME.scene(id)` have `start` and `end`. Show each thing when it is named. Never write a time by hand.
- `window.renderFrame(seconds)` draws the picture at a time. It may be async, and depends on nothing but the time.
- Do not move things with `setTimeout` or `setInterval`.
- `window.sceneReady` is a promise for fonts, pictures and clips. Nothing loads after it.
- Clips: `MOTION_VIDEO.load(video, clip)` in `sceneReady`, then `await MOTION_VIDEO.seek(video, seconds)`. Never call `play()`. The example does this.

## Rules

- Text is 28 px or larger at 1080 lines, and 32 or more reads better. Keep clear of the lowest tenth, where captions go, and 5% from the sides.
- List several fonts, for each kind of computer: `"Avenir Next", "Segoe UI", Inter, "Noto Sans", sans-serif`. The stills tell you if this computer has none. Put a font file beside the page to be sure.
- Keep pictures and libraries beside the page, so that it works without a connection.
- Do not use `feTurbulence`, or a blur or `backdrop-filter` over the whole frame. They make each frame about ten times slower. Draw grain once on a small canvas and tile it.
- Draw icons and labels in code. For icons made as one picture, `eon media icons` cuts them apart.
- Do not invent logos, product claims or customers.

## Read your plan again before you build

Would the first 5 seconds hold a stranger? Does each scene change something on screen? Does every reveal have its words? Is any half of the frame empty for more than 3 s? Is every fact true? Fix those first. They cost nothing yet.
