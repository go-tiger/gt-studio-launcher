#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export PATH="$HOME/.local/zig:$HOME/.cargo/bin:$PATH"
cd "$here"
cargo zigbuild --release --target x86_64-pc-windows-gnu -p gt-cli
out="$here/dist/gt-cli-win"
rm -rf "$out" "$here/dist/gt-cli-win.zip"
mkdir -p "$out"
cp "$here/target/x86_64-pc-windows-gnu/release/gt-cli.exe" "$out/"
python3 - "$out" <<'PY'
import json, sys, urllib.request
out = sys.argv[1]
url = "https://api.modrinth.com/v2/project/P7dR8mSH/version?game_versions=%5B%2226.3%22%5D&loaders=%5B%22fabric%22%5D"
req = urllib.request.Request(url, headers={"User-Agent": "gt-package/0.1"})
version = json.load(urllib.request.urlopen(req))[0]
file = [f for f in version["files"] if f["primary"]][0]
manifest = {
    "formatVersion": 1,
    "revision": 1,
    "publishedAt": "2026-12-31T00:00:00.000Z",
    "server": {"slug": "proof", "name": "proof", "description": None, "notice": None, "iconUrl": None,
               "backgroundUrl": None, "address": "mc.gotiger.dev:20200", "discordUrl": None, "homepageUrl": None},
    "game": {"minecraftVersion": "26.3", "loader": {"type": "fabric", "version": "0.20.1"}},
    "memory": {"minMb": None, "maxMb": 2048},
    "managedDirs": ["mods"],
    "files": [{"path": "mods/" + file["filename"], "storePath": "mods/fabric-api/" + file["filename"],
               "fileName": file["filename"], "size": file["size"], "sha1": file["hashes"]["sha1"],
               "url": file["url"], "requirement": "required", "overwrite": "always"}],
}
json.dump(manifest, open(out + "/manifest.json", "w"), indent=2)
PY
printf '@echo off\r\nchcp 65001 >nul\r\ncd /d "%%~dp0"\r\ngt-cli.exe login --root "%%~dp0data"\r\necho.\r\npause\r\n' > "$out/login.bat"
printf '@echo off\r\nchcp 65001 >nul\r\ncd /d "%%~dp0"\r\ngt-cli.exe launch --root "%%~dp0data" --manifest "%%~dp0manifest.json" --join 1\r\necho.\r\npause\r\n' > "$out/launch.bat"
python3 - "$out" "$here/dist/gt-cli-win.zip" <<'PY'
import os, sys, zipfile
src, dst = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
    for name in sorted(os.listdir(src)):
        z.write(os.path.join(src, name), os.path.join("gt-cli-win", name))
PY
sha256sum "$here/dist/gt-cli-win.zip" "$out/gt-cli.exe"
