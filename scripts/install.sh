#!/usr/bin/env bash
# Crypte — installation / mise à jour / vérification / désinstallation (Linux, AppImage).
#
# Installation en une ligne :
#   curl -fsSL https://raw.githubusercontent.com/GregoireLoens/crypte/main/scripts/install.sh | bash
#
# Mise à jour : relancer exactement la même commande (no-op si déjà à jour).
# Options (via `bash -s -- <options>` après le pipe, ou en local) :
#   --update            alias explicite de l'installation de la dernière release
#   --check             compare la version installée à la dernière release, sans installer
#                       (codes de retour : 0 = à jour, 2 = mise à jour disponible, 1 = erreur)
#   --force             réinstalle, ou autorise un downgrade vers une version plus ancienne
#   --version <x.y.z>   installer une release précise (défaut : la dernière)
#   --from-build        installer l'AppImage de dist/ (clone local, aucun réseau)
#   --uninstall         supprimer Crypte (binaire, menu, icône, configuration pointée par
#                       Crypte) ; tes coffres .kdbx, où qu'ils soient, ne sont jamais touchés
set -euo pipefail

info() { printf '%s\n' "$*"; }
warn() { printf 'Avertissement : %s\n' "$*" >&2; }
die() { printf 'Erreur : %s\n' "$*" >&2; exit 1; }

[ -n "${HOME:-}" ] || die "HOME n'est pas défini, impossible de savoir où installer Crypte."

REPO="GregoireLoens/crypte"
APP_ID="dev.crypte.app"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
DATA_DIR="$DATA_HOME/crypte"
APP_CONFIG_DIR="$CONFIG_HOME/$APP_ID"
APP_DATA_DIR="$DATA_HOME/$APP_ID"
DESKTOP_FILE="$DATA_HOME/applications/$APP_ID.desktop"
ICON_FILE="$DATA_HOME/icons/hicolor/512x512/apps/crypte.png"
INSTALLED_APPIMAGE="$DATA_DIR/Crypte.AppImage"
VERSION_FILE="$DATA_DIR/version"
# Pont extension navigateur (hôte de messagerie natif + manifestes).
NATIVE_HOST_NAME="dev.crypte.bridge"
NATIVE_HOST_WRAPPER="$DATA_DIR/crypte-native-host"
CHROME_NM_DIR="$CONFIG_HOME/google-chrome/NativeMessagingHosts"
CHROMIUM_NM_DIR="$CONFIG_HOME/chromium/NativeMessagingHosts"
FIREFOX_NM_DIR="$HOME/.mozilla/native-messaging-hosts"
CHROME_EXTENSION_ID="ghnncmfhlphmnngnffeagenbhfedikfl"
FIREFOX_EXTENSION_ID="crypte@crypte.dev"

usage() {
  cat <<'EOF'
Usage : install.sh [--update] [--check] [--force] [--version <x.y.z>] [--from-build] [--uninstall]
  (défaut)        installe / met à jour vers la dernière release GitHub
  --update        idem, alias explicite
  --check         vérifie si une mise à jour existe, sans rien installer
                    codes de retour : 0 = à jour, 2 = mise à jour disponible, 1 = erreur
  --force         réinstalle même si la version est déjà en place,
                    ou autorise un downgrade vers une version plus ancienne
  --version <v>   installe la release <v> (ex. 0.1.0) au lieu de la dernière
  --from-build    installe l'AppImage de dist/ du clone local (sans réseau)
  --uninstall     désinstalle Crypte (tes coffres .kdbx ne sont jamais touchés)
EOF
}

VERSION_OVERRIDE=""
FORCE=0
FROM_BUILD=0
UNINSTALL=0
CHECK_ONLY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --force|-f) FORCE=1 ;;
    --update|-u) ;; # même comportement que le défaut : installer la dernière release
    --check) CHECK_ONLY=1 ;;
    --from-build) FROM_BUILD=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --version) shift; [ $# -gt 0 ] || die "--version requiert un numéro (ex. 0.1.0)"; VERSION_OVERRIDE="$1" ;;
    --version=*) VERSION_OVERRIDE="${1#--version=}" ;;
    -h|--help) usage; exit 0 ;;
    *) die "option inconnue : $1 (voir --help)" ;;
  esac
  shift
done

[ "$(uname -s)" = "Linux" ] \
  || die "ce script installe l'AppImage Linux : lance-le sous Linux (build natif via « make build », voir README)."

installed_version() {
  [ -f "$VERSION_FILE" ] && cat "$VERSION_FILE" || true
}

# version_cmp <a> <b> : 0 si a == b, 1 si a < b, 2 si a > b (comparaison numérique
# par composant, suffixes type « -beta » ignorés). À appeler via cmp_versions.
version_cmp() {
  local a="${1#v}" b="${2#v}" i na nb
  local -a pa pb
  IFS='.' read -r -a pa <<< "$a"
  IFS='.' read -r -a pb <<< "$b"
  for i in 0 1 2 3 4 5 6 7 8 9; do
    na="${pa[i]:-0}"; nb="${pb[i]:-0}"
    na="${na%%[!0-9]*}"; nb="${nb%%[!0-9]*}"
    [ -n "$na" ] || na=0
    [ -n "$nb" ] || nb=0
    if [ "$((10#$na))" -lt "$((10#$nb))" ]; then return 1; fi
    if [ "$((10#$na))" -gt "$((10#$nb))" ]; then return 2; fi
  done
  return 0
}

# cmp_versions <a> <b> : affiche 0, 1 ou 2 (voir version_cmp), sans déclencher « set -e ».
cmp_versions() {
  local c=0
  version_cmp "$1" "$2" || c=$?
  printf '%s' "$c"
}

has_fuse() {
  [ -e /dev/fuse ] && { command -v fusermount3 >/dev/null 2>&1 || command -v fusermount >/dev/null 2>&1; }
}

refresh_desktop_db() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$(dirname "$DESKTOP_FILE")" >/dev/null 2>&1 || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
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
  # Pont navigateur : manifestes de messagerie native installés pour
  # Chrome/Chromium et Firefox (le lanceur vit dans $DATA_DIR, supprimé plus bas).
  rm -f "$NATIVE_HOST_WRAPPER" \
        "$CHROME_NM_DIR/$NATIVE_HOST_NAME.json" \
        "$CHROMIUM_NM_DIR/$NATIVE_HOST_NAME.json" \
        "$FIREFOX_NM_DIR/$NATIVE_HOST_NAME.json"
  # Dossier d'installation + dossiers d'état de l'app (identifiés par l'APP_ID Tauri :
  # dernier coffre mémorisé, données du WebView…). Tes coffres .kdbx vivent où tu les
  # as créés, hors de ces dossiers : ils ne sont jamais supprimés.
  rm -rf "$DATA_DIR" "$APP_CONFIG_DIR" "$APP_DATA_DIR"
  refresh_desktop_db
  info "Crypte désinstallé ($BIN_DIR/crypte, entrée de menu, icône, configuration et pont navigateur supprimés)."
  info "Tes coffres .kdbx ne sont jamais touchés par ce script."
}

if [ "$UNINSTALL" = 1 ]; then
  uninstall
  exit 0
fi

# --- Résolution de la version cible (release GitHub ou build local) ------------

VERSION=""
ARCH=""
APPIMAGE_SRC=""
ICON_SRC=""

require_curl() {
  command -v curl >/dev/null 2>&1 \
    || die "curl introuvable : installe-le (ex. sudo apt install curl) puis relance la commande."
}

resolve_from_build() {
  local root="" candidate
  # À côté de ce script (clone local) ou dans le répertoire courant.
  candidate="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." 2>/dev/null && pwd || true)"
  for root in "$candidate" "$PWD"; do
    if [ -n "$root" ] && compgen -G "$root/dist/*.AppImage" >/dev/null; then
      APPIMAGE_SRC="$(ls -t "$root"/dist/*.AppImage | head -n 1)"
      VERSION="$(basename "$APPIMAGE_SRC" | sed -n 's/^Crypte_\([0-9][0-9A-Za-z.-]*\)_.*\.AppImage$/\1/p')"
      [ -n "$VERSION" ] || die "version illisible dans le nom : $(basename "$APPIMAGE_SRC")"
      if [ -f "$root/app/src-tauri/icons/icon.png" ]; then
        ICON_SRC="$root/app/src-tauri/icons/icon.png"
      fi
      return 0
    fi
  done
  die "aucun dist/*.AppImage trouvé (lance 'make build' dans un clone, ou utilise l'installation en ligne)."
}

# Ne fait que déterminer VERSION (aucun téléchargement de l'AppImage) : permet au
# mode --check et aux gardes (déjà à jour / downgrade) de s'arrêter avant de
# télécharger ~100 Mo pour rien.
resolve_version_online() {
  local tag
  require_curl
  case "$(uname -m)" in
    x86_64|amd64) ARCH="amd64" ;;
    *) die "pas de release pour cette architecture ($(uname -m)) : seuls les builds amd64 sont publiés." ;;
  esac

  if [ -n "$VERSION_OVERRIDE" ]; then
    VERSION="${VERSION_OVERRIDE#v}"
    printf '%s' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([-.+][0-9A-Za-z.-]+)?$' \
      || die "format de version invalide : « $VERSION_OVERRIDE » (ex. 0.1.0)"
  else
    tag="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
      | grep -o '"tag_name": *"[^"]*"' | head -n 1 | sed 's/.*"\([^"]*\)"$/\1/' || true)"
    [ -n "$tag" ] || die "version la plus récente introuvable via l'API GitHub (réseau indisponible ?)."
    VERSION="${tag#v}"
  fi
}

if [ "$FROM_BUILD" = 1 ]; then
  resolve_from_build
else
  resolve_version_online
fi

# --- Mode vérification ----------------------------------------------------------

if [ "$CHECK_ONLY" = 1 ]; then
  installed="$(installed_version)"
  if [ -z "$installed" ]; then
    info "Crypte n'est pas encore installé (dernière version disponible : $VERSION) — lance l'installation pour l'installer."
    exit 2
  fi
  case "$(cmp_versions "$installed" "$VERSION")" in
    0) info "Crypte $installed est à jour."; exit 0 ;;
    1) info "Mise à jour disponible : $installed → $VERSION (relance la commande d'installation pour mettre à jour)."; exit 2 ;;
    2) info "La version installée ($installed) est plus récente que $VERSION — rien à faire."; exit 0 ;;
  esac
fi

# --- Gardes : déjà à jour / downgrade --------------------------------------------

installed="$(installed_version)"
if [ -n "$installed" ]; then
  case "$(cmp_versions "$installed" "$VERSION")" in
    0)
      if [ "$FORCE" = 0 ]; then
        info "Crypte $VERSION est déjà installé — rien à faire (relance avec --force pour réinstaller)."
        exit 0
      fi
      ;;
    2)
      [ "$FORCE" = 1 ] \
        || die "la version installée ($installed) est plus récente que $VERSION : downgrade refusé (relance avec --force pour forcer)."
      warn "downgrade forcé : $installed → $VERSION."
      ;;
  esac
fi

# --- Téléchargement (release en ligne uniquement) --------------------------------

TMP_DIR=""
# Toujours retourner un statut 0 : en mode --from-build TMP_DIR reste vide, et un
# statut non nul ici contaminerait le code de sortie du script (vu comme un échec
# alors que l'installation a réussi).
cleanup() { if [ -n "$TMP_DIR" ]; then rm -rf "$TMP_DIR" || true; fi; }
trap cleanup EXIT

download_online() {
  local asset="Crypte_${VERSION}_${ARCH}.AppImage"
  local tag_dir="v$VERSION"
  TMP_DIR="$(mktemp -d)"
  info "Téléchargement de Crypte $VERSION (${asset})…"
  curl -fL -o "$TMP_DIR/$asset" "https://github.com/$REPO/releases/download/$tag_dir/$asset" \
    || die "échec du téléchargement : la release v$VERSION existe-t-elle ?"

  # Icône (asset crypte-icon.png de la release, optionnel).
  if curl -fsSL -o "$TMP_DIR/crypte-icon.png" \
      "https://github.com/$REPO/releases/download/$tag_dir/crypte-icon.png" 2>/dev/null; then
    ICON_SRC="$TMP_DIR/crypte-icon.png"
  else
    warn "icône absente de la release, l'ancienne (s'il y en a une) est conservée."
  fi

  # Vérification d'intégrité si les sommes sont publiées. On ne vérifie que la
  # ligne de l'AppImage : l'icône est optionnelle (son absence ne doit pas
  # faire échouer une installation par ailleurs valide).
  if curl -fsSL -o "$TMP_DIR/SHA256SUMS.txt" \
      "https://github.com/$REPO/releases/download/$tag_dir/SHA256SUMS.txt" 2>/dev/null; then
    command -v sha256sum >/dev/null 2>&1 \
      || die "sha256sum introuvable : installe coreutils pour vérifier le téléchargement."
    if grep " $asset\$" "$TMP_DIR/SHA256SUMS.txt" > "$TMP_DIR/appimage.sha256" && [ -s "$TMP_DIR/appimage.sha256" ]; then
      (cd "$TMP_DIR" && sha256sum -c appimage.sha256 >/dev/null) \
        || die "sommes de contrôle invalides — téléchargement avorté, rien n'a été installé."
      info "Somme de contrôle vérifiée (SHA-256)."
    else
      die "$asset absent de SHA256SUMS.txt — téléchargement avorté."
    fi
  else
    warn "pas de SHA256SUMS.txt publié pour cette release, vérification ignorée."
  fi
  APPIMAGE_SRC="$TMP_DIR/$asset"
}

if [ "$FROM_BUILD" = 0 ]; then
  download_online
fi

# --- Installation -----------------------------------------------------------------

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

# Pont extension navigateur : hôte de messagerie natif + manifestes.
install_native_host() {
  if has_fuse; then
    cat > "$NATIVE_HOST_WRAPPER" <<EOF
#!/usr/bin/env bash
# crypte-native-host — pont de messagerie native (installé par scripts/install.sh)
export CRYPTE_APPIMAGE="$INSTALLED_APPIMAGE"
exec "$INSTALLED_APPIMAGE" --native-host "\$@"
EOF
  else
    cat > "$NATIVE_HOST_WRAPPER" <<EOF
#!/usr/bin/env bash
# crypte-native-host — pont de messagerie native (installé par scripts/install.sh)
export CRYPTE_APPIMAGE="$INSTALLED_APPIMAGE"
exec "$INSTALLED_APPIMAGE" --appimage-extract-and-run --native-host "\$@"
EOF
  fi
  chmod +x "$NATIVE_HOST_WRAPPER"

  local manifest
  manifest="$(printf '{\n  "name": "%s",\n  "description": "Crypte — pont local pour l extension navigateur (aucun acces reseau)",\n  "path": "%s",\n  "type": "stdio",\n  "allowed_origins": ["chrome-extension://%s/"]\n}\n' \
    "$NATIVE_HOST_NAME" "$NATIVE_HOST_WRAPPER" "$CHROME_EXTENSION_ID")"
  for dir in "$CHROME_NM_DIR" "$CHROMIUM_NM_DIR"; do
    mkdir -p "$dir"
    printf '%s\n' "$manifest" > "$dir/$NATIVE_HOST_NAME.json"
  done

  mkdir -p "$FIREFOX_NM_DIR"
  printf '{\n  "name": "%s",\n  "description": "Crypte — pont local pour l extension navigateur (aucun acces reseau)",\n  "path": "%s",\n  "type": "stdio",\n  "allowed_extensions": ["%s"]\n}\n' \
    "$NATIVE_HOST_NAME" "$NATIVE_HOST_WRAPPER" "$FIREFOX_EXTENSION_ID" \
    > "$FIREFOX_NM_DIR/$NATIVE_HOST_NAME.json"
}
install_native_host

if [ -n "$ICON_SRC" ] && [ -f "$ICON_SRC" ]; then
  cp "$ICON_SRC" "$ICON_FILE"
fi

cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=Crypte
Comment=Gestionnaire de mots de passe local, compatible KeePass
Exec="$BIN_DIR/crypte"
Icon=crypte
Terminal=false
Categories=Utility;Security;
EOF

printf '%s\n' "$VERSION" > "$VERSION_FILE"

refresh_desktop_db

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) warn "$BIN_DIR n'est pas dans ton PATH : ajoute « export PATH=\"$BIN_DIR:\$PATH\" » à ton ~/.bashrc, ou lance directement $BIN_DIR/crypte." ;;
esac

info ""
info "Crypte $VERSION installé : lance « crypte » (menu des applications : Crypte)."
info "Mise à jour : relance la même commande d'installation (ou ajoute --check pour vérifier sans installer)."
info "Extension navigateur : pont Chrome/Chromium et Firefox installé ; chargez le zip Chrome/Firefox joint à la release."
