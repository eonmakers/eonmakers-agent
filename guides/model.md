# A 3D model from a video or photos

You look at the real thing and describe it as simple shapes in a short file. The command measures the cameras, corrects your sizes, compares the result with the video, and writes the `.glb`. **Do not write 3D code, and do not look at frames one by one.** Two or three sheets are enough.

For your own design, or one with holes and rounded edges: `eon guide model-script`. This way suits buildings, furniture, vehicles, tools and machines. It does not suit faces, animals, cloth or plants. The thing itself must stay still while the camera moves. For photos, see the end.

## 1. Look, twice

```sh
eon media frames tower.mp4 --count 12 --width 320 --out look.jpg
eon media frames tower.mp4 --at 0.5,3,6.2 --grid --columns 1 --width 960 --out read.jpg
```

From the first sheet choose 3 to 5 sharp times from sides that differ as much as possible. The second shows only those, with lines at each tenth of the width and height.

## 2. Write what you see

`tower.json`: metres, Y up, the front towards +Z, the ground at Y 0.

```json
{
  "video": "tower.mp4",
  "points": { "base-l": [-2, 0, 2], "base-r": [2, 0, 2], "base-back": [2, 0, -2], "top-l": [-1.5, 8, 1.5], "top-r": [1.5, 8, 1.5], "tip": [0, 10, 0] },
  "known": ["base-l", "base-r"],
  "views": [
    { "at": 0.5, "marks": { "base-l": [40, 84], "base-r": [54, 89], "base-back": [59, 78], "top-l": [42, 28], "top-r": [53, 29], "tip": [50, 10] } },
    { "at": 3, "marks": { "base-l": [40, 77], "base-r": [47, 91], "base-back": [61, 83], "top-l": [41, 26], "top-r": [47, 30], "tip": [50, 8] } }
  ],
  "materials": { "stone": { "colour": "#b9ab94" }, "roof": { "colour": "#8a3b2e", "rough": 0.8 }, "glass": { "colour": "#9fc4d8", "solid": 0.4, "rough": 0.1 } },
  "parts": [
    { "id": "body", "shape": "box", "size": [4, 8, 4], "top": [0.75, 0.75], "at": [0, 4, 0], "material": "stone" },
    { "id": "window", "on": "body", "shape": "box", "size": [0.8, 1.4, 0.1], "at": [0, 0, 1.75], "repeat": { "count": 4, "around": "y" }, "material": "glass" },
    { "id": "roof", "shape": "cylinder", "radius": 2.3, "top": 0, "height": 2, "at": [0, 9, 0], "material": "roof" }
  ]
}
```

- **`points`** are corners you can recognise in several views. Guess where they are. Give each view 6 or more marks, at different heights and depths. Marks are read from the grid: across, then down.
- **`known`** are points whose place you are sure of, such as from a stated size. They set the scale. Two or more make everything else much surer.

| Shape | Its fields |
|---|---|
| `box` | `size` [x, y, z], `round`, `top` [x, z] (upper size as a share of the lower) |
| `cylinder` | `radius`, `height`, `top` (upper radius; 0 is a cone) |
| `ball` | `size` [x, y, z] |
| `capsule` | `radius`, `height` |
| `ring` | `radius`, `thick` |
| `turned` | `profile` [[radius, height], …], `smooth`: vases, wheels, domes |
| `plate` | `outline` [[x, y], …], `holes`, `depth` along Z, `smooth` |
| `tube` | `path` [[x, y, z], …], `radius`, `smooth`, `closed` |

`at` is the middle of the part, and `turn` its degrees around x, y and z. With `on`, both are inside that other part. `mirror` "x" adds the other side. `repeat` takes a `count` and a `step`, or `around` an axis. A wheel, a window or a leg is written once.

## 3. Measure, then correct

```sh
eon model measure tower.json
eon model check tower.json --out check.jpg
```

`measure` prints better points, and how sure each is. "Read again" names marks that do not fit: correct those first. Copy the sizes of the parts from the measured points.

`check` lays the model's edges over the video. Correct what is visibly off, largest first. Look again at only the view that shows it: `--view 2`. **Two or three rounds are enough.** Leave out details smaller than about 2% of the whole.

## 4. Build

```sh
eon model build tower.json --out tower.glb --picture sides.jpg
```

Look once at the picture for sides the video never showed. Tell the user which parts were seen, and which are guesses.

**Photos** instead of a video: leave `video` out, and give each view a `"picture": "front.jpg"` in place of `at`. **One photo**, or no clear points: give the view a `"turn"` and `"tilt"` in degrees by hand, and compare with `check`.
