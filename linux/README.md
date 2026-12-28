# AnviLLM on Linux

A window for language models that run on your own NVIDIA graphics card, without a server and without internet.

## What it needs

* 64-bit Linux with glibc 2.39 or newer: Debian 13, Ubuntu 24.04, or newer. Others with that glibc should work, but only
  these two have been tried.
* A processor with AVX2, FMA and BMI2: Intel Core from 2013 (4th generation), AMD Ryzen, or newer.
* A GeForce GTX 10 or newer, and NVIDIA's own driver, version 525 or newer. The CUDA toolkit is not needed. On Debian the
  driver's CUDA part is a package of its own: `sudo apt install libcuda1`.
* A desktop with X11, or Wayland with XWayland (GNOME and KDE have it).

Without an NVIDIA card, cloud models and an engine on this computer still work.

## Install it

**Debian and Ubuntu:** open the `.deb` with a double click, or in a terminal:

    sudo apt install ./anvillm_*_amd64.deb

apt also gets the few libraries it needs. AnviLLM is in the menu then. To update, install the newer `.deb` the same way.

**All others**, or without administrator rights:

    tar xJf anvillm-*-linux-x64.tar.xz
    cd anvillm-*-linux-x64
    ./install.sh

(If tar misses `xz`, install the package xz-utils or xz.) This installs it for you alone and puts it in the menu. To update, do the same with the newer version. `./anvillm` in the
unpacked folder also runs without installing. A small desktop may need these first, by their names in Debian:

    libx11-6 libx11-xcb1 libxcursor1 libxi6 libxkbcommon-x11-0 libfontconfig1 xdg-desktop-portal
    xdg-desktop-portal-gtk zenity libnotify-bin xdg-utils ca-certificates

## Get a model

Press Auto tune at the bottom left. It looks at the computer, suggests a model that fits, downloads it and sets everything.

Or choose a GGUF file yourself: Settings (Ctrl+,), then Model. "Model file" is the GGUF, "Vision file (mmproj)" the mmproj
file. Then press "Reload model" at the bottom. For a model in several files choose the one that ends in
`-00001-of-0000N.gguf`. All parts have to be in one folder. Only the
PLE table of Qwen4 may lie somewhere else or have another name: choose it under "PLE file".

## If something goes wrong

Start it from a terminal: `anvillm 2>&1 | tee anvillm.log`. The file can have names of your folders and files in it, so look
through it before you send it to somebody.

Useful with a report: what you did, the words of the error, the model file, your desktop
(`echo $XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE`), and
`nvidia-smi --query-gpu=name,driver_version,memory.used,memory.total --format=csv` while the model is loaded.

## Known gaps

* On Wayland the window runs through XWayland, so it can look soft on a scaled screen.
* A key for a cloud model is kept in the keyring of your desktop (GNOME Keyring, KWallet or KeePassXC). Without one it is
  forgotten when AnviLLM closes, and the window says so.

## Where it keeps things, and how to remove it

| What | Where |
|---|---|
| Chats, notes, copied pictures, all settings (`anvillm-model.json` has those of the model) | `~/.local/share/AnviLLM` |
| Models from Auto tune | `~/AnviLLM models`, or the folder you chose |
| Which experts are used most, and the card's code if it was built here | `~/.cache/rusting_strata`, or in `$XDG_CACHE_HOME` |
| The program | `/usr/lib/anvillm` (.deb) or `~/.local/lib/anvillm` (install.sh) |

An `anvillm-model.json` beside the program, as the first test build had it, stays in use there.

To remove the program: `sudo apt remove anvillm`, or `~/.local/lib/anvillm/install.sh --remove`, which asks whether chats and
settings go too. Nothing else is deleted by itself: chats, settings and models stay until you delete the folders above.
RustingStrata itself uses the folder in `~/.cache` too.

## Licenses

AnviLLM: `LICENSE.txt`, free to use and share, not to sell. The engine: uses RustingStrata by Vasyl Trefilov, under
`RUSTINGSTRATA-LICENSE.md`, with AnviLLM's changes in `CHANGES-TO-RUSTINGSTRATA.md`. `libnvrtc.so.12` and
`libnvrtc-builtins.so.12.9` are NVIDIA's, under `NVIDIA-LICENSE.txt`. The `card-*.cubin` files are RustingStrata's own code,
compiled with NVIDIA's compiler. All others: `ALL-LICENSES.txt`. With the .deb they are in `/usr/share/doc/anvillm`, and the
last one is called `copyright`.
