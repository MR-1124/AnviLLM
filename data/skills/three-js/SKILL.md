---
name: three-js
description: Makes and repairs web pages with three.js, such as 3D scenes, models, games and visualizations. Use it when the user wants something in 3D in the browser, or when a three.js page shows an error, NaN or nothing.
license: MIT
---

# three.js pages

## The page

- One `.html` file with everything in it, unless the user wants more. Scripts and pictures beside it don't load
  when the page is opened by a double click.
- Load three.js as a module, with this import map and one fixed version:

```html
<script type="importmap">
{ "imports": {
  "three": "https://cdn.jsdelivr.net/npm/three@0.188.0/build/three.module.js",
  "three/addons/": "https://cdn.jsdelivr.net/npm/three@0.188.0/examples/jsm/"
} }
</script>
<script type="module">
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
</script>
```

- Tell the user in one sentence that the page needs internet for three.js. If the project already has its own copy, use that.
- Every add-on is an import of its own. `THREE.OrbitControls` and `three.min.js` belong to old versions: don't mix them in.
- Make textures in code, with a canvas. Load no models or pictures that the user has not given you.

## No NaN

One NaN makes a whole shape disappear. Rounding is the usual cause: `(1 - 0.7) / 0.3` is a little more than 1, so
`1 - that` is a little less than 0, and a root or a broken power of it is NaN.

```js
const clamp01 = v => Math.min(1, Math.max(0, v));
const power = (base, exponent) => Math.pow(Math.max(0, base), exponent);
const root = v => Math.sqrt(Math.max(0, v));
```

- Use `power` and `root` for everything calculated, and `clamp01` for a part of the way such as `(t - a) / (b - a)`.
- Clamp before `Math.acos` and `Math.asin` to -1 to 1, and before `Math.log` to more than 0.
- Never divide by a length or a count that can be 0. The vector (0, 0, 0) has no direction.
- `LatheGeometry`: every point is a `THREE.Vector2` with x of 0 or more. Check the first and the last point, where t is 0 and 1.
- Give functions all their values. A forgotten one is `undefined`, and calculating with it gives NaN.

Check the points before you make a shape from a formula, so that an error names the place:

```js
function checked(points, name) {
  points.forEach((p, i) => { if (!Number.isFinite(p.x) || !Number.isFinite(p.y)) throw new Error(`${name}: point ${i} is ${p.x}, ${p.y}`); });
  return points;
}
const bell = new THREE.LatheGeometry(checked(profile(), 'bell'), 48);
```

## Something must be seen

- `renderer.setSize(innerWidth, innerHeight)`, `setPixelRatio(Math.min(devicePixelRatio, 2))`, and on `resize` also `camera.aspect`
  and `camera.updateProjectionMatrix()`. `body { margin: 0; overflow: hidden }`.
- Point the camera at the middle of the scene. With `OrbitControls` set `controls.target`, and call `controls.update()` in each frame.
- Light it: a `HemisphereLight` of about 1 and a `DirectionalLight` of about 3. A `PointLight` gets weaker with the distance and often
  needs 50 or more.
- Shadows need `renderer.shadowMap.enabled`, `castShadow` on the light and the things, `receiveShadow` on the floor, and a shadow camera
  that is large enough. Against stripes use `shadow.normalBias = 0.02`.
- Two flat things at the same place flicker. Move one by 0.01.

## Motion

- `renderer.setAnimationLoop(draw)`. Move things by the time since the last frame, at most 0.1 s, not by a step per frame.
- Make shapes, materials and vectors once, not in the loop. For many equal things use `InstancedMesh`, and call `dispose()` on what goes for good.

## When it is broken

1. Read the error. For NaN, find which shape it is about, and calculate its first and last points by hand before you change anything.
2. Look at your last change first.
3. Repair the cause in one place. If the same error comes back, the repair was wrong: look elsewhere.
4. Say that it is repaired only when a check or the user has shown it.

For glow and other effects on the whole picture, read `references/post-processing.md`.
