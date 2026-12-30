#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
export PATH="$HOME/.local/zig:$HOME/.cargo/bin:$PATH"
export ZIG="$HOME/.local/zig/zig"
export RC_x86_64_pc_windows_gnu="$here/tools/windres-zig.sh"
cd "$here"
npm --prefix ui run build
cargo zigbuild --release --target x86_64-pc-windows-gnu -p "${1:-gt-launcher}"
