import { defineConfig } from "vitest/config";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  plugins: [svelte({ configFile: false, preprocess: vitePreprocess() })],
  resolve: {
    conditions: ["browser"],
    alias: {
      "#lib": path.resolve(root, "src/lib"),
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: [path.resolve(root, "src/test/setup.ts")],
    include: ["src/**/*.test.ts"],
    restoreMocks: true,
  },
});
