#!/bin/bash
set -euo pipefail
[[ ${WAYLAND_DISPLAY:-} == zero-pair-* && $HOME == "$XDG_RUNTIME_DIR" && $HOME == /tmp/tmp.* ]] || exit 1
cd "$(dirname "$0")/.."
mkdir -p "$HOME/Documents"
touch "$HOME/Documents"/{Notes2.txt,Notes10.txt,"Résumé.pdf",example.jpg}
export OPENXPLORER_START="$HOME/Documents" ZERO_SNAPSHOT="$HOME/test.ppm" OX_TRACE=1 GVFS_REMOTE_VOLUME_MONITOR_IGNORE=1
capture() {
    local name=$1
    shift
    ./run "$@"
    ffmpeg -y -loglevel error -i "$ZERO_SNAPSHOT" "results/$name.png"
}
capture computer ox:pc
capture folder-options --panel folder-options
capture settings --settings
capture recycle trash:///

mkdir -p "$XDG_CONFIG_HOME/openxplorer-zero"
printf '%s' '["smb://nas.invalid/fotos","sftp://equipo.invalid/"]' >"$XDG_CONFIG_HOME/openxplorer-zero/network.json"
GIO_USE_VFS=local capture network network:///

printf '%s' '{"home_quick":true}' >"$XDG_CONFIG_HOME/openxplorer-zero/options.json"
GIO_USE_VFS=local capture home ox:home
