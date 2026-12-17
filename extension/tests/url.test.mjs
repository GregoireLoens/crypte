import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const here = path.dirname(fileURLToPath(import.meta.url));
const compiled = fs.readFileSync(
  path.resolve(here, "..", "dist", "chrome", "url.js"),
  "utf8",
);
const context = vm.createContext({ URL });
vm.runInContext(compiled, context);

test("normalise les origines http(s) et rejette le reste", () => {
  assert.equal(context.crypteNormalizeOrigin("https://GitHub.com").origin, "https://github.com");
  assert.equal(context.crypteNormalizeOrigin("https://example.com/").origin, "https://example.com");
  assert.equal(context.crypteNormalizeOrigin("http://localhost:3000").origin, "http://localhost:3000");
  assert.equal(context.crypteNormalizeOrigin("https://example.com:443").origin, "https://example.com");
  for (const bad of [
    "",
    "file:///etc/passwd",
    "ftp://example.com",
    "chrome://settings",
    "javascript:alert(1)",
    "https://user:pass@example.com",
    "https://example.com/path",
    "https://example.com/?q=1",
    "https://example.com/#x",
    "pas une url",
  ]) {
    assert.equal(context.crypteNormalizeOrigin(bad).ok, false, `origine acceptée : ${bad}`);
  }
});

test("rapproche les hôtes, sous-domaines et www comme le backend Rust", () => {
  const accounts = context.crypteNormalizeOrigin("https://accounts.example.com").origin;
  assert.equal(context.crypteUrlMatchesOrigin("https://example.com/login", accounts), true);
  assert.equal(context.crypteUrlMatchesOrigin("example.com", accounts), true);
  assert.equal(context.crypteUrlMatchesOrigin("http://www.example.com", accounts), true);
  assert.equal(context.crypteUrlMatchesOrigin("https://accounts.example.com", accounts), true);

  const root = context.crypteNormalizeOrigin("https://example.com").origin;
  assert.equal(context.crypteUrlMatchesOrigin("https://www.example.com", root), true);
  assert.equal(context.crypteUrlMatchesOrigin("https://accounts.example.com", root), false);
  assert.equal(context.crypteUrlMatchesOrigin("https://evil-example.com", root), false);
  assert.equal(context.crypteUrlMatchesOrigin("https://example.com.evil.net", root), false);

  const foo = context.crypteNormalizeOrigin("https://foo.com").origin;
  assert.equal(context.crypteUrlMatchesOrigin("https://com", foo), false);

  const ip = context.crypteNormalizeOrigin("http://127.0.0.1:8080").origin;
  assert.equal(context.crypteUrlMatchesOrigin("http://127.0.0.1", ip), true);
  assert.equal(context.crypteUrlMatchesOrigin("http://10.127.0.1", ip), false);

  const localhost = context.crypteNormalizeOrigin("http://localhost:5173").origin;
  assert.equal(context.crypteUrlMatchesOrigin("http://localhost", localhost), true);
  assert.equal(context.crypteUrlMatchesOrigin("http://evil.localhost", localhost), false);

  for (const bad of ["", "ftp://example.com", "ssh://example.com", "mailto:a@b.c"]) {
    assert.equal(context.crypteUrlMatchesOrigin(bad, root), false);
  }
  assert.equal(context.crypteUrlMatchesOrigin("https://example.com", "pas une origine"), false);
  assert.equal(context.crypteUrlMatchesOrigin("https://example.com", "file:///etc"), false);
});
