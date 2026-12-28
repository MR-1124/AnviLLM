//! The whole text of every license, as one file that opens in the user's own text editor. It is
//! part of the program, so it is there without internet and can't get lost when the program is
//! passed on.

use std::path::PathBuf;
use std::{fs, io, process};

use super::maker;

/// Made by `tools/make_licenses.py`.
#[cfg(windows)]
const LIBRARIES: &str = include_str!("../../data/library-licenses.txt");
#[cfg(not(windows))]
const LIBRARIES: &str = include_str!("../../data/library-licenses-linux.txt");

const FONTS: [(&str, &str); 4] = [
    ("Inter", include_str!("../../fonts/OFL-inter.txt")),
    ("Geist", include_str!("../../fonts/OFL-geist.txt")),
    ("Source Serif 4", include_str!("../../fonts/OFL-sourceserif4.txt")),
    ("JetBrains Mono", include_str!("../../fonts/OFL-jetbrainsmono.txt")),
];

const THREE: &str = include_str!("../../data/three/LICENSE");

const GLYPH_NAMES: &str = include_str!("../../data/glyph-names-LICENSE.txt");

const BRAIN: &str = "\"Brain Model\" by Nevit Dilmen, NIH 3D entry 3DPX-002739, https://3d.nih.gov/entries/3DPX-002739
Creative Commons Attribution 4.0 International, https://creativecommons.org/licenses/by/4.0/legalcode
Changed: reduced to dots and lines, and the start of the spinal cord is drawn by hand.";

/// One library in each line, up to the first empty one.
pub fn library_count() -> usize {
    LIBRARIES.lines().take_while(|line| !line.is_empty()).count()
}

pub fn text() -> String {
    let mut text = format!("AnviLLM {} by {}\n", env!("CARGO_PKG_VERSION"), maker::NAME);
    text += "\n";
    text += include_str!("../../LICENSE");
    text += "\nThe components of AnviLLM and their licenses.\n";
    let mut add = |name: &str, license: &str| {
        text += &format!("\n\n{line}\n{name}\n{line}\n\n{}\n", license.trim(), line = "#".repeat(80));
    };
    #[cfg(feature = "strata")]
    {
        add("Uses RustingStrata by Vasyl Trefilov.", include_str!("../../engine-strata/vendor/rusting_strata/LICENSE.md"));
        add("What AnviLLM changed in it", include_str!("../../engine-strata/CHANGES-TO-RUSTINGSTRATA.md"));
        // Said in `src/hip/compat.h` there. Its license is the usual MIT text.
        add("In RustingStrata: parts of Strata, Copyright (c) 2025 Niko1221, MIT License", MIT);
        // Said in `src/cpu_moe.rs` and `src/quant/mod.rs` there.
        add("In RustingStrata: parts of llama.cpp, Copyright (c) 2023-2026 The ggml authors, MIT License", MIT);
        add("In RustingStrata: KaTeX, Copyright (c) 2013-2020 Khan Academy and other contributors, MIT License", MIT);
    }
    #[cfg(feature = "strata")]
    add("NVIDIA CUDA", "NVIDIA's own files, under its CUDA Toolkit End User License Agreement:\nhttps://docs.nvidia.com/cuda/eula/index.html");
    add("The Rust standard library, Copyright (c) The Rust Project Contributors, MIT License", MIT);
    add("The brain", BRAIN);
    add("three.js, for checking pages without internet, Copyright (c) three.js authors, MIT License", THREE);
    add("Adobe Glyph List, reduced, for reading PDF files", GLYPH_NAMES);
    for (name, license) in FONTS {
        add(&format!("Font: {name}, reduced and renamed"), license);
    }
    add("Rust libraries", LIBRARIES);
    text
}

/// Write the text for the editor and open it.
pub fn open() -> io::Result<()> {
    let file = write()?;
    let program = if cfg!(windows) { "explorer" } else { "xdg-open" };
    process::Command::new(program).arg(file).spawn().map(|_| ())
}

fn write() -> io::Result<PathBuf> {
    let file = std::env::temp_dir().join("AnviLLM licenses.txt");
    fs::write(&file, text())?;
    Ok(file)
}

const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.";
