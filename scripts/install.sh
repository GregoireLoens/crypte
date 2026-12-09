#!/usr/bin/env bash
# Crypte — installation / mise à jour / désinstallation (Linux, AppImage).
#
# Installation :
#   curl -fsSL https://raw.githubusercontent.com/GregoireLoens/crypte/main/scripts/install.sh | bash
#
# Mise à jour : relancer exactement la même commande (no-op si déjà à jour).
# Options (via `bash -s -- <options>` après le pipe, ou en local) :
#   --force            réinstaller même si la version est déjà en place
#   --version <x.y.z>  installer une release précise (défaut : la dernière)
#   --from-build       installer l'AppImage de dist/ (clone local, aucun réseau)
#   --uninstall        supprimer Crypte (binaire, entrée de menu, icône, données)
set -euo pipefail

REPO="GregoireLoens/crypte"
APP_ID="dev.crypte.app"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
DATA_DIR="$DATA_HOME/crypte"
DESKTOP_FILE="$DATA_HOME/applications/$APP_ID.desktop"
ICON_FILE="$DATA_HOME/icons/hicolor/512x512/apps/crypte.png"
INSTALLED_APPIMAGE="$DATA_DIR/Crypte.AppImage"
VERSION_FILE="$DATA_DIR/version"

info() { printf '%s\n' "$*"; }
warn() { printf 'Avertissement : %s\n' "$*" >&2; }
die() { printf 'Erreur : %s\n' "$*" >&2; exit 1; }

usage() {
  cat <<'EOF'
Usage : install.sh [--force] [--version <x.y.z>] [--from-build] [--uninstall]
  (défaut)        installe / met à jour vers la dernière release GitHub
  --force         réinstalle même si la version est déjà en place
  --version <v>   installe la release <v> (ex. 0.1.0) au lieu de la dernière
  --from-build    installe l'AppImage de dist/ du clone local (sans réseau)
  --uninstall     désinstalle Crypte
EOF
}

VERSION_OVERRIDE=""
FORCE=0
FROM_BUILD=0
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --force|-f) FORCE=1 ;;
    --from-build) FROM_BUILD=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --version) shift; [ $# -gt 0 ] || die "--version requiert un numéro (ex. 0.1.0)"; VERSION_OVERRIDE="$1" ;;
    --version=*) VERSION_OVERRIDE="${1#--version=}" ;;
    -h|--help) usage; exit 0 ;;
    *) die "option inconnue : $1 (voir --help)" ;;
  esac
  shift
done

has_fuse() {
  [ -e /dev/fuse ] && { command -v fusermount3 >/dev/null 2>&1 || command -v fusermount >/dev/null 2>&1; }
}

uninstall() {
  # Ne toucher à ~/.local/bin/crypte que s'il vient de ce script
  # (symlink vers notre AppImage ou lanceur marqué).
  if [ -L "$BIN_DIR/crypte" ]; then
    rm -f "$BIN_DIR/crypte"
  elif [ -f "$BIN_DIR/crypte" ] && grep -q "lanceur AppImage (installé par scripts/install.sh)" "$BIN_DIR/crypte" 2>/dev/null; then
    rm -f "$BIN_DIR/crypte"
  elif [ -e "$BIN_DIR/crypte" ]; then
    warn "$BIN_DIR/crypte existe et ne vient pas de ce script : je le laisse en place."
  fi
  rm -f "$DESKTOP_FILE" "$ICON_FILE"
  rm -rf "$DATA_DIR"
  info "Crypte désinstallé ($BIN_DIR/crypte, entrée de menu, icône et données supprimés)."
}

if [ "$UNINSTALL" = 1 ]; then
  uninstall
  exit 0
fi

# --- Résolution de la source (release GitHub ou build local) -----------------

TMP_DIR=""
cleanup() { [ -n "$TMP_DIR" ] && rm -rf "$TMP_DIR"; }
trap cleanup EXIT

APPIMAGE_SRC=""
ICON_SRC=""
VERSION=""

resolve_from_build() {
  local root="" candidate
  # À côté de ce script (clone local) ou dans le répertoire courant.
  candidate="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." 2>/dev/null && pwd || true)"
  for root in "$candidate" "$PWD"; do
    if [ -n "$root" ] && compgen -G "$root/dist/*.AppImage" >/dev/null; then
      APPIMAGE_SRC="$(ls -t "$root"/dist/*.AppImage | head -n 1)"
      VERSION="$(basename "$APPIMAGE_SRC" | sed -n 's/^Crypte_\([0-9][0-9A-Za-z.-]*\)_.*\.AppImage$/\1/p')"
      [ -f "$root/app/src-tauri/icons/icon.png" ] && ICON_SRC="$root/app/src-tauri/icons/icon.png"
      [ -n "$VERSION" ] || die "version illisible dans le nom : $(basename "$APPIMAGE_SRC")"
      return 0
    fi
  done
  die "aucun dist/*.AppImage trouvé (lance 'make build' dans un clone, ou utilise l'installation en ligne)."
}

resolve_online() {
  local arch asset url tag
  case "$(uname -m)" in
    x86_64|amd64) arch="amd64" ;;
    *) die "pas de release pour cette architecture ($(uname -m)) : seuls les builds amd64 sont publiés." ;;
  esac

  if [ -n "$VERSION_OVERRIDE" ]; then
    VERSION="${VERSION_OVERRIDE#v}"
  else
    tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
      | grep -o '"tag_name": *"[^"]*"' | head -n 1 | sed 's/.*"\([^"]*\)"$/\1/' || true)"
    [ -n "$tag" ] || die "version la plus récente introuvable via l'API GitHub."
    VERSION="${tag#v}"
  fi

  local installed=""
  [ -f "$VERSION_FILE" ] && installed="$(cat "$VERSION_FILE")"
  if [ "$installed" = "$VERSION" ] && [ "$FORCE" = 0 ]; then
    info "Crypte $VERSION est déjà installé — rien à faire (relance avec --force pour réinstaller)."
    exit 0
  fi

  asset="Crypte_${VERSION}_${arch}.AppImage"
  TAG_DIR="v$VERSION"
  url="https://github.com/$REPO/releases/download/$TAG_DIR/$asset"
  TMP_DIR="$(mktemp -d)"
  info "Téléchargement de Crypte $VERSION (${asset})…"
  curl -fL -o "$TMP_DIR/$asset" "$url" || die "échec du téléchargement : $url (la release v$VERSION existe-t-elle ?)"
  APPIMAGE_SRC="$TMP_DIR/$asset"

  # Icône (asset crypte-icon.png de la release, optionnel).
  if curl -fsSL -o "$TMP_DIR/crypte-icon.png" \
      "https://github.com/$REPO/releases/download/$TAG_DIR/crypte-icon.png" 2>/dev/null; then
    ICON_SRC="$TMP_DIR/crypte-icon.png"
  else
    warn "icône absente de la release, l'ancienne (s'il y en a une) est conservée."
  fi

  # Vérification d'intégrité si les sommes sont publiées.
  if curl -fsSL -o "$TMP_DIR/SHA256SUMS.txt" \
      "https://github.com/$REPO/releases/download/$TAG_DIR/SHA256SUMS.txt" 2>/dev/null; then
    (cd "$TMP_DIR" && sha256sum -c SHA256SUMS.txt >/dev/null) \
      || die "sommes de contrôle invalides — téléchargement avorté."
    info "Sommes de contrôle vérifiées (SHA256)."
  else
    warn "pas de SHA256SUMS.txt publié pour cette release, vérification ignorée."
  fi
}

if [ "$FROM_BUILD" = 1 ]; then
  resolve_from_build
else
  resolve_online
fi

# --- Installation -------------------------------------------------------------

info "Installation de Crypte $VERSION…"
mkdir -p "$DATA_DIR" "$BIN_DIR" "$(dirname "$DESKTOP_FILE")" "$(dirname "$ICON_FILE")"

cp "$APPIMAGE_SRC" "$INSTALLED_APPIMAGE.tmp"
chmod +x "$INSTALLED_APPIMAGE.tmp"
mv "$INSTALLED_APPIMAGE.tmp" "$INSTALLED_APPIMAGE"

if has_fuse; then
  ln -sf "$INSTALLED_APPIMAGE" "$BIN_DIR/crypte"
else
  warn "FUSE introuvable : l'AppImage sera extraite à chaque lancement (--appimage-extract-and-run)."
  cat > "$BIN_DIR/crypte" <<EOF
#!/usr/bin/env bash
# crypte — lanceur AppImage (installé par scripts/install.sh)
exec "$INSTALLED_APPIMAGE" --appimage-extract-and-run "\$@"
EOF
  chmod +x "$BIN_DIR/crypte"
fi

if [ -n "$ICON_SRC" ] && [ -f "$ICON_SRC" ]; then
  cp "$ICON_SRC" "$ICON_FILE"
fi

cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=Crypte
Comment=Gestionnaire de mots de passe local, compatible KeePass
Exec=$BIN_DIR/crypte
Icon=crypte
Terminal=false
Categories=Utility;Security;
EOF

printf '%s\n' "$VERSION" > "$VERSION_FILE"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$(dirname "$DESKTOP_FILE")" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true

info ""
info "Crypte $VERSION installé : lance « crypte » (menu des applications : Crypte)."
info "Mise à jour : relance la même commande d'installation."
