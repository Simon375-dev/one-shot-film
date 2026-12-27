#!/bin/bash
# pass.sh N: renders the whole film to out/passN.mp4, then a contact sheet with one frame per second
cd "$(dirname "$0")"; export PATH=$HOME/.cargo/bin:$PATH:/opt/homebrew/bin
s=$(date +%s); ./target/release/crossing film out/pass$1.mp4 > out/pass$1.log 2>&1 || exit 1; e=$(date +%s)
echo "- $(date -u +%H:%M) pass $1 rendered in $((e-s)) s" >> TIMELOG.md
mkdir -p out/p$1; ffmpeg -y -loglevel error -i out/pass$1.mp4 -vf "fps=24" -q:v 2 -start_number 0 out/p$1/%03d.jpg
l=""; for t in $(seq 0 24 696) 719; do l+="+eq(n\\,$t)"; done
ffmpeg -y -loglevel error -i out/pass$1.mp4 -vf "select='${l#+}',scale=480:-2,tile=5x6" -frames:v 1 -q:v 2 out/contact$1.jpg
