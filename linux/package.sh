#!/bin/sh
# Builds AnviLLM for Linux and packs it with everything it needs. No graphics card is needed for that.
#
#   sh linux/package.sh <folder for the packages>
#
# It makes a .deb for Debian and Ubuntu, and a .tar.xz with an install.sh for all others. Build it on the oldest system
# it should run on: the program needs at least the glibc from here. It downloads NVIDIA's compiler of CUDA 12 from PyPI
# once (85 MB); `engine-strata/src/nvrtc_beside.rs` says why that one.
# `ANVILLM_TARGET` is the folder for building, normally target-linux.
set -eu
[ $# = 1 ] || { sed -n 2,10p "$0"; exit 2; }
cd "$(dirname "$0")/.."
root=$(pwd)
mkdir -p "$1"
out=$(realpath "$1")
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=anvillm-$version-linux-x64
target=${ANVILLM_TARGET:-$root/target-linux}
work=$target/package
to=$work/$name

# As in build-strata.ps1: AVX2, and no folder names of this computer in the program.
sep=$(printf '\037')
CARGO_ENCODED_RUSTFLAGS="-C${sep}target-cpu=x86-64-v3${sep}--remap-path-prefix${sep}$HOME=home${sep}--remap-path-prefix${sep}$target=target${sep}--remap-path-prefix${sep}$root=anvillm"
CFLAGS="-ffile-prefix-map=$HOME=home -ffile-prefix-map=$target=target"
CXXFLAGS=$CFLAGS
export CARGO_ENCODED_RUSTFLAGS CFLAGS CXXFLAGS

cargo build --profile strata --features strata --target-dir "$target"
cargo build --release --manifest-path tuner/Cargo.toml --features strata --target-dir "$target/tune"
cargo build --release --manifest-path engine-strata/Cargo.toml --example card_code --target-dir "$target"
nvrtc=$(sh linux/get-nvrtc12.sh "$target/nvrtc12")

rm -rf "$work"
mkdir -p "$to" "$target/cards"
cp "$target/strata/anvillm-gui" "$to/anvillm"
cp "$target/tune/release/anvillm-tune" "$to"
# The finished code for the graphics cards of today, about 5 minutes the first time, and the compiler for all others.
STRATA_NVRTC=$nvrtc ANVILLM_NVRTC_12=$nvrtc "$target/release/examples/card_code" "$target/cards" > "$work/cards"
sed 's/^[^:]*: //' "$work/cards" | while read -r file; do cp "$file" "$to"; done
[ "$(ls "$to"/card-*.cubin | wc -l)" = 6 ]
cp "$nvrtc" "$(dirname "$nvrtc")"/libnvrtc-builtins.so.12.* "$to"

# The licenses have to go along with every copy of the program.
cp LICENSE "$to/LICENSE.txt"
cp engine-strata/vendor/rusting_strata/LICENSE.md "$to/RUSTINGSTRATA-LICENSE.md"
cp "$(dirname "$nvrtc")/NVIDIA-LICENSE.txt" "$to"
cp engine-strata/CHANGES-TO-RUSTINGSTRATA.md linux/README.md linux/anvillm.desktop linux/install.sh "$to"
"$to/anvillm" --licenses > "$to/ALL-LICENSES.txt"
python3 -I linux/icons.py assets/logo/anvillm.ico "$to/icons"
chmod -R u=rwX,go=rX "$to"
chmod 755 "$to/anvillm" "$to/anvillm-tune" "$to/install.sh"

# Without the name of whoever built it.
tar -C "$work" --owner=0 --group=0 --numeric-owner --sort=name -cJf "$out/$name.tar.xz" "$name"
sh linux/make-deb.sh "$to" "$version" "$out/anvillm_${version}_amd64.deb"
ls -l "$to" "$out"
