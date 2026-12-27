//! The pages, and what has to be found on each.

use crate::page_check::look::{Problem, Seen};

pub struct Page {
    pub name: &'static str,
    pub text: &'static str,
    /// What is wrong with the result, if anything.
    pub check: fn(&Result<Seen, Problem>) -> Option<String>,
}

const SHOP: &str = "<!doctype html><meta charset=utf-8><style>body{font:16px system-ui;margin:0}header{background:#27443b;color:#fff;padding:24px 40px}</style><header><h1>Green Thumb Garden Shop</h1>Plants, pots and tools</header><p style='margin:40px'>Tomato 3.50, Lavender 4.90</p>";

const SOLAR: &str = r#"<!doctype html><style>body{margin:0;background:#000}</style>
<script type="importmap">{"imports":{"three":"https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js","three/addons/":"https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/"}}</script>
<script type="module">
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
const r = new THREE.WebGLRenderer({ antialias: true }), s = new THREE.Scene(), c = new THREE.PerspectiveCamera(50, innerWidth / innerHeight, 0.1, 2000);
r.setSize(innerWidth, innerHeight); document.body.append(r.domElement); c.position.set(0, 45, 90); new OrbitControls(c, r.domElement).update();
const ball = (size, material) => { const m = new THREE.Mesh(new THREE.SphereGeometry(size, 48, 48), material); s.add(m); return m; };
s.add(new THREE.PointLight(0xffffff, 4000), new THREE.AmbientLight(0xffffff, 0.15)); ball(6, new THREE.MeshBasicMaterial({ color: 0xffc04d }));
const all = [[14, 1.4, 0xe0b070], [22, 1.8, 0x4f8fe0], [30, 1.3, 0xd0603a], [40, 4, 0xd8b48a], [52, 3.4, 0xe6d3a0]].map(([far, size, color]) => [far, ball(size, new THREE.MeshStandardMaterial({ color }))]);
r.setAnimationLoop(time => { for (const [far, m] of all) { const a = time / 40 / far; m.position.set(Math.cos(a) * far, 0, Math.sin(a) * far); } r.render(s, c); });
</script>"#;

const OLD_THREE: &str = r#"<!doctype html><style>body{margin:0}</style><body><script src="https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js"></script><script>
const r = new THREE.WebGLRenderer(), s = new THREE.Scene(), c = new THREE.PerspectiveCamera(50, 1.6, 0.1, 100); r.setSize(innerWidth, innerHeight);
document.body.append(r.domElement); c.position.z = 4; const m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshNormalMaterial()); s.add(m);
(function draw() { requestAnimationFrame(draw); m.rotation.y += 0.03; r.render(s, c); })();
</script>"#;

/// It asks for 10 GB. The limit has to stop it, and the computer has to stay usable.
const GREEDY: &str = "<!doctype html><h1>Memory</h1><script>const all = []; const t = setInterval(() => { for (let i = 0; i < 20; i++) all.push(new Uint8Array(1e7).fill(7)); if (all.length > 1000) clearInterval(t); }, 30)</script>";

pub const WHO_DRAWS: &str = "<!doctype html><script>const g = document.createElement('canvas').getContext('webgl'); if (!g) throw new Error('no WebGL context'); const about = g.getExtension('WEBGL_debug_renderer_info'); console.error(g.getParameter(about ? about.UNMASKED_RENDERER_WEBGL : g.RENDERER))</script>";

fn picture(seen: &Result<Seen, Problem>, moves: bool) -> Option<String> {
    match seen {
        Ok(seen) if seen.no_3d => Some("3D is not possible here".to_owned()),
        Ok(seen) if seen.picture.is_none() => Some(format!("no picture {:?}", seen.missed)),
        Ok(seen) if seen.empty => Some("the picture is empty".to_owned()),
        Ok(seen) if seen.moves != moves => Some(format!("moves: {}", seen.moves)),
        Ok(_) => None,
        Err(_) => Some("no result".to_owned()),
    }
}

fn error(seen: &Result<Seen, Problem>, words: &str) -> Option<String> {
    let found = seen.as_ref().is_ok_and(|seen| seen.errors.iter().any(|error| error.contains(words)));
    (!found).then(|| format!("expected an error with \"{words}\""))
}

pub const ALL: [Page; 6] = [
    Page { name: "shop", text: SHOP, check: |seen| picture(seen, false) },
    Page { name: "solar-system", text: SOLAR, check: |seen| picture(seen, true) },
    Page { name: "old-three", text: OLD_THREE, check: |seen| picture(seen, true) },
    Page {
        name: "mistake",
        text: "<!doctype html>\n<script>\nstart();\n</script>",
        check: |seen| error(seen, "start is not defined (page.html, line 3)"),
    },
    Page {
        name: "hangs",
        text: "<!doctype html>\n<script>\nfunction count() {\n  while (true) {}\n}\ncount();\n</script>",
        check: |seen| error(seen, "line 4 in count"),
    },
    Page { name: "greedy", text: GREEDY, check: |_| None },
];
