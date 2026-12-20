#!/usr/bin/env bash
# Kullanım: build-app.sh <ikili> <sürüm> <çıktı-dizini>
# Mr. Elliot.app paketini oluşturur (terminal açmadan başlar, Launchpad/Applications'ta görünür).
set -euo pipefail
BIN="$1"; VERSION="$2"; OUT="$3"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
APP="$OUT/Mr. Elliot.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/mr-elliot"
chmod +x "$APP/Contents/MacOS/mr-elliot"
cp "$ROOT/assets/icons/icon.icns" "$APP/Contents/Resources/icon.icns"
sed "s/@VERSION@/${VERSION}/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
# Ad-hoc imza (Apple Silicon imzasız ikiliyi çalıştırmaz)
codesign --force --deep --sign - "$APP"
echo "$APP"
