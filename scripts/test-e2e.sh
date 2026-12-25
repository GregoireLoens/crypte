#!/usr/bin/env bash
# E2E natif Linux : vrai binaire Tauri debug + tauri-driver + WebKitWebDriver.
#
# Ce script n'installe rien. Dépendance JS unique attendue (manuel) :
#   npm --prefix app install --save-dev --save-exact webdriver@10.2.0
# Driver Rust attendu (manuel) :
#   cargo install tauri-driver --version 2.2.0 --locked
# CI sans display (manuel, après installation de xvfb et webkit2gtk-driver) :
#   xvfb-run -a -s "-screen 0 1400x1000x24" ./scripts/test-e2e.sh
set -euo pipefail
umask 077

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/.." && pwd -P)"
APP_DIR="$ROOT_DIR/app"
RESOLVED=""
RUN_DIR=""
WORK_BASE=""

fail() {
  echo "Erreur E2E : $*" >&2
  exit 1
}

resolve_executable() {
  local candidate="$1"
  local found=""
  if [[ "$candidate" == */* ]]; then
    [[ "$candidate" == /* && -x "$candidate" ]] || return 1
    printf '%s\n' "$candidate"
    return 0
  fi
  found="$(command -v -- "$candidate" 2>/dev/null)" || return 1
  [[ "$found" == /* && -x "$found" ]] || return 1
  printf '%s\n' "$found"
}

need_command() {
  local label="$1"
  local candidate="$2"
  local hint="$3"
  if ! RESOLVED="$(resolve_executable "$candidate")"; then
    fail "$label introuvable ($candidate). $hint"
  fi
}

[[ "$(uname -s)" == "Linux" ]] || fail "ce harnais natif cible uniquement Linux."

need_command "Node.js" "node" "Installez une version compatible avec webdriver 10.2.0."
NODE_BIN="$RESOLVED"
need_command "npm" "npm" "npm est requis pour les dépendances déjà verrouillées."
NPM_BIN="$RESOLVED"
need_command "Cargo" "cargo" "Installez la toolchain Rust du projet."
CARGO_BIN="$RESOLVED"
need_command "tauri-driver" "${TAURI_DRIVER:-tauri-driver}" \
  "Installation manuelle : cargo install tauri-driver --version 2.2.0 --locked (ou TAURI_DRIVER=/chemin/absolu)."
TAURI_DRIVER_BIN="$RESOLVED"
need_command "WebKitWebDriver" "${WEBKIT_WEB_DRIVER:-WebKitWebDriver}" \
  "Installez le paquet webkit2gtk-driver de votre distribution (ou WEBKIT_WEB_DRIVER=/chemin/absolu)."
WEBKIT_DRIVER_BIN="$RESOLVED"

# Mêmes plages que le champ `engines` de webdriver 10.2.0.
if ! "$NODE_BIN" -e '
  const [major, minor, patch] = process.versions.node.split(".").map(Number);
  const atLeast = (a, b, c) => major > a || (major === a && (minor > b || (minor === b && patch >= c)));
  const supported = (major === 22 && atLeast(22, 23, 4)) ||
    (major === 24 && atLeast(24, 22, 1)) ||
    (major === 26 && atLeast(26, 12, 1));
  process.exit(supported ? 0 : 1);
'; then
  fail "Node $("$NODE_BIN" -p 'process.versions.node') est incompatible avec webdriver 10.2.0 ; utilisez Node 22.23.4+, 24.22.1+ ou 26.12.1+ dans la branche majeure correspondante."
fi

MISSING_BASE=0
MISSING_WEBDRIVER=0
[[ -x "$APP_DIR/node_modules/.bin/tauri" ]] || MISSING_BASE=1
[[ -f "$APP_DIR/node_modules/vitest/vitest.mjs" ]] || MISSING_BASE=1
[[ -f "$APP_DIR/node_modules/webdriver/package.json" ]] || MISSING_WEBDRIVER=1
if ((MISSING_BASE || MISSING_WEBDRIVER)); then
  echo "Erreur E2E : dépendances JS absentes ; aucune installation automatique ne sera tentée." >&2
  if ((MISSING_BASE)); then
    echo "  Manuel : npm --prefix \"$APP_DIR\" ci" >&2
  fi
  if ((MISSING_WEBDRIVER)); then
    echo "  Manuel : npm --prefix \"$APP_DIR\" install --save-dev --save-exact webdriver@10.2.0" >&2
  fi
  exit 1
fi

WEBDRIVER_VERSION="$(CRYPTE_WEBDRIVER_PACKAGE="$APP_DIR/node_modules/webdriver/package.json" "$NODE_BIN" -p 'require(process.env.CRYPTE_WEBDRIVER_PACKAGE).version')"
[[ "$WEBDRIVER_VERSION" == "10.2.0" ]] || fail \
  "webdriver $WEBDRIVER_VERSION détecté ; la version testée est 10.2.0. Manuel : npm --prefix \"$APP_DIR\" install --save-dev --save-exact webdriver@10.2.0"

if [[ -z "${DISPLAY:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    fail "DISPLAY absent. Relancez manuellement : xvfb-run -a -s \"-screen 0 1400x1000x24\" \"$ROOT_DIR/scripts/test-e2e.sh\""
  fi
  fail "DISPLAY et xvfb-run absents. Installez manuellement xvfb + webkit2gtk-driver, puis lancez : xvfb-run -a -s \"-screen 0 1400x1000x24\" \"$ROOT_DIR/scripts/test-e2e.sh\""
fi

if [[ -n "${CARGO_TARGET_DIR:-}" && "$CARGO_TARGET_DIR" != /* ]]; then
  CARGO_TARGET_DIR="$ROOT_DIR/$CARGO_TARGET_DIR"
fi
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target}"
mkdir -p "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR="$(cd -- "$CARGO_TARGET_DIR" && pwd -P)"
export CARGO_TARGET_DIR
APP_BINARY="$CARGO_TARGET_DIR/debug/crypte"
FIXTURE_GENERATOR="$CARGO_TARGET_DIR/debug/examples/make_e2e_vault"

# Commande incrémentale : Cargo ne recompile que si nécessaire, mais le frontend
# et le contexte Tauri restent synchronisés avec les sources courantes.
echo "Construction du binaire Tauri debug (incrémentale)…"
"$NPM_BIN" --prefix "$APP_DIR" run tauri build -- --debug --no-bundle
[[ -x "$APP_BINARY" ]] || fail "binaire debug absent après le build : $APP_BINARY"

WORK_BASE="${CRYPTE_E2E_TMPDIR:-${TMPDIR:-/tmp}}"
[[ "$WORK_BASE" == /* ]] || fail "CRYPTE_E2E_TMPDIR/TMPDIR doit être absolu."
mkdir -p "$WORK_BASE"
WORK_BASE="$(cd -- "$WORK_BASE" && pwd -P)"
RUN_DIR="$(mktemp -d "$WORK_BASE/crypte-e2e-XXXXXXXX")"

cleanup() {
  local status="$1"
  trap - EXIT INT TERM HUP QUIT
  case "$RUN_DIR" in
    "$WORK_BASE"/crypte-e2e-*)
      [[ ! -d "$RUN_DIR" ]] || rm -rf -- "$RUN_DIR"
      ;;
  esac
  exit "$status"
}
trap 'cleanup $?' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP
trap 'exit 131' QUIT

TEMPLATE_VAULT="$RUN_DIR/e2e.kdbx"
# Valeurs purement synthétiques, distinctes et jamais affichées. Elles ne sont
# pas passées en arguments et seront retirées de l'environnement driver/app.
export CRYPTE_E2E_MASTER_PASSWORD="e2e-master-synthetic-not-real"
export CRYPTE_E2E_WRONG_PASSWORD="e2e-wrong-synthetic-not-real"
export CRYPTE_E2E_ENTRY_PASSWORD="e2e-entry-synthetic-not-real"
export CRYPTE_E2E_SECOND_ENTRY_PASSWORD="e2e-second-synthetic-not-real"

"$CARGO_BIN" build --quiet --manifest-path "$ROOT_DIR/Cargo.toml" \
  -p crypte-core --example make_e2e_vault
[[ -x "$FIXTURE_GENERATOR" ]] || fail "générateur de fixture absent : $FIXTURE_GENERATOR"
"$FIXTURE_GENERATOR" "$TEMPLATE_VAULT"
chmod 600 "$TEMPLATE_VAULT"

# Isolation du processus Vitest et valeur de repli préremplie. Chaque test crée
# ensuite son propre HOME/XDG et sa propre copie du KDBX dans app/e2e/harness.ts.
export HOME="$RUN_DIR/home"
export XDG_CONFIG_HOME="$RUN_DIR/xdg-config"
export XDG_DATA_HOME="$RUN_DIR/xdg-data"
export XDG_CACHE_HOME="$RUN_DIR/xdg-cache"
export XDG_STATE_HOME="$RUN_DIR/xdg-state"
export XDG_RUNTIME_DIR="$RUN_DIR/xdg-runtime"
export TMPDIR="$RUN_DIR/tmp"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$RUN_DIR/no-dbus.sock"
export GSETTINGS_BACKEND="memory"
export GDK_BACKEND="x11"
export NO_AT_BRIDGE="1"
export NO_PROXY="127.0.0.1,localhost"
export no_proxy="127.0.0.1,localhost"
mkdir -p "$HOME" "$XDG_CONFIG_HOME/dev.crypte.app" "$XDG_DATA_HOME" \
  "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR" "$TMPDIR"
chmod 700 "$RUN_DIR" "$XDG_RUNTIME_DIR"
printf '%s' "$TEMPLATE_VAULT" > "$XDG_CONFIG_HOME/dev.crypte.app/last-vault.txt"
cat > "$XDG_CONFIG_HOME/dev.crypte.app/settings.json" <<'JSON'
{
  "clipboard_clear_seconds": 20,
  "auto_lock_minutes": 0,
  "clear_clipboard_on_lock": false
}
JSON
chmod 600 "$XDG_CONFIG_HOME/dev.crypte.app/last-vault.txt" \
  "$XDG_CONFIG_HOME/dev.crypte.app/settings.json"

export CRYPTE_E2E_APP_BINARY="$APP_BINARY"
export CRYPTE_E2E_RUN_DIR="$RUN_DIR"
export CRYPTE_E2E_TEMPLATE_VAULT="$TEMPLATE_VAULT"
export CRYPTE_E2E_TAURI_DRIVER="$TAURI_DRIVER_BIN"
export CRYPTE_E2E_WEBKIT_DRIVER="$WEBKIT_DRIVER_BIN"

"$NODE_BIN" "$APP_DIR/node_modules/vitest/vitest.mjs" run \
  --root "$APP_DIR" --config "$APP_DIR/vitest.e2e.config.ts"
