# Runs cargo for the window with RustingStrata as the engine, on Windows with MSVC.
# It needs Rust 1.95 or newer and the Visual Studio C++ Build Tools. No LLVM, CMake or CUDA compiler.
#
# Usage:
#   .\build-strata.ps1 build --profile strata --features strata
#   .\build-strata.ps1 test --profile strata --features strata
# (The `strata` profile is release with panic = unwind; its program goes to target-strata\strata\.)

$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc"
# AVX2 and FMA for the experts that the processor calculates. The program then needs a processor from 2013 or later.
# Rust writes the paths of source files into the program: without the user's folder and name.
# Microsoft's C runtime goes into the program (crt-static), because a fresh Windows doesn't have it.
# Keep the target folder in this folder: only then its path stays out of the program too.
$env:CARGO_ENCODED_RUSTFLAGS = @("-C", "target-cpu=x86-64-v3", "-C", "target-feature=+crt-static",
    "--remap-path-prefix", "$env:USERPROFILE=home", "--remap-path-prefix", "$PSScriptRoot=anvillm") -join [char]0x1f
# The same for the C code of the libraries (aws-lc, for downloads), which Rust's setting doesn't reach.
$env:CC_SHELL_ESCAPED_FLAGS = "1"
$env:CFLAGS = "'/d1trimfile:$env:USERPROFILE'"

# RustingStrata compiles its CUDA code while it runs, with NVRTC of the CUDA toolkit.
if (-not $env:CUDA_PATH) {
    $cudaRoot = "C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA"
    $latest = Get-ChildItem $cudaRoot -Directory -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
    if ($latest) { $env:CUDA_PATH = $latest.FullName }
}

Push-Location $PSScriptRoot
try { & cargo @args } finally { Pop-Location }
exit $LASTEXITCODE
