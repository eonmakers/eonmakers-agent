# A 3D model from a script

A short script builds the model in Godot or Blender, on the user's own computer. The result is one `.glb` file for the three.js page. **Games and labs are always three.js.** Godot and Blender only make models here: never make a Godot project, a Godot game or a Blender film.

## 1. Choose

| The model | Use |
|---|---|
| Boxes, cylinders, plates and tubes, or a real thing in a video or photos | No script and nothing to install: `eon guide model` |
| Holes, many repeated pieces, simple machines and buildings | **Godot**: small (about 70 MB to download) and quick |
| Rounded edges, smooth curved bodies, letters, fine detail | **Blender**: about 350 MB to download, 1 GB on disk |

If the user has not said which, ask once: "Godot is small and quick. Blender is larger and gives more detail. Which one?" If they have no wish, take Godot.

```sh
eon setup
eon setup godot
eon setup blender
```

The first lists what is here. The others install one program for this user, without a password, and do nothing if it is already here. Install only the one that was chosen. If Blender is not made for this computer, use Godot.

## 2. Plan before you write

Look in the library first. The model may be there: `eon guide library`.

Write down, in metres:

- The size of the whole. Look up the real size, do not guess it.
- 5 to 15 parts, each with a name, a size and the place of its middle.
- The parts that will move in the game, such as `wheel-left` or `door`. Each needs its own name, and its turning point in the right place.

The model stands on the ground, at height 0, and its middle is over the origin.

## 3. Write, run, look

Copy the script from `eon guide model-godot` or `eon guide model-blender`. Change only the part under `the model`. Then:

```sh
eon model run lamp.gd --out lamp.glb --picture lamp.jpg
```

Use `lamp.py` for Blender. Look at the picture: it shows four sides. Compare it with your plan.

- **An error** names the line of your script. Correct that line and run it again.
- **"inside out"** names parts whose faces look inwards. List the corners of those faces the other way round.
- **The size is wrong:** compare the printed width, height and depth with your plan.
- **A part is missing:** it may be inside another. Two faces in the same place flicker: move one by 0.01.

Correct the largest fault first. **Two or three rounds are enough.** Make big shapes right before adding small ones.

## 4. Keep it light

A thing the player looks at closely: up to 20,000 triangles. A thing in the distance: under 2,000. Round shapes need 24 to 32 steps, small ones 8 to 12. Trees, seats and people that repeat are made once and repeated in three.js.

## 5. Use it in the page

```js
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
const { scene: lamp } = await new GLTFLoader().loadAsync("./lamp.glb");
scene.add(lamp);
const door = lamp.getObjectByName("door");   // move it in the game loop
```

Lights, shadows, movement and labels belong in the page, not in the model.

To see what any `.glb` file holds, also one from elsewhere:

```sh
eon model look lamp.glb --picture lamp.jpg
```
