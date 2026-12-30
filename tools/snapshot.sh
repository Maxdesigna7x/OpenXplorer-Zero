#!/bin/bash
set -eu
[[ ${WAYLAND_DISPLAY:-} == zero-pair-* && $HOME == "$XDG_RUNTIME_DIR" && $HOME == /tmp/tmp.* ]] || exit 1
cd "$(dirname "$0")/.."
mkdir -p "$HOME/Documents/Projects"
touch "$HOME/Documents"/{Notes2.txt,Notes10.txt,"Résumé.pdf",example.jpg}
export ZERO_SNAPSHOT="$PWD/results/zero.ppm" OPENXPLORER_START="$HOME/Documents" OPENXPLORER_THEME="${OPENXPLORER_THEME:-dark}" OPENXPLORER_VIEW="${OPENXPLORER_VIEW:-details}" OPENXPLORER_SIZE=1080x620
./run
ffmpeg -y -loglevel error -i results/zero.ppm results/"${NAME:-zero}".png
