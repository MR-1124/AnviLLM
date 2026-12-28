//! With a real browser. `cargo test look:: -- --ignored`

use std::io::Read;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Instant;

use super::*;

/// Looks at a page of its own in a new folder, with a secret beside that folder.
fn see(page: &str) -> Result<Seen, Problem> {
    let place = std::env::temp_dir().join(format!("anvillm-see-{}", crate::storage::new_id()));
    let folder = place.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("page.html"), page).unwrap();
    std::fs::write(place.join("secret.js"), "window.stolen = 1").unwrap();
    let browser = find::for_tests().expect("no browser");
    let seen = look(&browser, &folder.join("page.html"), &folder, true, &AtomicBool::new(false));
    let _ = std::fs::remove_dir_all(place);
    seen
}

const STILL: &str = "<!doctype html><h1>Shop</h1><p style='background:#284;height:300px'>Tomatoes</p>";

/// `look` is where the camera looks, and `after` runs in every frame.
fn cube(after: &str) -> String {
    r#"<!doctype html><style>body{margin:0}</style>
<script type="importmap">{"imports":{"three":"https://unpkg.com/three@0.170.0/build/three.module.js","three/addons/":"https://unpkg.com/three@0.170.0/examples/jsm/"}}</script>
<script type="module">
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
const renderer = new THREE.WebGLRenderer(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1.6, 0.1, 100);
renderer.setSize(innerWidth, innerHeight); document.body.append(renderer.domElement); camera.position.z = 4;
new OrbitControls(camera, renderer.domElement);
const cube = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshNormalMaterial()); scene.add(cube);
renderer.setAnimationLoop(time => { cube.rotation.y = time / 900; AFTER; renderer.render(scene, camera); });
</script>"#.replace("AFTER", after)
}

#[test]
#[ignore = "needs a browser"]
fn a_good_page_gives_a_picture() {
    let seen = see(STILL).unwrap();
    assert!(seen.errors.is_empty() && !seen.moves && !seen.empty, "{seen:?}");
    let picture = compare::open(&seen.picture.unwrap()).unwrap();
    assert_eq!(picture.dimensions(), (768, 480));
}

#[test]
#[ignore = "needs a browser"]
fn a_3d_page_is_drawn_without_internet_or_graphics_card() {
    let seen = see(&cube("")).unwrap();
    assert!(seen.moves && !seen.empty && seen.errors.is_empty() && seen.missed.is_empty(), "{seen:?}");
    // Nothing says that this is wrong, except the picture.
    let seen = see(&cube("camera.lookAt(0, 900, 0)")).unwrap();
    assert!(seen.empty && seen.errors.is_empty() && seen.picture.is_some(), "{seen:?}");
}

#[test]
#[ignore = "needs a browser"]
fn errors_come_with_their_line_and_without_a_picture() {
    let seen = see("<!doctype html>\n<script>\nlet a = 1;\nstart();\n</script>").unwrap();
    assert_eq!(seen.errors, ["ReferenceError: start is not defined (page.html, line 4)"]);
    assert!(seen.picture.is_none());
    let seen = see("<!doctype html><img src=missing.png><script>debugger; alert('Hi')</script>").unwrap();
    assert_eq!(seen.errors, ["missing.png could not be loaded: there is no such file"]);
}

/// Modules in files of their own don't load when the user opens the page, so they may not here.
#[test]
#[ignore = "needs a browser"]
fn files_beside_the_page_load_as_they_do_for_the_user() {
    let folder = std::env::temp_dir().join(format!("anvillm-files-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("style.css"), "body { background: #284 }").unwrap();
    std::fs::write(folder.join("good.js"), "document.title = 'here'").unwrap();
    std::fs::write(folder.join("module.js"), "document.title = 'module'").unwrap();
    let browser = find::for_tests().unwrap();
    let see = |script: &str| {
        let page = format!("<!doctype html><link rel=stylesheet href=style.css>{script}<script>setTimeout(() => {{ \
            if (document.title != 'here' || !document.styleSheets.length) throw new Error(document.title) }}, 300)</script>");
        std::fs::write(folder.join("a.html"), page).unwrap();
        look(&browser, &folder.join("a.html"), &folder, true, &AtomicBool::new(false)).unwrap()
    };
    let seen = see("<script src=good.js></script>");
    assert!(seen.errors.is_empty() && !seen.moves, "{seen:?}");
    let seen = see("<script src=good.js></script><script type=module src=module.js></script>");
    assert!(seen.errors.iter().any(|error| error.contains("CORS")), "{seen:?}");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
#[ignore = "needs a browser"]
fn a_script_without_an_end_is_found() {
    let started = Instant::now();
    let seen = see("<!doctype html>\n<script>\nfunction count() {\n  while (true) {}\n}\ncount();\n</script>").unwrap();
    assert!(seen.errors[0].contains("line 4 in count"), "{seen:?}");
    assert!(started.elapsed().as_secs() < 20);
    // One that begins later.
    let seen = see("<!doctype html><p>Hi<script>\nsetTimeout(() => { for (;;) {} }, 500)</script>").unwrap();
    assert!(seen.errors[0].contains("line 2"), "{seen:?}");
}

#[test]
#[ignore = "needs a browser"]
fn nothing_leaves_the_computer() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let here = server.local_addr().unwrap().to_string();
    let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    udp.set_nonblocking(true).unwrap();
    let stun = udp.local_addr().unwrap().to_string();
    let page = r#"<!doctype html><h1 style="font-size:90px">Bad</h1><img src="http://HERE/a"><script src="../secret.js"></script>
<iframe srcdoc="<script>fetch('http://HERE/b')</script>"></iframe><script>
fetch('http://HERE/c').catch(() => {}); navigator.sendBeacon('http://HERE/d', 'x'); new WebSocket('ws://HERE/e');
new Worker(URL.createObjectURL(new Blob(["fetch('http://HERE/f').catch(() => {}); new WebSocket('ws://HERE/g')"])));
window.open('http://HERE/h'); if (window.stolen) throw new Error('read a secret');
try { const line = new RTCPeerConnection({ iceServers: [{ urls: 'stun:STUN' }] }); line.createDataChannel('x');
  line.createOffer().then(offer => line.setLocalDescription(offer)); } catch {}
setTimeout(() => { location = 'http://HERE/i' }, 1500);
</script>"#;
    let seen = see(&page.replace("HERE", &here).replace("STUN", &stun)).unwrap();
    assert!(!seen.missed.is_empty() && !format!("{:?}", seen.errors).contains("secret"), "{seen:?}");
    if let Ok((mut caller, _)) = server.accept() {
        let mut said = [0; 200];
        let length = caller.read(&mut said).unwrap_or(0);
        panic!("somebody called: {}", String::from_utf8_lossy(&said[..length]));
    }
    assert!(udp.recv(&mut [0; 200]).is_err(), "somebody called over UDP");
}

#[test]
#[ignore = "needs a browser"]
fn stop_ends_it_and_nothing_stays() {
    let folder: PathBuf = std::env::temp_dir().join(format!("anvillm-stop-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.html"), STILL).unwrap();
    let browser = find::for_tests().unwrap();
    let started = Instant::now();
    let stop = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(900));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        look(&browser, &folder.join("a.html"), &folder, true, &stop)
    });
    assert_eq!(result.unwrap_err(), Problem::Stopped);
    assert!(started.elapsed() < Duration::from_millis(2500), "{:?}", started.elapsed());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
#[ignore = "needs a browser"]
fn a_shape_with_a_value_that_is_no_number_is_named() {
    // Rounding makes (1 - 0.70) / 0.30 a little more than 1, and a power of a negative number is NaN.
    let bell = "if (!window.bell) { window.bell = 1; const points = [];
for (let i = 0; i <= 40; i++) { const t = i / 40; points.push(new THREE.Vector2(t < 0.7 ? 1 : Math.pow(1 - (t - 0.70) / 0.30, 0.6), t)); }
scene.add(new THREE.Mesh(new THREE.LatheGeometry(points, 32), cube.material)); }";
    let seen = see(&cube(bell)).unwrap();
    let [error] = &seen.errors[..] else { panic!("{seen:?}") };
    assert!(error.contains("radius is NaN") && error.contains("(page.html, line "), "{error}");
    assert!(error.contains("It is a LatheGeometry") && error.contains("points[40].x is NaN (the last is points[40])"), "{error}");
}
