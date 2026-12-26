#!/bin/sh
# Use small batches to bound the number of Blender meshes in memory.
set -eu
cd "$(dirname "$0")"
export CAST="${CAST:-47}" SIZE="${SIZE:-440}" SAMPLES="${SAMPLES:-9}"
for batch in 1,2,3,4,5,6 7,8,9,10,11,12 13,14,15,16,17,18 19,20,21,22,23,24; do
    PICKS="$batch" "${BLENDER:-blender}" -b -t 8 --factory-startup --python-exit-code 1 -P build.py
done
node gallery.mjs --cast
