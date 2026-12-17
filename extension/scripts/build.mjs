#!/usr/bin/env node
// Compile l'extension (TypeScript sans bundler) et assemble les variantes
// Chrome et Firefox dans extension/dist/. Aucune dépendance réseau : seul le
// compilateur TypeScript de app/node_modules est utilisé.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const extensionDir = path.resolve(scriptDir, "..");
const rootDir = path.resolve(extensionDir, "..");

function readVersion() {
  if (process.env.CRYPTE_VERSION) return process.env.CRYPTE_VERSION.trim();
  const cargo = fs.readFileSync(path.join(rootDir, "Cargo.toml"), "utf8");
  const section = cargo.match(/\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/);
  const version = section && section[1].match(/^\s*version\s*=\s*"([^"]+)"/m);
  if (!version) throw new Error("version workspace introuvable dans Cargo.toml");
  return version[1];
}

const version = readVersion();
const tsc = path.join(rootDir, "app", "node_modules", "typescript", "bin", "tsc");
if (!fs.existsSync(tsc)) {
  throw new Error("TypeScript introuvable : lancez d'abord npm ci dans app/");
}

const buildJs = path.join(extensionDir, "build", "js");
const dist = path.join(extensionDir, "dist");
fs.rmSync(buildJs, { recursive: true, force: true });
fs.rmSync(dist, { recursive: true, force: true });

execFileSync(process.execPath, [tsc, "-p", path.join(extensionDir, "tsconfig.json")], {
  cwd: rootDir,
  stdio: "inherit",
});

const jsFiles = ["url.js", "background.js", "content.js", "popup.js"];
for (const file of jsFiles) {
  if (!fs.existsSync(path.join(buildJs, file))) {
    throw new Error(`sortie TypeScript manquante : ${file}`);
  }
}

const chromeKey = fs.readFileSync(path.join(extensionDir, "static", "chrome-key.txt"), "utf8").trim();
if (!/^[A-Za-z0-9+/=]+$/.test(chromeKey)) {
  throw new Error("clé publique Chrome invalide (static/chrome-key.txt)");
}

const icons = [
  [path.join(rootDir, "app", "static", "logo", "favicon-16.png"), "icon16.png"],
  [path.join(rootDir, "app", "src-tauri", "icons", "32x32.png"), "icon32.png"],
  [path.join(rootDir, "app", "src-tauri", "icons", "128x128.png"), "icon128.png"],
];

for (const target of ["chrome", "firefox"]) {
  const out = path.join(dist, target);
  fs.mkdirSync(path.join(out, "icons"), { recursive: true });
  for (const file of jsFiles) {
    fs.copyFileSync(path.join(buildJs, file), path.join(out, file));
  }
  for (const file of ["popup.html", "popup.css"]) {
    fs.copyFileSync(path.join(extensionDir, "static", file), path.join(out, file));
  }
  for (const [source, name] of icons) {
    fs.copyFileSync(source, path.join(out, "icons", name));
  }
  const template = fs.readFileSync(
    path.join(extensionDir, "static", `manifest.${target}.json`),
    "utf8",
  );
  const manifest = template
    .replaceAll("__VERSION__", version)
    .replaceAll("__CHROME_KEY__", chromeKey);
  const parsed = JSON.parse(manifest);
  if (parsed.version !== version) throw new Error("version du manifeste incohérente");
  fs.writeFileSync(path.join(out, "manifest.json"), JSON.stringify(parsed, null, 2) + "\n");
}

console.log(`Extension Crypte ${version} assemblée : extension/dist/chrome et extension/dist/firefox`);
