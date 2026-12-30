#!/usr/bin/env bash
set -euo pipefail
if [ "${1:-}" = "-V" ]; then
  echo "GNU windres (zig rc)"
  exit 0
fi
input=""
output=""
args=()
while [ $# -gt 0 ]; do
  case "$1" in
    --input) input=$2; shift 2 ;;
    --output) output=$2; shift 2 ;;
    --include-dir) args+=("/I" "$2"); shift 2 ;;
    --output-format=coff) shift ;;
    -D) args+=("/D" "$2"); shift 2 ;;
    -I) args+=("/I" "$2"); shift 2 ;;
    -D*) args+=("/D" "${1#-D}"); shift ;;
    -I*) args+=("/I" "${1#-I}"); shift ;;
    *) echo "windres-zig: 지원하지 않는 인자 $1" >&2; exit 2 ;;
  esac
done
exec "${ZIG:-zig}" rc /:output-format coff /:target x86_64 "${args[@]}" /fo "$output" "$input"
