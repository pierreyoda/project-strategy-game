#!/bin/sh
# Regenerate the dock portraits without overwriting the design galleries.
set -eu
cd "$(dirname "$0")"
MAYOR_BAKE=$(mktemp -d)
export MAYOR_BAKE SIZE=320 SAMPLES=7
for CAST in 83 47; do
    FRESH=""
    if [ "$CAST" = 83 ]; then FRESH=1; fi
    export FRESH CAST
    for batch in 1,2,3,4,5,6 7,8,9,10,11,12 13,14,15,16,17,18 19,20,21,22,23,24; do
        PICKS="$batch" "${BLENDER:-blender}" -b -t 8 --factory-startup --python-exit-code 1 -P build.py
    done
done
node bake.mjs
