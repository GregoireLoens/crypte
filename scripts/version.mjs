#!/usr/bin/env node
// Vérifie ou met à jour les versions de Crypte sans éditer Cargo.lock à la main.

import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const rootUrl = new URL("../", import.meta.url);
const root = fileURLToPath(rootUrl);
const read = (path) => readFileSync(new URL(path, rootUrl), "utf8");
const write = (path, content) => writeFileSync(new URL(path, rootUrl), content);
const semver = /^\d+\.\d+\.\d+$/;

function cargoLockVersion(name) {
  const blocks = read("Cargo.lock").split("[[package]]");
  const block = blocks.find((candidate) =>
    new RegExp(`\\bname = "${name}"`).test(candidate),
  );
  return block?.match(/^version = "([^"]+)"/m)?.[1];
}

function versions() {
  const workspace = read("Cargo.toml").match(
    /\[workspace\.package\]([\s\S]*?)(?=\n\[|$)/,
  )?.[1];
  const pkg = JSON.parse(read("app/package.json"));
  const lock = JSON.parse(read("app/package-lock.json"));
  const tauri = JSON.parse(read("app/src-tauri/tauri.conf.json"));
  return {
    "Cargo.toml": workspace?.match(/^version = "([^"]+)"/m)?.[1],
    "app/package.json": pkg.version,
    "app/package-lock.json (racine)": lock.version,
    'app/package-lock.json (packages[""])': lock.packages?.[""]?.version,
    "app/src-tauri/tauri.conf.json": tauri.version,
    "Cargo.lock (crypte-app)": cargoLockVersion("crypte-app"),
    "Cargo.lock (crypte-core)": cargoLockVersion("crypte-core"),
  };
}

function check(expected) {
  if (expected && !semver.test(expected)) {
    throw new Error(`Version invalide : ${expected}`);
  }
  const found = versions();
  const missing = Object.entries(found)
    .filter(([, version]) => !version)
    .map(([name]) => name);
  if (missing.length > 0) {
    throw new Error(`Version absente dans : ${missing.join(", ")}`);
  }

  const distinct = [...new Set(Object.values(found))];
  if (distinct.length !== 1 || (expected && distinct[0] !== expected)) {
    const details = Object.entries(found)
      .map(([name, version]) => `  ${name}: ${version}`)
      .join("\n");
    throw new Error(
      `Versions divergent${expected ? ` de ${expected}` : ""} :\n${details}`,
    );
  }
  console.log(
    `Versions synchronisées : ${distinct[0]} (${Object.keys(found).length} emplacements)`,
  );
}

function replaceFirst(path, pattern, version) {
  const content = read(path);
  if (!pattern.test(content)) {
    throw new Error(`Champ de version introuvable dans ${path}`);
  }
  write(path, content.replace(pattern, `$1${version}$2`));
}

function set(version) {
  if (!semver.test(version)) {
    throw new Error(`Version invalide : ${version}`);
  }
  replaceFirst(
    "Cargo.toml",
    /(\[workspace\.package\][\s\S]*?^version = ")[^"]+(")/m,
    version,
  );
  replaceFirst("app/package.json", /("version": ")[^"]+(")/, version);
  replaceFirst(
    "app/src-tauri/tauri.conf.json",
    /("version": ")[^"]+(")/,
    version,
  );

  const lockPath = "app/package-lock.json";
  const lock = JSON.parse(read(lockPath));
  lock.version = version;
  if (!lock.packages?.[""]) {
    throw new Error('Entrée packages[""] absente du package-lock');
  }
  lock.packages[""].version = version;
  write(lockPath, `${JSON.stringify(lock, null, 2)}\n`);

  // Cargo est le seul à modifier Cargo.lock.
  const cargo = spawnSync("cargo", ["check", "--workspace"], {
    cwd: root,
    stdio: "inherit",
  });
  if (cargo.error) throw cargo.error;
  if (cargo.status !== 0) {
    throw new Error(`cargo check a échoué (${cargo.status})`);
  }
  check(version);
}

try {
  const [command, version] = process.argv.slice(2);
  if (command === "check") {
    check(version);
  } else if (command === "set") {
    if (!version) throw new Error("Usage : node scripts/version.mjs set X.Y.Z");
    set(version);
  } else {
    throw new Error(
      "Usage : node scripts/version.mjs check [X.Y.Z] | set X.Y.Z",
    );
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
}
