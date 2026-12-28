# The Linux packages of a new version

GitHub builds the `.deb` and the `.tar.xz`, checks them and puts them into the release. Nobody has to upload them.

## Start it

1. The version in `Cargo.toml` is the new one, and its commit is on GitHub, as a branch or a tag.
2. On GitHub: **Actions**, **Linux packages**, **Run workflow**. Leave the branch on `main`, write the tag or branch to
   build in the field, such as `v0.45.0`, and press **Run workflow**.
3. It takes about half an hour or more. Green means: built, checked and in the release `v` + version. Without such a release it makes a draft.

If the version is not out yet, build its branch: the draft then points to the commit that was built. Add the Windows
installer and the text to that draft, and publish it. If the version is out already, build its tag.

## Check it

- Open the run. The table has the size and SHA-256 of both files. Copy them for the release text.
- The release has three new files: the `.deb`, the `.tar.xz` and `SHA256SUMS-linux.txt`.
- "Built from" is the commit of the release.
- Nobody has started these packages yet. The release text may only say "tested" about what somebody has tried.

## When it fails

| What it says | What to do |
|---|---|
| `The tag is ..., but Cargo.toml says ...` | Another version was meant, or the version wasn't raised |
| `... is another commit than the one that was built` | Start it again with the tag instead of a branch |
| `looks like a key`, `a home folder`, `a mail address` | Stop, don't publish. Find where it comes from. Don't soften the check to get past it |
| A file with that name is there already | On purpose, nothing is replaced. If the release is still a draft, delete the old Linux files in it by hand and start again |
| `error: could not compile` | A Linux mistake in the code. Repair it, push, start again |

## Without GitHub: WSL on Windows

Ubuntu 24.04 has to be the version, because the program needs at least the glibc from where it was built. In PowerShell:

    wsl --install -d Ubuntu-24.04

Then in Ubuntu, in its own home folder and not below `/mnt/c`:

    sudo apt update
    sudo apt install -y git curl build-essential clang pkg-config libfontconfig-dev python3-pip xz-utils
    curl --proto '=https' -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1
    . ~/.cargo/env
    git clone --branch v0.45.0 https://github.com/r00tw00t/AnviLLM
    cd AnviLLM
    sh linux/package.sh ~/packages
    python3 -I linux/check-package.py ~/packages 0.45.0
    cd ~/packages && sha256sum *

Take the version you want in place of `0.45.0`. Both files are then in `\\wsl.localhost\Ubuntu-24.04\home\<name>\packages` in Explorer. Upload
them in the release by hand. No graphics card is needed.
