#!/usr/bin/env bash
# Tests sandbox de scripts/install.sh — aucun réseau, aucun effet hors d'un
# répertoire temporaire :
#   - un clone factice (scripts/, dist/, icône) pour le mode --from-build,
#   - un faux « curl » en tête de PATH qui simule l'API GitHub et les
#     téléchargements de release (AppImage, icône, SHA256SUMS.txt),
#   - un HOME temporaire pour tout ce qui s'installe.
# Lancer : ./scripts/test-install.sh   (ou : make test-install)
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

CLONE="$TMP/clone"
HOME_T="$TMP/home"
SRC="$TMP/fake-release-src"   # contenus servis par le faux curl
FAKEBIN="$TMP/fakebin"
mkdir -p "$CLONE/scripts" "$CLONE/app/src-tauri/icons" "$HOME_T" "$SRC" "$FAKEBIN"
cp "$ROOT/scripts/install.sh" "$CLONE/scripts/install.sh"
cp "$ROOT/app/src-tauri/icons/icon.png" "$CLONE/app/src-tauri/icons/icon.png"
printf 'PNG-ICON' > "$SRC/crypte-icon.png"

# --- Faux curl --------------------------------------------------------------------
cat > "$FAKEBIN/curl" <<'EOF'
#!/usr/bin/env bash
out=""; url=""
while [ $# -gt 0 ]; do
  case "$1" in
    -o) out="$2"; shift 2 ;;
    -o*) out="${1#-o}"; shift ;;
    -*) shift ;;
    *) url="$1"; shift ;;
  esac
done
src="${FAKE_SRC_DIR:?FAKE_SRC_DIR manquant}"
ver="$(printf '%s' "$url" | sed -n 's#.*/download/v\([^/]*\)/.*#\1#p')"
case "$url" in
  *api.github.com*)
    printf '{"tag_name":"v%s"}\n' "${FAKE_LATEST:?FAKE_LATEST manquant}"
    ;;
  *SHA256SUMS.txt*)
    [ "${FAKE_NO_SUMS:-0}" = 1 ] && exit 22
    ( cd "$src" && sha256sum "Crypte_${ver}_amd64.AppImage" crypte-icon.png ) > "$out"
    ;;
  *crypte-icon.png*)
    [ "${FAKE_FAIL_ICON:-0}" = 1 ] && exit 22
    cp "$src/crypte-icon.png" "$out"
    ;;
  *.AppImage*)
    if [ "${FAKE_CORRUPT:-0}" = 1 ]; then
      printf 'CONTENU-CORROMPU' > "$out"
    else
      cp "$src/appimage-$ver" "$out"
    fi
    ;;
  *) exit 22 ;;
esac
EOF
chmod +x "$FAKEBIN/curl"

# Prépare une fausse release téléchargeable : contenus « propres » pour <ver>.
make_fake_release() {
  local ver="$1" content="$2"
  printf '%s' "$content" > "$SRC/appimage-$ver"
  printf '%s' "$content" > "$SRC/Crypte_${ver}_amd64.AppImage"
}

# Installe une fausse AppImage dans dist/ du clone (mode --from-build).
put_dist() {
  local ver="$1" content="$2"
  rm -f "$CLONE"/dist/*.AppImage
  mkdir -p "$CLONE/dist"
  printf '%s' "$content" > "$CLONE/dist/Crypte_${ver}_amd64.AppImage"
}

# Lance install.sh du clone factice, HOME sandboxé, faux curl en tête de PATH.
# Capture stdout+stderr dans OUT, code de retour dans ST.
run_inst() {
  OUT="$(
    (
      export HOME="$HOME_T"
      export XDG_DATA_HOME="$HOME_T/.local/share"
      export XDG_CONFIG_HOME="$HOME_T/.config"
      export XDG_BIN_HOME=""
      export PATH="$FAKEBIN:$PATH"
      export FAKE_SRC_DIR="$SRC"
      export FAKE_LATEST="${FAKE_LATEST:-9.9.10}"
      export FAKE_CORRUPT="${FAKE_CORRUPT:-0}"
      export FAKE_FAIL_ICON="${FAKE_FAIL_ICON:-0}"
      export FAKE_NO_SUMS="${FAKE_NO_SUMS:-0}"
      bash "$CLONE/scripts/install.sh" "$@"
    ) 2>&1
  )" && ST=0 || ST=$?
}

# --- Petites assertions ------------------------------------------------------------
FAILURES=0
check() { # check <libellé> <condition...>
  local label="$1"; shift
  if "$@" >/dev/null 2>&1; then
    printf 'ok      %s\n' "$label"
  else
    printf 'ÉCHEC   %s\n' "$label"
    FAILURES=$((FAILURES + 1))
  fi
}
st_is() { [ "$ST" = "$1" ]; }
out_contains() { case "$OUT" in *"$1"*) return 0 ;; *) return 1 ;; esac; }
version_is() { [ "$(cat "$HOME_T/.local/share/crypte/version" 2>/dev/null)" = "$1" ]; }
appimage_is() { [ "$(cat "$HOME_T/.local/share/crypte/Crypte.AppImage" 2>/dev/null)" = "$1" ]; }

BIN="$HOME_T/.local/bin/crypte"
DESKTOP_FILE="$HOME_T/.local/share/applications/dev.crypte.app.desktop"
ICON_FILE="$HOME_T/.local/share/icons/hicolor/512x512/apps/crypte.png"

echo "== --help =="
run_inst --help
check "exit 0" st_is 0
check "mentionne --check" out_contains "--check"

echo "== Installation --from-build (9.9.9) =="
put_dist 9.9.9 "FAKE-APPIMAGE-9.9.9"
run_inst --from-build
check "exit 0" st_is 0
check "version installée = 9.9.9" version_is 9.9.9
check "AppImage copiée" appimage_is "FAKE-APPIMAGE-9.9.9"
check "commande crypte exécutable" test -x "$BIN"
check "entrée de menu créée" test -f "$DESKTOP_FILE"
check "entrée de menu = Crypte" grep -q "^Name=Crypte$" "$DESKTOP_FILE"
check "icône installée" test -f "$ICON_FILE"
NATIVE_WRAPPER="$HOME_T/.local/share/crypte/crypte-native-host"
CHROME_NM="$HOME_T/.config/google-chrome/NativeMessagingHosts/dev.crypte.bridge.json"
CHROMIUM_NM="$HOME_T/.config/chromium/NativeMessagingHosts/dev.crypte.bridge.json"
FIREFOX_NM="$HOME_T/.mozilla/native-messaging-hosts/dev.crypte.bridge.json"
check "lanceur hôte natif installé et exécutable" test -x "$NATIVE_WRAPPER"
check "lanceur hôte natif pointe vers l'AppImage" grep -q "exec .*Crypte.AppImage.*--native-host" "$NATIVE_WRAPPER"
check "manifeste Chrome natif créé" test -f "$CHROME_NM"
check "manifeste Chrome : ID d'extension stable" grep -q "chrome-extension://ghnncmfhlphmnngnffeagenbhfedikfl/" "$CHROME_NM"
check "manifeste Chromium natif créé" test -f "$CHROMIUM_NM"
check "manifeste Chrome : hôte stdio" grep -q '"type": "stdio"' "$CHROME_NM"
check "manifeste Firefox natif créé" test -f "$FIREFOX_NM"
check "manifeste Firefox : add-on autorisé" grep -q '"crypte@crypte.dev"' "$FIREFOX_NM"
check "manifeste Firefox : chemin hôte natif" grep -q "crypte-native-host" "$FIREFOX_NM"

echo "== Re-run --from-build : no-op =="
run_inst --from-build
check "exit 0" st_is 0
check "message déjà installé" out_contains "déjà installé"

echo "== Downgrade refusé sans --force, accepté avec =="
put_dist 9.9.8 "FAKE-APPIMAGE-9.9.8"
run_inst --from-build
check "exit ≠ 0" test "$ST" != 0
check "message downgrade" out_contains "downgrade refusé"
check "version toujours 9.9.9" version_is 9.9.9
run_inst --from-build --force
check "exit 0 avec --force" st_is 0
check "version = 9.9.8" version_is 9.9.8

echo "== Mise à jour en ligne (9.9.8 → 9.9.10) via faux curl =="
make_fake_release 9.9.10 "FAKE-ONLINE-9.9.10"
FAKE_LATEST=9.9.10 run_inst
check "exit 0" st_is 0
check "version = 9.9.10" version_is 9.9.10
check "AppImage en ligne installée" appimage_is "FAKE-ONLINE-9.9.10"
check "somme vérifiée" out_contains "Somme de contrôle vérifiée"

echo "== --check : à jour (exit 0) puis màj disponible (exit 2) =="
FAKE_LATEST=9.9.10 run_inst --check
check "exit 0 à jour" st_is 0
check "message à jour" out_contains "est à jour"
FAKE_LATEST=9.9.11 run_inst --check
check "exit 2 màj disponible" st_is 2
check "message màj disponible" out_contains "Mise à jour disponible"

echo "== Téléchargement corrompu : somme rejetée, installation intacte =="
make_fake_release 9.9.12 "FAKE-ONLINE-9.9.12"
FAKE_LATEST=9.9.12 FAKE_CORRUPT=1 run_inst
check "exit ≠ 0" test "$ST" != 0
check "message sommes invalides" out_contains "sommes de contrôle invalides"
check "version toujours 9.9.10" version_is 9.9.10
check "AppImage toujours 9.9.10" appimage_is "FAKE-ONLINE-9.9.10"

echo "== Icône absente de la release : l'installation réussit quand même =="
FAKE_LATEST=9.9.12 FAKE_FAIL_ICON=1 run_inst
check "exit 0" st_is 0
check "version = 9.9.12" version_is 9.9.12
check "avertissement icône" out_contains "icône absente"

echo "== Downgrade en ligne refusé (--version explicite) =="
FAKE_LATEST=9.9.12 run_inst --version 9.9.11
check "exit ≠ 0" test "$ST" != 0
check "message downgrade" out_contains "downgrade refusé"
check "version toujours 9.9.12" version_is 9.9.12

echo "== Version invalide rejetée =="
run_inst --version abc
check "exit ≠ 0" test "$ST" != 0
check "message format" out_contains "format de version invalide"

echo "== Désinstallation : tout Crypte part, le coffre reste =="
mkdir -p "$HOME_T/.config/dev.crypte.app"
printf '%s' "$TMP/coffre.kdbx" > "$HOME_T/.config/dev.crypte.app/last-vault.txt"
printf 'SECRET' > "$TMP/coffre.kdbx"
run_inst --uninstall
check "exit 0" st_is 0
check "binaire supprimé" test ! -e "$BIN"
check "entrée de menu supprimée" test ! -f "$DESKTOP_FILE"
check "icône supprimée" test ! -f "$ICON_FILE"
check "dossier d'installation supprimé" test ! -d "$HOME_T/.local/share/crypte"
check "config app supprimée" test ! -d "$HOME_T/.config/dev.crypte.app"
check "manifeste Chrome natif supprimé" test ! -f "$CHROME_NM"
check "manifeste Chromium natif supprimé" test ! -f "$CHROMIUM_NM"
check "manifeste Firefox natif supprimé" test ! -f "$FIREFOX_NM"
check "coffre .kdbx intact" test "$(cat "$TMP/coffre.kdbx")" = "SECRET"

echo "== Désinstallation : un binaire étranger n'est pas touché =="
mkdir -p "$HOME_T/.local/bin"
printf 'PAS A MOI\n' > "$BIN"
run_inst --uninstall
check "exit 0" st_is 0
check "binaire étranger conservé" test "$(cat "$BIN")" = "PAS A MOI"
check "avertissement émis" out_contains "ne vient pas de ce script"

echo
if [ "$FAILURES" = 0 ]; then
  echo "Tous les tests passent."
else
  echo "$FAILURES échec(s) — voir ci-dessus."
  exit 1
fi
