#!/usr/bin/env bash
# Fuzzing KDBX (cargo-fuzz + libFuzzer) — détecte panics et comportements
# inattendus sur des fichiers malformés.
#
# Prérequis : toolchain nightly + cargo-fuzz :
#   rustup toolchain install nightly --profile minimal
#   cargo install --locked cargo-fuzz
#
# Usage : ./scripts/fuzz.sh [cible] [durée_en_secondes]
# Variables : FUZZ_SECONDS (défaut 60), FUZZ_TARGET (défaut fuzz_kdbx_open).
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET="${1:-${FUZZ_TARGET:-fuzz_kdbx_open}}"
SECONDS_TO_RUN="${2:-${FUZZ_SECONDS:-60}}"

command -v cargo >/dev/null 2>&1 || { echo "Erreur : cargo introuvable." >&2; exit 1; }
rustup toolchain list 2>/dev/null | grep -q '^nightly' || {
  echo "Erreur : toolchain nightly requise (rustup toolchain install nightly --profile minimal)." >&2
  exit 1
}
cargo +nightly fuzz --version >/dev/null 2>&1 || {
  echo "Erreur : cargo-fuzz requise (cargo install --locked cargo-fuzz)." >&2
  exit 1
}

# Graine à KDF volontairement faible : le parseur doit être fuzzé vite.
CORPUS="fuzz/corpus/$TARGET"
mkdir -p "$CORPUS"
if [ ! -f "$CORPUS/seed.kdbx" ]; then
  cargo run -q -p crypte-core --example make_fuzz_seed -- "$CORPUS/seed.kdbx" >/dev/null
fi

echo "Fuzzing $TARGET pendant ${SECONDS_TO_RUN}s…"
cargo +nightly fuzz run "$TARGET" -- \
  -max_total_time="$SECONDS_TO_RUN" \
  -rss_limit_mb=2048 \
  -timeout=10
