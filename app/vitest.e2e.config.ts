import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const appRoot = path.dirname(fileURLToPath(import.meta.url));

// Configuration volontairement séparée de vitest.config.ts : les E2E pilotent
// le vrai binaire Tauri et doivent être résolus pour Node, jamais pour jsdom.
export default defineConfig({
  root: appRoot,
  test: {
    environment: "node",
    include: ["e2e/**/*.test.ts"],
    pool: "forks",
    // Équivalent du maxInstances=1 de WebdriverIO : un seul worker, un seul
    // fichier à la fois et aucun test concurrent (ports et display partagés).
    maxWorkers: 1,
    fileParallelism: false,
    maxConcurrency: 1,
    sequence: {
      concurrent: false,
      shuffle: false,
    },
    isolate: true,
    testTimeout: 120_000,
    hookTimeout: 90_000,
    restoreMocks: true,
    clearMocks: true,
    watch: false,
    // Ne pas écrire de cache Vitest dans le dépôt pendant les tests natifs.
    cache: false,
    fsModuleCache: false,
    reporters: ["default"],
  },
});
