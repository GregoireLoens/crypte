#!/usr/bin/env bash
# Contrôles de sécurité automatisés de Crypte.
#
# 1. cargo audit        — vulnérabilités connues (base RustSec)
# 2. cargo deny check   — avis, licences, bans, sources (politique deny.toml)
# 3. npm audit         — vulnérabilités hautes/critiques des dépendances JS
# 4. tests de sécurité  — confidentialité au repos, intégrité, permissions,
#                         en-têtes KDBX malformés/KDF démesurés (tests/security.rs)
# 5. interop KeePassXC  — si keepassxc-cli est disponible (ou KEEPASSXC_CLI)
#
# Prérequis :
#   cargo install --locked cargo-audit cargo-deny
#   Node.js 22 + npm pour npm audit
#   (optionnel) keepassxc-cli, rustup toolchain nightly + cargo-fuzz pour `make fuzz`
set -euo pipefail

cd "$(dirname "$0")/.."

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "Erreur : $1 introuvable. Installation : $2" >&2
    exit 1
  }
}

need cargo "https://rustup.rs"
need cargo-audit "cargo install --locked cargo-audit"
need cargo-deny "cargo install --locked cargo-deny"
need npm "Node.js 22 + npm (https://nodejs.org)"

echo "== cargo audit (RustSec) =="
cargo audit

echo "== cargo deny check (politique deny.toml) =="
cargo deny check

echo "== npm audit (vulnérabilités hautes et critiques) =="
npm --prefix app audit --audit-level=high

echo "== tests de sécurité crypte-core =="
cargo test -p crypte-core --test security

CLI="${KEEPASSXC_CLI:-keepassxc-cli}"
if command -v "$CLI" >/dev/null 2>&1 || [ -x "$CLI" ]; then
  echo "== interopérabilité KDBX avec KeePassXC =="
  KEEPASSXC_CLI="$CLI" ./scripts/test-interop.sh
else
  echo "== interopérabilité KeePassXC : ignorée (keepassxc-cli absent) =="
fi

echo "Contrôles de sécurité terminés avec succès."
