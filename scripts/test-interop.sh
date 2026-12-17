#!/usr/bin/env bash
# Tests d'interopérabilité KDBX avec KeePassXC (implémentation de référence).
# Requiert `keepassxc-cli` dans le PATH ou la variable KEEPASSXC_CLI.
set -euo pipefail

cd "$(dirname "$0")/.."

CLI="${KEEPASSXC_CLI:-keepassxc-cli}"
if ! command -v "$CLI" >/dev/null 2>&1 && [ ! -x "$CLI" ]; then
  echo "Erreur : keepassxc-cli introuvable (PATH ou KEEPASSXC_CLI)." >&2
  echo "Installation : sudo apt install keepassxc (Debian/Ubuntu) ou sudo pacman -S keepassxc (Arch)." >&2
  exit 1
fi

export KEEPASSXC_CLI="$CLI"
cargo test -p crypte-core --test interop -- --ignored --nocapture
