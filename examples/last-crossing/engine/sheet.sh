#!/bin/bash
# sheet.sh "0 24 48" out/sheet.jpg [columns]: renders single frames and tiles them into one picture
cd "$(dirname "$0")"; ./target/release/crossing frame $1 >/dev/null || exit 1
i=(); for f in $1; do i+=(-i out/frames/f$(printf %03d $f).png); done; n=${#i[@]}; n=$((n/2)); c=${3:-3}; r=$(((n+c-1)/c))
s=""; for ((k=0;k<n;k++)); do s+="[$k:v]scale=$((1920/c)):-2[a$k];"; done; for ((k=0;k<n;k++)); do s+="[a$k]"; done
l=""; w=$((1920/c)); h=$((w*9/16/2*2)); for ((k=0;k<n;k++)); do l+="$((k%c*w))_$((k/c*h))|"; done
if [ $n -gt 1 ]; then ffmpeg -y -loglevel error "${i[@]}" -filter_complex "${s}xstack=inputs=$n:layout=${l%|}:fill=black" -frames:v 1 -q:v 3 "$2"; else ffmpeg -y -loglevel error "${i[@]}" -q:v 3 "$2"; fi
