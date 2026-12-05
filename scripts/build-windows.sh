#!/usr/bin/env bash
# Build jaimi.exe for Windows from WSL and put it in the Windows Downloads folder.
#
#   scripts/build-windows.sh            release build -> C:\Users\<you>\Downloads\Jaimi\jaimi.exe
#   scripts/build-windows.sh --run      ...and start it
#
# One-time setup (Ubuntu/WSL):
#   sudo apt install -y gcc-mingw-w64-x86-64
#   rustup target add x86_64-pc-windows-gnu
set -euo pipefail
cd "$(dirname "$0")/.."
TARGET=x86_64-pc-windows-gnu

command -v x86_64-w64-mingw32-gcc >/dev/null || { echo "missing mingw-w64: sudo apt install -y gcc-mingw-w64-x86-64" >&2; exit 1; }
rustup target list --installed | grep -qx "$TARGET" || rustup target add "$TARGET"

cargo build --release -p jaimi --target "$TARGET"
EXE="target/$TARGET/release/jaimi.exe"

WINHOME=$(wslpath "$(cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')")
OUT="$WINHOME/Downloads/Jaimi"
mkdir -p "$OUT"
cp "$EXE" "$OUT/jaimi.exe"
echo "jaimi.exe ($(du -h "$EXE" | cut -f1)) -> $(wslpath -w "$OUT")\\jaimi.exe"

if [[ "${1:-}" == "--run" ]]; then
  (cd "$OUT" && ./jaimi.exe &)
fi
