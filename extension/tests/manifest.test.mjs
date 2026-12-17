import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
const dist = path.resolve(here, "..", "dist");

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

function workspaceVersion() {
  const cargo = fs.readFileSync(path.join(root, "Cargo.toml"), "utf8");
  const section = cargo.match(/\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/);
  return section[1].match(/^\s*version\s*=\s*"([^"]+)"/m)[1];
}

test("les manifestes Chrome et Firefox sont cohérents avec la version app", () => {
  const version = workspaceVersion();
  const chrome = readJson(path.join(dist, "chrome", "manifest.json"));
  const firefox = readJson(path.join(dist, "firefox", "manifest.json"));
  assert.equal(chrome.version, version);
  assert.equal(firefox.version, version);
  assert.equal(chrome.manifest_version, 3);
  assert.equal(firefox.manifest_version, 3);
  assert.equal(firefox.browser_specific_settings.gecko.id, "crypte@crypte.dev");
  assert.deepEqual(chrome.permissions, ["nativeMessaging", "storage", "activeTab"]);
  assert.deepEqual(firefox.permissions, ["nativeMessaging", "storage", "activeTab"]);
  assert.equal(chrome.background.service_worker, "background.js");
  assert.deepEqual(firefox.background.scripts, ["url.js", "background.js"]);
  for (const manifest of [chrome, firefox]) {
    assert.ok(!manifest.content_security_policy.extension_pages.includes("unsafe"));
    assert.deepEqual(manifest.content_scripts[0].matches, ["http://*/*", "https://*/*"]);
    assert.deepEqual(manifest.content_scripts[0].js, ["url.js", "content.js"]);
    assert.equal(manifest.action.default_popup, "popup.html");
    assert.ok(!("externally_connectable" in manifest));
  }
});

test("l'identifiant Chrome de l'extension est stable et correspond au manifeste natif", () => {
  const chrome = readJson(path.join(dist, "chrome", "manifest.json"));
  const digest = crypto
    .createHash("sha256")
    .update(Buffer.from(chrome.key, "base64"))
    .digest("hex")
    .slice(0, 32);
  const id = [...digest].map((c) => String.fromCharCode(97 + parseInt(c, 16))).join("");
  assert.equal(id, "ghnncmfhlphmnngnffeagenbhfedikfl");
});

test("les fichiers attendus sont présents dans les deux distributions", () => {
  const expected = [
    "manifest.json",
    "background.js",
    "url.js",
    "content.js",
    "popup.js",
    "popup.html",
    "popup.css",
    "icons/icon16.png",
    "icons/icon32.png",
    "icons/icon128.png",
  ];
  for (const target of ["chrome", "firefox"]) {
    for (const file of expected) {
      assert.ok(
        fs.existsSync(path.join(dist, target, file)),
        `${target}/${file} manquant`,
      );
    }
  }
});
