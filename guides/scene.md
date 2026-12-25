# A 3D shot in a film

The page draws it with three.js, on the user's own computer. It costs nothing, and a change takes seconds. **Do not make films in Blender or Godot.** They only make the models: `eon guide model-script`.

## Files

Beside the page, make a folder `three` from the npm package `three` (`npm pack three`, or a copy that is here):

| In the package | In `three/` |
|---|---|
| `build/three.module.js`, `build/three.core.js` | the same names |
| `examples/jsm/loaders/GLTFLoader.js` | `loaders/GLTFLoader.js` |
| `examples/jsm/utils/BufferGeometryUtils.js`, `SkeletonUtils.js` | `utils/`, the same names |

Everything the page uses is inside the page's own folder.

## A page that works

It turns around a model while its door opens. Start from this.

```html
<!doctype html><meta charset="utf-8">
<style>html,body{margin:0;height:100%;background:#cfe0ea}canvas{display:block;width:100vw;height:100vh}</style>
<script type="importmap">{"imports":{"three":"./three/three.module.js","three/addons/":"./three/"}}</script>
<canvas id="c"></canvas>
<script type="module">
import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
const canvas = document.getElementById("c");
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, preserveDrawingBuffer: true });
renderer.setSize(innerWidth, innerHeight, false);
renderer.shadowMap.enabled = true;
const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(35, innerWidth / innerHeight, 0.1, 200);
scene.background = new THREE.Color("#cfe0ea");
const sun = new THREE.DirectionalLight("#ffe8c8", 3);
sun.position.set(4, 7, 5); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048);
scene.add(sun, new THREE.HemisphereLight("#dfeeff", "#8a7a5c", 1.2));
const ground = new THREE.Mesh(new THREE.PlaneGeometry(60, 60), new THREE.MeshStandardMaterial({ color: "#9aa86f" }));
ground.rotation.x = -Math.PI / 2; ground.receiveShadow = true; scene.add(ground);
let door;
const loaded = new GLTFLoader().loadAsync("./house.glb").then(({ scene: house }) => {
  house.traverse(o => { o.castShadow = o.receiveShadow = true; });
  scene.add(house); door = house.getObjectByName("door");
});
window.sceneReady = loaded;
const ease = (t, a, b) => { const k = Math.min(1, Math.max(0, (t - a) / (b - a))); return k * k * (3 - 2 * k); };
window.renderFrame = async t => {
  await loaded;
  const turn = -0.6 + 1.0 * ease(t, 0, 3);
  camera.position.set(8 * Math.sin(turn), 3, 8 * Math.cos(turn)); camera.lookAt(0, 1.2, 0);
  door.rotation.y = -1.6 * ease(t, 1, 2);
  renderer.render(scene, camera);
};
</script>
```

```sh
eon motion page shot.html --at 2.5 --width 1920 --height 1080 --out look.png
eon motion page shot.html --seconds 5 --width 1920 --height 1080 --out shot.mp4
```

In a film with a voice, the same code goes in its `scene.html`: `eon guide motion-page`. Take the times from `MOTION_TIME`, not from numbers.

## Order of work

Look for finished models first: `eon guide library`.

1. Pictures first, one for each important moment, with `--at`. Look at them, and fix the scene until they are right.
2. Then the clip. Look at its movement with `eon media frames`.

## What reads well

- One idea in each shot, one thing moving at a time. The camera is slow, and eases in and out.
- Everything depends only on `t`. Never use a clock or `requestAnimationFrame`.
- Things fade, slide out or shrink. Nothing vanishes between two frames.
- Labels are HTML over the picture, not in the 3D scene: they stay sharp. Use 36 px or more.
- Keep the lowest 12% of the picture free for captions.
- Say so on screen when sizes or distances are not to scale.
- If it is slow, use fewer triangles and one light with shadows. Glass (`transmission`) is the slowest.
