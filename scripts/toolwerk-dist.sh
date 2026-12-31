#!/usr/bin/env bash
# Holt die in toolwerk-ui.lock.json festgelegte Fassung von Toolwerk UI nach
# .toolwerk/dist. Quelle ist ein lokaler Klon (TOOLWERK_UI_DIR, Vorgabe
# ../toolwerk-ui); fehlt er, wird die Fassung mit git von GitHub geholt.
# Die Dateien gehören nicht ins Repo. Der Build prüft ihre Prüfsummen.
set -euo pipefail
cd "$(dirname "$0")/.."
field() { sed -n "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/p" toolwerk-ui.lock.json; }
revision=$(field revision)
source=$(field source)
clone=${TOOLWERK_UI_DIR:-../toolwerk-ui}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if ! git -C "$clone" cat-file -e "$revision^{commit}" 2>/dev/null; then
  git init -q "$tmp/repo"
  git -C "$tmp/repo" fetch -q --depth 1 "https://github.com/$source.git" "$revision"
  clone=$tmp/repo
fi
mkdir "$tmp/out"
git -C "$clone" archive "$revision" dist | tar -x -C "$tmp/out"
test -f "$tmp/out/dist/manifest.json"
mkdir -p .toolwerk
rm -rf .toolwerk/dist
mv "$tmp/out/dist" .toolwerk/dist
echo "Toolwerk UI $(field version) liegt in .toolwerk/dist"
