//! three.js from this program, for pages that load it from the internet. Without it nearly every
//! 3D page would look broken in a browser that has no network.
//!
//! Newer pages load modules, and older ones load a script that makes `THREE`. three.js stopped
//! making the second kind, so there are two versions, both under the MIT License.

/// Where pages usually get it from.
const HOSTS: [&str; 5] = ["cdn.jsdelivr.net", "unpkg.com", "cdnjs.cloudflare.com", "threejs.org", "www.threejs.org"];
/// Since this version lights are calculated in another way, so older pages look darker or brighter.
const OTHER_LIGHT: u32 = 155;

macro_rules! files {
    ($folder:literal: $($name:literal)*) => {
        &[$(($name, include_bytes!(concat!("../../../data/three/", $folder, "/", $name)))),*]
    };
}

type Files = &'static [(&'static str, &'static [u8])];

/// Version 0.188.
const MODULES: Files = files!("new":
    "build/three.module.js" "build/three.core.js"
    "examples/jsm/controls/FlyControls.js" "examples/jsm/controls/OrbitControls.js"
    "examples/jsm/controls/PointerLockControls.js" "examples/jsm/controls/TrackballControls.js"
    "examples/jsm/geometries/RoundedBoxGeometry.js" "examples/jsm/objects/Sky.js"
    "examples/jsm/postprocessing/EffectComposer.js" "examples/jsm/postprocessing/MaskPass.js"
    "examples/jsm/postprocessing/OutputPass.js" "examples/jsm/postprocessing/Pass.js"
    "examples/jsm/postprocessing/RenderPass.js" "examples/jsm/postprocessing/ShaderPass.js"
    "examples/jsm/postprocessing/UnrealBloomPass.js" "examples/jsm/renderers/CSS2DRenderer.js"
    "examples/jsm/shaders/CopyShader.js" "examples/jsm/shaders/LuminosityHighPassShader.js"
    "examples/jsm/shaders/OutputShader.js");

/// Version 0.128.
const SCRIPTS: Files = files!("old":
    "build/three.min.js"
    "examples/js/controls/FlyControls.js" "examples/js/controls/OrbitControls.js"
    "examples/js/controls/PointerLockControls.js" "examples/js/controls/TrackballControls.js"
    "examples/js/objects/Sky.js"
    "examples/js/postprocessing/EffectComposer.js" "examples/js/postprocessing/MaskPass.js"
    "examples/js/postprocessing/RenderPass.js" "examples/js/postprocessing/ShaderPass.js"
    "examples/js/postprocessing/UnrealBloomPass.js" "examples/js/renderers/CSS2DRenderer.js"
    "examples/js/shaders/CopyShader.js" "examples/js/shaders/LuminosityHighPassShader.js");

pub struct Given {
    pub text: &'static [u8],
    /// The page was written for a version with other light.
    pub other_light: bool,
}

/// The file that this address stands for, if it is a part of three.js that is here.
pub fn find(address: &str) -> Option<Given> {
    let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
    let path = path.split(['?', '#']).next()?;
    if !HOSTS.contains(&host) || !(path.contains("three") || host.ends_with("threejs.org")) {
        return None;
    }
    let file = path.rsplit('/').next()?;
    let (files, name) = match (path.split_once("/examples/"), file) {
        (Some((_, rest)), _) if rest.starts_with("jsm/") => (MODULES, format!("examples/{rest}")),
        (Some((_, rest)), _) => (SCRIPTS, format!("examples/{rest}")),
        (None, "three.module.js" | "three.module.min.js") => (MODULES, "build/three.module.js".to_owned()),
        (None, "three.core.js" | "three.core.min.js") => (MODULES, "build/three.core.js".to_owned()),
        (None, "three.js" | "three.min.js") => (SCRIPTS, "build/three.min.js".to_owned()),
        _ => return None,
    };
    let (_, text) = files.iter().find(|(known, _)| *known == name)?;
    let version = version(path);
    let other_light = match files.len() == MODULES.len() {
        true => version.is_some_and(|version| version < OTHER_LIGHT),
        false => version.is_some_and(|version| version >= OTHER_LIGHT),
    };
    Some(Given { text, other_light })
}

/// 128 for `three@0.128.0`, `three.js/r128` and `three.js/0.128.0`.
fn version(path: &str) -> Option<u32> {
    let after = ["three@", "three.js@", "three.js/"].iter().find_map(|name| path.split_once(name))?.1;
    let after = after.strip_prefix("0.").or(after.strip_prefix('r')).unwrap_or(after);
    after.split(|letter: char| !letter.is_ascii_digit()).next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_pages_ask_for() {
        for (address, other_light) in [
            ("https://cdn.jsdelivr.net/npm/three@0.170.0/build/three.module.js", false),
            ("https://unpkg.com/three@0.150.1/build/three.module.min.js", true),
            ("https://unpkg.com/three/build/three.core.js", false),
            ("https://cdn.jsdelivr.net/npm/three@0.170.0/examples/jsm/controls/OrbitControls.js", false),
            ("https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js", false),
            ("https://cdnjs.cloudflare.com/ajax/libs/three.js/0.160.0/three.min.js", true),
            ("https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/controls/OrbitControls.js?a=1", false),
            ("https://threejs.org/build/three.min.js", false),
        ] {
            assert_eq!(find(address).expect(address).other_light, other_light, "{address}");
        }
    }

    #[test]
    fn everything_else_is_not_here() {
        for address in [
            "https://evil.example/three@0.170.0/build/three.module.js",
            "http://unpkg.com/three/build/three.min.js",
            "https://unpkg.com/react/umd/react.js",
            "https://unpkg.com/three@0.170.0/examples/jsm/../../../secret.js",
            "https://unpkg.com/three@0.170.0/examples/jsm/loaders/GLTFLoader.js",
            "https://unpkg.com/three",
        ] {
            assert!(find(address).is_none(), "{address}");
        }
    }
}
