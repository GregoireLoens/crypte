#!/usr/bin/env bash
# Build release et copie des artefacts lançables dans dist/ :
#   - dist/crypte                     binaire nu (dépend des libs système : webkit2gtk, gtk3…)
#   - dist/Crypte_<version>_*.AppImage  fichier unique sous Linux (si la plateforme le permet)
#
# Hors Linux, build natif sans bundling puis copie du binaire :
#   Windows -> crypte.exe, macOS -> crypte (+ .app généré dans target/release/bundle/).
set -euo pipefail

cd "$(dirname "$0")/.."
mkdir -p dist
rm -f dist/*.AppImage dist/crypte dist/crypte.exe

build_binary() {
    local bin="target/release/crypte"
    [ "$(uname -s)" = "Windows" ] || [ "${OS:-}" = "Windows_NT" ] && bin="target/release/crypte.exe"
    local dest="dist/$(basename "$bin")"
    cp "$bin" "$dest"
    chmod +x "$dest"
    echo "Binaire : $dest"
}

if [ "$(uname -s)" = "Linux" ]; then
    # L'AppImage est le livrable « un seul fichier » ; on repart d'un bundle vierge
    # pour ne jamais copier un artefact périmé d'une version précédente.
    rm -rf target/release/bundle/appimage
    npm --prefix app run tauri build -- --bundles appimage
    build_binary
    cp target/release/bundle/appimage/*.AppImage dist/
    chmod +x dist/*.AppImage
else
    npm --prefix app run tauri build
    build_binary
fi

echo
echo "Prêt à lancer :"
ls -lh dist/
