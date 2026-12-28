# Glow and other effects on the whole picture

```js
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';

const composer = new EffectComposer(renderer);
composer.addPass(new RenderPass(scene, camera));
composer.addPass(new UnrealBloomPass(new THREE.Vector2(innerWidth, innerHeight), 0.5, 0.4, 0.85)); // strength, radius, threshold
composer.addPass(new OutputPass());
```

- `OutputPass` comes last. Without it the colors are too dark.
- Draw with `composer.render()` in place of `renderer.render(scene, camera)`, not both.
- On `resize` also call `composer.setSize(innerWidth, innerHeight)`.
- A high threshold keeps the glow on bright things only. If everything glows, raise it or lower the lights.
