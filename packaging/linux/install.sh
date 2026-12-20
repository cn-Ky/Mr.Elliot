#!/usr/bin/env bash
# Mr. Elliot — Linux kullanıcı kurulumu (root gerekmez).
# Programı ~/.local/bin'e kopyalar (kendi kendini güncelleyebilmesi için yazılabilir
# bir yer) ve uygulama menüsüne "Mr. Elliot" girişini + ikonu ekler.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
mkdir -p "$BIN_DIR"
install -m 755 "$HERE/mr-elliot" "$BIN_DIR/mr-elliot"
"$BIN_DIR/mr-elliot" --install-desktop
echo
echo "Kurulum tamam. Uygulama menüsünden «Mr. Elliot» arayın ya da: $BIN_DIR/mr-elliot"
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "Not: $BIN_DIR PATH içinde değil; terminalden çalıştırmak için ekleyin." ;; esac
