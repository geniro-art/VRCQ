#!/usr/bin/env bash
# Copies the script into the photo project, renders, and collects the pictures.
set -euo pipefail
cd "$(dirname "$0")/../../.."
project="${1:?Usage: design/booth/unity/shoot.sh /mnt/c/path/to/unity-project}"
unity="${UNITY:-/mnt/c/Program Files/Unity/Hub/Editor/2022.3.22f1/Editor/Unity.exe}"
mkdir -p "$project/Assets/Editor" build/work/booth/unity
rm -rf "$project/Shots"
cp design/booth/unity/{BoothShots,BoothEditor}.cs "$project/Assets/Editor/"
"$unity" -batchmode -projectPath "$(wslpath -w "$project")" -buildTarget Win64 \
    -logFile "$(wslpath -w "$project")\\booth.log" -executeMethod BoothShots.Run || true
grep -E "error CS|BOOTH (HEAD|DONE|FAILED)|Exception" "$project/booth.log" | sort -u | head -20
grep -q "BOOTH DONE" "$project/booth.log"
# The editor itself needs a window, which opens behind the others for half a minute.
"$unity" -projectPath "$(wslpath -w "$project")" -buildTarget Win64 \
    -logFile "$(wslpath -w "$project")\\editor.log" -executeMethod BoothEditor.Run || true
grep -q "BOOTH EDITOR DONE" "$project/editor.log"
cp "$project"/Shots/*.png build/work/booth/unity/
