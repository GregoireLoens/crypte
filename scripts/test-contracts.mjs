#!/usr/bin/env node
// Contrats statiques entre commandes Tauri, enveloppes TS et codes d'erreur.

import { readFileSync } from "node:fs";

const rootUrl = new URL("../", import.meta.url);
const read = (path) => readFileSync(new URL(path, rootUrl), "utf8");
const unique = (values) => [...new Set(values)].sort();
const duplicates = (values) =>
  unique(values.filter((value, index) => values.indexOf(value) !== index));

function compare(label, left, right) {
  const missing = unique(right.filter((value) => !left.includes(value)));
  const extra = unique(left.filter((value) => !right.includes(value)));
  if (missing.length > 0 || extra.length > 0) {
    throw new Error(
      `${label} divergent\n  absents à gauche : ${missing.join(", ") || "aucun"}\n  absents à droite : ${extra.join(", ") || "aucun"}`,
    );
  }
}

try {
  const lib = read("app/src-tauri/src/lib.rs");
  const api = read("app/src/lib/api.ts");
  const marker = "invoke_handler(tauri::generate_handler![";
  const start = lib.indexOf(marker);
  if (start < 0) throw new Error("generate_handler! introuvable");
  const handlerBlock = lib.slice(start + marker.length).split("])")[0];
  const rustCommands = [...handlerBlock.matchAll(/^\s*([a-z][a-z0-9_]*),?\s*$/gm)].map(
    (match) => match[1],
  );
  const tsCommands = [...api.matchAll(/\bcall<[^>]+>\(\s*"([a-z][a-z0-9_]*)"/g)].map(
    (match) => match[1],
  );

  if (duplicates(rustCommands).length > 0 || duplicates(tsCommands).length > 0) {
    throw new Error(
      `Commandes dupliquées : ${[...duplicates(rustCommands), ...duplicates(tsCommands)].join(", ")}`,
    );
  }
  compare("Commandes Rust/TS", unique(rustCommands), unique(tsCommands));
  const directInvokes = api.match(/\binvoke</g) ?? [];
  if (directInvokes.length !== 1) {
    throw new Error(
      `Les enveloppes doivent toutes passer par call() ; invoke< apparaît ${directInvokes.length} fois`,
    );
  }
  if (lib.includes("Result<T, String>")) {
    throw new Error("CmdResult utilise encore Result<T, String>");
  }

  const errorRs = read("app/src-tauri/src/error.rs");
  const enumBlock = errorRs.match(
    /pub enum CommandErrorCode\s*\{([\s\S]*?)\}/,
  )?.[1];
  if (!enumBlock) throw new Error("CommandErrorCode introuvable");
  const camelToSnake = (value) =>
    value.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
  const rustCodes = [...enumBlock.matchAll(/^\s*([A-Z][A-Za-z0-9]*),?\s*$/gm)].map(
    (match) => camelToSnake(match[1]),
  );
  const errorsTs = read("app/src/lib/errors.ts");
  const codesBlock = errorsTs.match(
    /COMMAND_ERROR_CODES = \[([\s\S]*?)\] as const/,
  )?.[1];
  if (!codesBlock) throw new Error("COMMAND_ERROR_CODES introuvable");
  const tsCodes = [...codesBlock.matchAll(/"([a-z][a-z0-9_]*)"/g)].map(
    (match) => match[1],
  );
  compare("Codes d'erreur Rust/TS", unique(rustCodes), unique(tsCodes));

  console.log(
    `Contrat IPC : ${rustCommands.length} commandes et ${rustCodes.length} codes d'erreur synchronisés`,
  );
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
