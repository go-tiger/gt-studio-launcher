#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dir="$here/dist/serve"
pidfile="$here/dist/serve.pid"
port="${1:-8099}"
mkdir -p "$dir"
if [ -f "$pidfile" ] && kill -0 "$(cat "$pidfile")" 2>/dev/null; then
  echo "이미 실행 중입니다 (pid $(cat "$pidfile")), 포트 $port"
  exit 0
fi
nohup python3 -m http.server "$port" --bind 127.0.0.1 --directory "$dir" >"$here/dist/serve.log" 2>&1 &
echo $! >"$pidfile"
echo "시작했습니다 (pid $!), http://localhost:$port"
