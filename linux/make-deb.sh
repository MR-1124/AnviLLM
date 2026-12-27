#!/bin/sh
# Makes the package for Debian and Ubuntu from the finished folder of `package.sh`, which runs it.
#
#   sh linux/make-deb.sh <folder> <version> <new .deb>
#
# apt then takes care of what else is needed, the menu, updates and removal. Chats, settings and models are in the user's
# own folder and stay when it is removed.
set -eu
[ $# = 3 ] || { sed -n 2,7p "$0"; exit 2; }
here=$(dirname "$(realpath "$0")")
folder=$(realpath "$1")
version=$2
out=$(realpath -m "$3")
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
root=$work/root
program=$root/usr/lib/anvillm
doc=$root/usr/share/doc/anvillm

umask 022
mkdir -p "$program" "$doc" "$root/usr/bin" "$root/usr/share/applications" "$root/DEBIAN"
cp -r "$folder/." "$program"
# The menu entry, the icons and the texts have their own places here, and apt installs.
rm "$program/install.sh" "$program/anvillm.desktop"
mkdir -p "$root/usr/share/icons"
mv "$program/icons" "$root/usr/share/icons/hicolor"
mv "$program/README.md" "$program"/*LICENSE* "$program"/CHANGES-*.md "$doc"
mv "$doc/ALL-LICENSES.txt" "$doc/copyright"
ln -s ../lib/anvillm/anvillm "$root/usr/bin/anvillm"
cp "$here/anvillm.desktop" "$root/usr/share/applications/"

# The libraries that are loaded while it runs, which no tool finds, and then the glibc it was built with.
glibc=$(ldd --version | sed -n '1s/.* //p')
cat > "$root/DEBIAN/control" <<EOF
Package: anvillm
Version: $version
Architecture: amd64
Maintainer: r00tw00t <r00tw00t@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libstdc++6, libfontconfig1, libfreetype6, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, ca-certificates, xdg-utils
Recommends: xdg-desktop-portal-gtk | xdg-desktop-portal-backend | zenity, libnotify-bin
Suggests: gnome-keyring
Section: utils
Priority: optional
Homepage: https://github.com/r00tw00t/AnviLLM
Description: Chat with an AI that runs on this computer
 A window for language models that run on your own NVIDIA graphics card, without
 a server and without internet. The model can read and change files in a project
 after you have said yes. Auto tune finds a model for the computer.
 .
 It needs a GeForce GTX 10 or newer, NVIDIA's own driver from version 525 on, and
 a processor with AVX2.
EOF
mkdir -p "$(dirname "$out")"
dpkg-deb --root-owner-group -Zxz --build "$root" "$out"
