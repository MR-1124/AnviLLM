//! What AnviLLM is made of, as the lines in About. The whole texts are in `licenses.rs`.

use super::licenses;
use crate::Credit;

fn credit(name: &str, about: &str, page: &str, license: &str, license_page: &str) -> Credit {
    Credit {
        name: name.into(),
        about: about.into(),
        page: page.into(),
        license: license.into(),
        license_page: license_page.into(),
    }
}

/// Only what is in this build.
pub fn list() -> Vec<Credit> {
    let mut list = Vec::new();
    if cfg!(feature = "strata") {
        // RustingStrata's license asks for exactly these words.
        list.push(credit(
            "RustingStrata",
            "Runs the model. Uses RustingStrata by Vasyl Trefilov.",
            "https://github.com/RustingStudio/RustingStrata",
            "RustingStrata License 1.0",
            "https://github.com/RustingStudio/RustingStrata/blob/main/LICENSE.md",
        ));
    }
    if cfg!(feature = "strata") {
        list.push(credit(
            "NVIDIA CUDA",
            "NVIDIA's own files, for running on the GPU.",
            "https://developer.nvidia.com/cuda-toolkit",
            "NVIDIA's license",
            "https://docs.nvidia.com/cuda/eula/index.html",
        ));
    }
    list.push(credit(
        "Brain Model",
        "The brain, by Nevit Dilmen. NIH 3D, 3DPX-002739. Reduced to dots and lines, with the start of the spinal cord drawn by hand.",
        "https://3d.nih.gov/entries/3DPX-002739",
        "CC BY 4.0",
        "https://creativecommons.org/licenses/by/4.0/",
    ));
    list.push(credit(
        "three.js",
        "3D for web pages, used when pages are checked without internet.",
        "https://threejs.org",
        "MIT License",
        "https://github.com/mrdoob/three.js/blob/dev/LICENSE",
    ));
    list.push(credit(
        "Adobe Glyph List",
        "Character names, for reading PDF files. Reduced.",
        "https://github.com/adobe-type-tools/agl-aglfn",
        "BSD 3-Clause License",
        "https://github.com/adobe-type-tools/agl-aglfn/blob/master/LICENSE.md",
    ));
    list.push(credit(
        "Fonts",
        "Inter, Geist, Source Serif 4 and JetBrains Mono, reduced and renamed.",
        "",
        "SIL Open Font License 1.1",
        "https://openfontlicense.org",
    ));
    list.push(credit(
        &format!("{} Rust libraries", licenses::library_count()),
        "Small components by many people, each with its own license.",
        "",
        "",
        "",
    ));
    list
}
