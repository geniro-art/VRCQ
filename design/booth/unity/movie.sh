#!/usr/bin/env bash
# Only use the dedicated photo project. Asset data stays in that project.
set -euo pipefail
cd "$(dirname "$0")/../../.."
project="${1:?Usage: mise run booth:scene /mnt/c/path/to/photo-project [proof] [scene,...]}"
unity="${UNITY:-/mnt/c/Program Files/Unity/Hub/Editor/2022.3.22f1/Editor/Unity.exe}"
test -f "$project/Assets/Lapwing/Prefabs/Lapwing.prefab"
test ! -e "$project/Temp/UnityLockfile"
mkdir -p "$project/Assets/Editor" "$project/VrcqFilm"
cp design/booth/unity/{BoothShots,BoothFilm}.cs "$project/Assets/Editor/"
node --input-type=module -e '
 import {scenes} from "./design/booth/scenes.mjs"
 const only=process.argv[2]&&process.argv[2].split(",")
 for (const {id,frames} of scenes) {
   if (["bloom","garden"].includes(id)||only&&!only.includes(id))continue
   console.log(id,frames,process.argv[1]==="proof"?"proof":"full")
 }' "${2:-full}" "${3:-}" > "$project/VrcqFilm/plan"
path="$(wslpath -w "$project")"
"$unity" -batchmode -projectPath "$path" -buildTarget Win64 -logFile "$path\film.log" -executeMethod BoothShots.Movie || true
grep -E 'error CS|VRCQ FILM|Exception' "$project/film.log" | tail -34
grep -q 'VRCQ FILM COMPLETE' "$project/film.log"
out=build/work/film/world
mkdir -p "$out"
while read -r id frames mode; do
 if [[ "$mode" == proof ]]; then
  cp "$project/VrcqFilm/$id"-proof-*.jpg "$out/"
 else
  cp "$project/VrcqFilm/$id"-[0-9]*.jpg "$out/"
 fi
done < "$project/VrcqFilm/plan"
