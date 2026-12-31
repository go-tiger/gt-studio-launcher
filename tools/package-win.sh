#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
rel="$here/target/x86_64-pc-windows-gnu/release"
out="$here/dist/gt-launcher-win"
rm -rf "$out" "$here/dist/gt-launcher-win.zip"
mkdir -p "$out"
cp "$rel/gt-launcher.exe" "$rel/WebView2Loader.dll" "$out/"
python3 - "$out" "$here/dist/gt-launcher-win.zip" <<'PY'
import os, sys, zipfile
src, dst = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
    for name in sorted(os.listdir(src)):
        z.write(os.path.join(src, name), os.path.join("gt-launcher-win", name))
PY
serve="$here/dist/serve"
mkdir -p "$serve"
cp "$here/dist/gt-launcher-win.zip" "$serve/gt-launcher-win.zip"
cp "$here/tools/get-build.ps1" "$serve/get-build.ps1"
(cd "$serve" && sha256sum gt-launcher-win.zip >gt-launcher-win.zip.sha256)
sha256sum "$here/dist/gt-launcher-win.zip" "$out/gt-launcher.exe"
