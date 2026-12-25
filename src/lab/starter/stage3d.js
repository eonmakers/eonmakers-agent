// A ready three.js stage for the kit: light with soft shadows, a limited turning camera, picking, resizing,
// quality that suits the device, and drawing only when something changed. Load it as a module:
//   <script type="importmap">{"imports":{"three":"./three.module.js"}}</script>
//   <script type="module"> import { stage3d } from './stage3d.js'; const s = stage3d(lab, { ... }); </script>
import * as THREE from 'three';

/**
 * @param lab    what Lab() returned
 * @param look   [x, y, z] the point the camera turns around
 * @param start  { turn, tilt, distance } in radians and metres
 * @param limit  { tilt: [low, high], distance: [near, far] }
 */
export function stage3d(lab, { look = [0, 0, 0], start = {}, limit = {}, sky = 0xbfd9ee, ground = 0x8a7a5c } = {}) {
  const canvas = lab.el('canvas');
  canvas.style.imageRendering = 'auto';
  canvas.setAttribute('role', 'img');
  canvas.setAttribute('aria-label', lab.t('title'));
  let renderer;
  try {
    renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  } catch {
    lab.say('noWebgl', {}, { voice: false }); // give the visitor a still picture here
    return null;
  }
  lab.stage.append(canvas);
  const phone = matchMedia('(pointer: coarse)').matches;
  renderer.setPixelRatio(Math.min(devicePixelRatio, phone ? 1.5 : 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;

  const scene = new THREE.Scene();
  scene.background = new THREE.Color(sky);
  // Something for metal and glass to reflect. Without it they turn black.
  const around = new THREE.Scene(), sheet = (colour, x, y, z, w, h) => {
    const m = new THREE.Mesh(new THREE.PlaneGeometry(w, h), new THREE.MeshBasicMaterial({ color: new THREE.Color(colour).multiplyScalar(x === 4 ? 6 : 1), side: THREE.DoubleSide }));
    m.position.set(x, y, z);
    m.lookAt(0, 0, 0);
    around.add(m);
  };
  around.background = new THREE.Color(sky);
  sheet(ground, 0, -4, 0.01, 30, 30);
  sheet(0xfff0d8, 4, 5, 4, 4, 4);
  sheet(0xffffff, -6, 3, 2, 2, 6);
  const maker = new THREE.PMREMGenerator(renderer);
  scene.environment = maker.fromScene(around, 0.03).texture;
  scene.environmentIntensity = 0.7;
  maker.dispose();
  const sun = new THREE.DirectionalLight(0xffe2b8, 3.2);
  sun.castShadow = true;
  sun.shadow.mapSize.setScalar(phone ? 1024 : 2048);
  sun.shadow.normalBias = 0.02;
  scene.add(sun, sun.target, new THREE.HemisphereLight(sky, ground, 0.8));

  const camera = new THREE.PerspectiveCamera(40, 1, 0.05, 500), centre = new THREE.Vector3(...look);
  const tilt = limit.tilt ?? [0.05, 1.4], far = limit.distance ?? [2, 30];
  const view = { turn: 0.6, tilt: 0.5, distance: 8, ...start };
  const aim = { ...view };
  const draws = [];
  let back = 1, dirty = true, fingers = new Map(), spread = 0, held = null;

  const ray = new THREE.Raycaster(), spot = new THREE.Vector2();
  /** The first object under a pointer event, from the list given. */
  function pick(e, list) {
    const r = canvas.getBoundingClientRect();
    ray.setFromCamera(spot.set(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2), camera);
    return ray.intersectObjects(list, true)[0] ?? null;
  }
  /** Where a pointer event meets a flat plane: use it to drag things along the ground. */
  function onPlane(e, normal = [0, 1, 0], height = 0) {
    pick(e, []);
    return ray.ray.intersectPlane(new THREE.Plane(new THREE.Vector3(...normal), -height), new THREE.Vector3());
  }
  const zoom = (k) => { aim.distance = THREE.MathUtils.clamp(aim.distance * k, ...far); dirty = true; };
  const api = {
    THREE, scene, camera, sun, renderer, canvas, pick, onPlane, aim,
    /** Set these: grab(event) returns true to take the pointer from the camera; then move(event) and drop(event). */
    grab: null, move: null, drop: null,
    /** Run every frame with (dt, now). Return true when something moved. */
    each: (fn) => draws.push(fn),
    redraw: () => (dirty = true),
  };
  canvas.addEventListener('pointerdown', (e) => {
    lab.unlock();
    canvas.setPointerCapture(e.pointerId);
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    if (fingers.size === 1) held = api.grab?.(e) ? 'thing' : 'camera';
    dirty = true;
  });
  canvas.addEventListener('pointermove', (e) => {
    const was = fingers.get(e.pointerId);
    if (!was) return;
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    dirty = true;
    if (held === 'thing') return api.move?.(e);
    if (fingers.size === 2) {
      const [a, b] = [...fingers.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]);
      if (spread) zoom(spread / d);
      spread = d;
      return;
    }
    aim.turn -= (e.clientX - was[0]) * 0.008;
    aim.tilt = THREE.MathUtils.clamp(aim.tilt + (e.clientY - was[1]) * 0.006, ...tilt);
  });
  const up = (e) => { if (fingers.delete(e.pointerId) && held === 'thing') api.drop?.(e); if (!fingers.size) held = null; spread = 0; dirty = true; };
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);
  canvas.addEventListener('wheel', (e) => { e.preventDefault(); zoom(Math.exp(e.deltaY * 0.001)); }, { passive: false });

  new ResizeObserver(() => {
    const w = lab.stage.clientWidth, h = lab.stage.clientHeight;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    camera.fov = w < h ? 55 : 40;
    back = w < h ? Math.min(1.8, (0.9 * h) / w) : 1; // an upright phone steps back, so the sides stay in view
    camera.updateProjectionMatrix();
    dirty = true;
  }).observe(lab.stage);

  lab.run((dt, now) => {
    for (const fn of draws) if (fn(dt, now)) dirty = true;
    for (const k of ['turn', 'tilt', 'distance']) {
      const gap = aim[k] - view[k];
      if (Math.abs(gap) > 0.0005) { view[k] += gap * (lab.calm ? 1 : Math.min(1, dt * 12)); dirty = true; }
    }
    if (!dirty) return;
    dirty = false;
    const away = view.distance * back, flat = Math.cos(view.tilt) * away;
    camera.position.set(centre.x + Math.sin(view.turn) * flat, centre.y + Math.sin(view.tilt) * away, centre.z + Math.cos(view.turn) * flat);
    camera.lookAt(centre);
    renderer.render(scene, camera);
  });
  return api;
}
