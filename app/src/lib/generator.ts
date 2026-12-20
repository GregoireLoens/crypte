import type { PasswordOptions } from "./types";

export const PASSWORD_MIN_LENGTH = 8;
export const PASSWORD_MAX_LENGTH = 64;

export const DEFAULT_PASSWORD_OPTIONS: Readonly<PasswordOptions> = Object.freeze({
  length: 20,
  lower: true,
  upper: true,
  digits: true,
  symbols: true,
  avoid_ambiguous: true,
});

/** Retourne une copie mutable : les instances ne partagent jamais leur état. */
export function defaultPasswordOptions(): PasswordOptions {
  return { ...DEFAULT_PASSWORD_OPTIONS };
}

export function hasCharacterSet(options: PasswordOptions): boolean {
  return options.lower || options.upper || options.digits || options.symbols;
}

/** Taille théorique de l’alphabet, alignée sur les alphabets du cœur Rust. */
export function passwordPoolSize(options: PasswordOptions): number {
  const lower = options.avoid_ambiguous ? 25 : 26;
  const upper = options.avoid_ambiguous ? 24 : 26;
  const digits = options.avoid_ambiguous ? 8 : 10;
  const symbols = 23;
  return (
    (options.lower ? lower : 0) +
    (options.upper ? upper : 0) +
    (options.digits ? digits : 0) +
    (options.symbols ? symbols : 0)
  );
}

/** Estimation théorique de l’alphabet, distincte du score du mot de passe réel. */
export function estimateEntropy(options: PasswordOptions): number {
  return Math.max(
    0,
    Math.round(options.length * Math.log2(Math.max(1, passwordPoolSize(options)))),
  );
}
