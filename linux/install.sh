#!/bin/sh
# Installs AnviLLM for this user, without administrator rights: the program, its entry in the menu and the command
# `anvillm`. Run it again from a newer version to update.
#
#   ./install.sh             install or update
#   ./install.sh --remove    remove it. Asks before it deletes chats, and never touches models
set -eu
here=$(dirname "$(realpath "$0")")
data=${XDG_DATA_HOME:-$HOME/.local/share}
program=$HOME/.local/lib/anvillm
command=$HOME/.local/bin/anvillm
entry=$data/applications/anvillm.desktop
# AnviLLM itself always uses this one.
chats=$HOME/.local/share/AnviLLM

refresh() {
    update-desktop-database "$data/applications" 2>/dev/null || true
    gtk-update-icon-cache -q -t "$data/icons/hicolor" 2>/dev/null || true
}

running() {
    for link in /proc/[0-9]*/exe; do
        case $(readlink "$link" 2>/dev/null) in "$program"/*) return 0 ;; esac
    done
    return 1
}

if running; then
    echo "AnviLLM is open. Close it first, then run this again."
    exit 1
fi

case ${1:-} in
"")
    [ -x "$here/anvillm" ] || { echo "The program is missing beside this file."; exit 1; }
    [ "$here" != "$program" ] || { echo "This is the installed AnviLLM. Run install.sh from the folder you unpacked."; exit 1; }
    mkdir -p "$(dirname "$program")" "$(dirname "$command")" "$(dirname "$entry")" "$data/icons/hicolor"
    # Whole or not at all: the old one stays until the new one is there.
    rm -rf "$program.new"
    cp -r "$here" "$program.new"
    rm -rf "$program"
    mv "$program.new" "$program"
    ln -sfn "$program/anvillm" "$command"
    cp -r "$program/icons/." "$data/icons/hicolor/"
    sed "s|^Exec=.*|Exec=\"$program/anvillm\"|" "$program/anvillm.desktop" > "$entry"
    refresh
    echo "AnviLLM is installed. You find it in the menu of your desktop."
    echo "To remove it: $program/install.sh --remove"
    ;;
--remove)
    [ -d "$program" ] || { echo "AnviLLM is not installed here."; exit 1; }
    find "$data/icons/hicolor" -path '*/apps/anvillm.png' -delete 2>/dev/null || true
    rm -f "$entry"
    [ "$(readlink "$command" 2>/dev/null)" != "$program/anvillm" ] || rm -f "$command"
    rm -rf "$program"
    refresh
    echo "AnviLLM is removed."
    if [ -d "$chats" ]; then
        printf 'Delete your chats and settings too? They are in %s [y/N] ' "$chats"
        read -r answer || answer=
        case $answer in
        y | Y | yes) rm -rf "$chats"; echo "They are deleted." ;;
        *) echo "They stay." ;;
        esac
    fi
    echo "Models stay where they are. Auto tune puts them in \"AnviLLM models\" in your home folder, unless you chose another."
    ;;
*)
    sed -n 2,6p "$0"
    exit 2
    ;;
esac
