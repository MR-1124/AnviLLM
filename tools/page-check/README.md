# Page check, alone

Tries the hidden browser that AnviLLM uses when the model checks its own pages. It needs no AnviLLM
and no model, installs nothing, and is made from the same files as the app (`src/page_check/look`),
so what works here works there.

    powershell -ExecutionPolicy Bypass -File run.ps1

First it loads the browser, 130 MB from https://storage.googleapis.com/chrome-for-testing-public/, in the
same way as the app: the SHA-256 is checked, and the folder is opened for reading to programs in a locked room. It
stays in `results\browser`, 253 MB, so a second run doesn't load it again, and a broken connection goes
on where it stopped. The test itself takes 1 to 3 minutes. The results are in the folder `results`:
`result.txt`, `problems.txt` and pictures. Deleting this folder removes everything.

## What it does

The browser is started in an app container without the right to use the network, and Windows itself
refuses every connection.

1. **The lock.** The test program starts a copy of itself in the container, which tries to get out.
   Every answer under "locked" has to be `no`, and `home` has to be `in the locked room`. Outside the
   container it connects to 1.1.1.1 and asks for the address of example.com, to show that there was a
   network. It sends nothing else.
2. **The ways.** The browser is started there with Windows' own 3D, and if that fails with its own. The six pages have to
   work, and no connection is seen, also not while it stays open for 15 seconds. It never runs outside
   the container.
3. **The way that works** is tried with a page that wants out.

`CONNECTION` lines give the address, the part of the browser and its number. They come from
Windows' list of the programs in our own job, so no other browser on the computer can be mixed in.

What has to be true: `ok    the lock`, and a `RESULT` that names a way. No window appears. Look at the
pictures too.

The browser runs without its own sandbox (`--no-sandbox`): with it, it ended at once in the container
(27 December 2026). The container and the job around it are the lock.

Edge was tried first (three runs on 27 December 2026). It made one connection to Microsoft per start,
and in the container it ran but never answered.

## Building

On Windows `cargo build --release` in this folder. For Windows from Linux:

    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    RUSTFLAGS="--remap-path-prefix=$HOME=/build -C target-feature=+crt-static" \
    cargo build --release --target x86_64-pc-windows-gnu --target-dir target-win

On Linux it works with a Chromium in `ANVILLM_BROWSER`, without the container.
