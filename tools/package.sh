#!/usr/bin/env bash
# 打 Windows x64 便携包：exe + WebView2Loader + adb + 说明，输出 dist/*.zip
set -euo pipefail
cd "$(dirname "$0")/.."

VER=$(grep -m1 '^version' src-tauri/Cargo.toml | cut -d'"' -f2)
TARGET=x86_64-pc-windows-gnu
OUT=dist/AndroidMusicDeck-v${VER}-win64
ADB_DIR=${ADB_DIR:-/d/platform-tools}

echo "==> 构建 release (${TARGET})"
cargo build --release --target "$TARGET" -p androidmusicdeck

echo "==> 组装 $OUT"
rm -rf "$OUT" && mkdir -p "$OUT/adb"
cp "target/${TARGET}/release/androidmusicdeck.exe" "$OUT/"
cp "target/${TARGET}/release/WebView2Loader.dll" "$OUT/"
cp "$ADB_DIR/adb.exe" "$ADB_DIR/AdbWinApi.dll" "$ADB_DIR/AdbWinUsbApi.dll" "$OUT/adb/"
cp config.ini.example dist-readme.txt "$OUT/"
mv "$OUT/dist-readme.txt" "$OUT/使用说明.txt"

# 桥接程序（可选但默认带上）：读 MediaMetadata 拿总时长和封面
mkdir -p "$OUT/bridge"
cp bridge/out/classes.dex "$OUT/bridge/"
cp bridge/Bridge.java "$OUT/bridge/"

echo "==> 压缩"
rm -f "dist/AndroidMusicDeck-v${VER}-win64.zip"
python - "$OUT" "dist/AndroidMusicDeck-v${VER}-win64.zip" <<'PY'
import shutil, sys
shutil.make_archive(sys.argv[2][:-4], 'zip', sys.argv[1])
PY
ls -lh "dist/AndroidMusicDeck-v${VER}-win64.zip"
