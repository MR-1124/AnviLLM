#!/bin/sh
# Gets NVIDIA's compiler for graphics card code from CUDA 12, the last one for GTX 10 cards, into a folder, and prints
# the path of the library. The same as get-nvrtc12.ps1: from NVIDIA's own package on PyPI, always the same version, and
# checked.
#
#   sh linux/get-nvrtc12.sh <folder>
set -eu
version=12.9.86
hash=210cf05005a447e29214e9ce50851e83fc5f4358df8b453155d5e1918094dcb4
lib=$1/nvidia/cuda_nvrtc/lib/libnvrtc.so.12
if [ ! -f "$(dirname "$lib")/NVIDIA-LICENSE.txt" ]; then
    mkdir -p "$1"
    python3 -m pip download -q --no-deps --only-binary :all: --platform manylinux2010_x86_64 -d "$1" \
        "nvidia-cuda-nvrtc-cu12==$version" >&2
    package=$(ls "$1"/nvidia_cuda_nvrtc_cu12-"$version"-*.whl)
    echo "$hash  $package" | sha256sum -c --quiet >&2
    python3 -I -m zipfile -e "$package" "$1"
    rm "$package"
    # Its license goes along with every copy.
    cp "$1"/nvidia_cuda_nvrtc_cu12-*.dist-info/licenses/License.txt "$(dirname "$lib")/NVIDIA-LICENSE.txt"
fi
realpath "$lib"
