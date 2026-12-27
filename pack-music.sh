#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p apps/neon-siege-b/music
for n in 1 2 3 4 5 6 7 8 9; do
  "${FFMPEG:-ffmpeg}" -v error -y -i "$1/Level_$n.mp3" -map 0:a:0 -ac 1 -ar 16000 -c:a libmp3lame -b:a 32k -map_metadata -1 -write_xing 0 -id3v2_version 0 "apps/neon-siege-b/music/$n.mp3"
done
