import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { rmSync } from "node:fs";
import {
  chmod,
  copyFile,
  mkdir,
  mkdtemp,
  rm,
  stat,
  writeFile,
} from "node:fs/promises";
import { createServer } from "node:net";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { remote, type Browser } from "webdriverio";

import { e2eConfig, fixture, fixtureSecrets } from "./config.ts";

// Seule dépendance JS ajoutée pour ce harnais (installation manuelle) :
//   npm --prefix app install --save-dev --save-exact webdriverio@10.2.0
// Sous une CI Linux sans display :
//   xvfb-run -a -s "-screen 0 1400x1000x24" ./scripts/test-e2e.sh

export interface E2ESession {
  readonly browser: Browser;
  readonly vaultPath: string;
  close(): Promise<void>;
}

// Extension consommée par tauri-driver, absente des types du paquet WebdriverIO
// de base (le service @wdio/tauri-service n'est volontairement pas requis).
type TauriCapabilities = WebdriverIO.Capabilities & {
  "tauri:options": {
    application: string;
    args: string[];
  };
};

const activeSessions = new Set<NativeSession>();
let handlingSignal = false;

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

// Les messages de driver sont conservés uniquement pour diagnostiquer son
// démarrage. Tous les marqueurs secrets connus sont masqués avant inclusion
// dans une exception ; en fonctionnement normal, rien n'est journalisé.
function redacted(value: string): string {
  return [...fixtureSecrets]
    .sort((left, right) => right.length - left.length)
    .reduce(
      (text, secret) => text.split(secret).join("[SECRET MASQUÉ]"),
      value,
    );
}

async function withTimeout<T>(promise: Promise<T>, milliseconds: number): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(
      () => reject(new Error("Opération WebDriver expirée.")),
      milliseconds,
    );
  });
  try {
    return await Promise.race([promise, timeout]);
  } finally {
    if (timer) clearTimeout(timer);
  }
}

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => resolve());
  });
  const address = server.address();
  if (!address || typeof address === "string") {
    await new Promise<void>((resolve) => server.close(() => resolve()));
    throw new Error("Impossible d'allouer un port WebDriver local.");
  }
  const { port } = address;
  await new Promise<void>((resolve, reject) => {
    server.close((error) => (error ? reject(error) : resolve()));
  });
  return port;
}

function isInside(parent: string, candidate: string): boolean {
  const relative = path.relative(parent, candidate);
  return (
    relative !== "" &&
    relative !== ".." &&
    !relative.startsWith(`..${path.sep}`) &&
    !path.isAbsolute(relative)
  );
}

interface CaseDirectories {
  caseDir: string;
  vaultPath: string;
  env: NodeJS.ProcessEnv;
}

async function createIsolatedCase(): Promise<CaseDirectories> {
  const { runDir, templateVault } = e2eConfig;
  // Cette garde évite qu'une mauvaise variable d'environnement fasse lire ou
  // supprimer un vrai coffre en dehors du répertoire jetable créé par le script.
  if (!path.basename(runDir).startsWith("crypte-e2e-")) {
    throw new Error("CRYPTE_E2E_RUN_DIR doit être le répertoire jetable du script.");
  }
  if (!isInside(runDir, templateVault)) {
    throw new Error("Le KDBX modèle doit être dans CRYPTE_E2E_RUN_DIR.");
  }
  if (!(await stat(runDir)).isDirectory()) {
    throw new Error("CRYPTE_E2E_RUN_DIR n'est pas un répertoire.");
  }
  if (!(await stat(templateVault)).isFile()) {
    throw new Error("Le KDBX modèle E2E est absent.");
  }

  const caseDir = await mkdtemp(path.join(runDir, "case-"));
  try {
    const home = path.join(caseDir, "home");
    const config = path.join(caseDir, "xdg-config");
    const data = path.join(caseDir, "xdg-data");
    const cache = path.join(caseDir, "xdg-cache");
    const state = path.join(caseDir, "xdg-state");
    const runtime = path.join(caseDir, "xdg-runtime");
    const tmp = path.join(caseDir, "tmp");
    const vaultDir = path.join(caseDir, "vault");
    await Promise.all(
      [home, config, data, cache, state, runtime, tmp, vaultDir].map((directory) =>
        mkdir(directory, { recursive: true, mode: 0o700 }),
      ),
    );
    await chmod(caseDir, 0o700);
    await chmod(runtime, 0o700);

    const vaultPath = path.join(vaultDir, fixture.vaultName);
    await copyFile(templateVault, vaultPath);
    await chmod(vaultPath, 0o600);

    // Présélection backend : l'écran « Coffre verrouillé » s'affiche directement
    // et aucun file chooser GTK n'est nécessaire pour ouvrir la fixture.
    const appConfig = path.join(config, "dev.crypte.app");
    await mkdir(appConfig, { recursive: true, mode: 0o700 });
    await writeFile(path.join(appConfig, "last-vault.txt"), vaultPath, {
      mode: 0o600,
    });
    await writeFile(
      path.join(appConfig, "settings.json"),
      `${JSON.stringify(
        {
          clipboard_clear_seconds: 20,
          auto_lock_minutes: 0,
          clear_clipboard_on_lock: false,
        },
        null,
        2,
      )}\n`,
      { mode: 0o600 },
    );

    const env: NodeJS.ProcessEnv = {
      ...process.env,
      HOME: home,
      XDG_CONFIG_HOME: config,
      XDG_DATA_HOME: data,
      XDG_CACHE_HOME: cache,
      XDG_STATE_HOME: state,
      XDG_RUNTIME_DIR: runtime,
      TMPDIR: tmp,
      DBUS_SESSION_BUS_ADDRESS: `unix:path=${path.join(caseDir, "no-dbus.sock")}`,
      GSETTINGS_BACKEND: "memory",
      // XDG_RUNTIME_DIR seul ferait préférer Wayland à GTK ; le display de
      // test est X11/Xwayland, y compris sous Xvfb en CI.
      GDK_BACKEND: "x11",
      NO_AT_BRIDGE: "1",
      NO_PROXY: "127.0.0.1,localhost",
      no_proxy: "127.0.0.1,localhost",
    };
    // Ni le driver ni l'application n'ont besoin de connaître les fixtures
    // secrètes. Elles restent uniquement dans le processus de test.
    for (const name of Object.keys(env)) {
      if (name.startsWith("CRYPTE_E2E_")) delete env[name];
    }

    return { caseDir, vaultPath, env };
  } catch (error) {
    await rm(caseDir, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

function signalGroup(pid: number, signal: NodeJS.Signals | 0): boolean {
  try {
    // Le driver est lancé avec detached=true : son PID est aussi le PGID du
    // groupe contenant WebKitWebDriver et l'application. Ne jamais utiliser un
    // kill générique par nom, qui pourrait tuer la session Crypte de l'utilisateur.
    process.kill(-pid, signal);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ESRCH") return false;
    throw error;
  }
}

async function waitForDriver(
  child: ChildProcess,
  port: number,
  spawnError: () => Error | undefined,
  output: () => string,
): Promise<void> {
  const deadline = Date.now() + 20_000;
  while (Date.now() < deadline) {
    const startError = spawnError();
    if (startError) throw startError;
    if (child.exitCode !== null || child.signalCode !== null) {
      const tail = redacted(output().trim());
      throw new Error(
        `tauri-driver s'est arrêté pendant son démarrage${tail ? ` :\n${tail}` : "."}`,
      );
    }
    try {
      const response = await fetch(`http://127.0.0.1:${port}/status`, {
        signal: AbortSignal.timeout(1_000),
      });
      if (response.ok) {
        const status = (await response.json()) as {
          value?: { ready?: boolean };
        };
        if (status.value?.ready === true) return;
      }
    } catch {
      // Le socket n'est pas encore ouvert : nouvelle tentative jusqu'au deadline.
    }
    await delay(150);
  }
  const tail = redacted(output().trim());
  throw new Error(
    `tauri-driver n'est pas prêt après 20 s${tail ? ` :\n${tail}` : "."}`,
  );
}

class NativeSession implements E2ESession {
  private client: Browser | undefined;
  private driver: ChildProcess | undefined;
  private driverOutput = "";
  private closePromise: Promise<void> | undefined;
  private caseDir = "";
  private vaultPathValue = "";

  private constructor() {
    activeSessions.add(this);
  }

  get browser(): Browser {
    if (!this.client) throw new Error("Session WebDriver non initialisée.");
    return this.client;
  }

  get vaultPath(): string {
    return this.vaultPathValue;
  }

  static async start(): Promise<NativeSession> {
    const session = new NativeSession();
    try {
      const isolated = await createIsolatedCase();
      session.caseDir = isolated.caseDir;
      session.vaultPathValue = isolated.vaultPath;

      const port = await freePort();
      let nativePort = await freePort();
      while (nativePort === port) nativePort = await freePort();

      const child = spawn(
        e2eConfig.tauriDriver,
        [
          "--port",
          String(port),
          "--native-port",
          String(nativePort),
          "--native-host",
          "127.0.0.1",
          "--native-driver",
          e2eConfig.webkitDriver,
        ],
        {
          cwd: isolated.caseDir,
          env: isolated.env,
          detached: true,
          stdio: ["ignore", "pipe", "pipe"],
        },
      );
      session.driver = child;
      let spawnError: Error | undefined;
      child.once("error", (error) => {
        spawnError = error;
      });
      const capture = (chunk: Buffer) => {
        session.driverOutput = `${session.driverOutput}${chunk.toString("utf8")}`.slice(-16_000);
      };
      child.stdout?.on("data", capture);
      child.stderr?.on("data", capture);
      await waitForDriver(child, port, () => spawnError, () => session.driverOutput);

      const capabilities: TauriCapabilities = {
        // WebdriverIO 9+ demande BiDi automatiquement. WebKitWebDriver des
        // versions Linux courantes ne le supporte pas : rester en W3C classic.
        "wdio:enforceWebDriverClassic": true,
        // Aucun browserName n'est imposé à WebKit : tauri-driver traduit cette
        // option en webkitgtk:browserOptions pour le vrai binaire debug.
        "tauri:options": {
          application: e2eConfig.appBinary,
          args: [],
        },
      };
      session.client = await remote({
        protocol: "http",
        hostname: "127.0.0.1",
        port,
        path: "/",
        automationProtocol: "webdriver",
        logLevel: "silent",
        connectionRetryTimeout: 30_000,
        connectionRetryCount: 0,
        waitforTimeout: 15_000,
        waitforInterval: 100,
        strictSelectors: true,
        capabilities,
      });
      await session.client.setWindowSize(1400, 1000);
      return session;
    } catch (error) {
      await session.close(false).catch(() => undefined);
      throw new Error(
        `Démarrage de la session E2E impossible : ${redacted(errorMessage(error))}`,
      );
    }
  }

  close(graceful = true): Promise<void> {
    if (!this.closePromise) {
      this.closePromise = this.performClose(graceful);
    }
    return this.closePromise;
  }

  private async performClose(graceful: boolean): Promise<void> {
    // deleteSession ferme proprement la WebView quand c'est possible. Le kill du
    // groupe reste systématique : il couvre aussi un test qui a fait échouer ou
    // bloquer la session, et atteint l'app même si elle est petit-fils de Node.
    if (graceful && this.client) {
      try {
        await withTimeout(this.client.deleteSession(), 5_000);
      } catch {
        // Le nettoyage forcé ci-dessous est le chemin attendu après un crash.
      }
    }

    let cleanupFailed = false;
    const child = this.driver;
    if (child?.pid) {
      const pid = child.pid;
      try {
        signalGroup(pid, "SIGTERM");
        const deadline = Date.now() + 3_000;
        while (signalGroup(pid, 0) && Date.now() < deadline) {
          await delay(100);
        }
        if (signalGroup(pid, 0)) signalGroup(pid, "SIGKILL");
        if (child.exitCode === null && child.signalCode === null) {
          await Promise.race([
            once(child, "exit").catch(() => undefined),
            delay(1_000),
          ]);
        }
      } catch {
        cleanupFailed = true;
        try {
          signalGroup(pid, "SIGKILL");
        } catch {
          // L'erreur générique ci-dessous évite de relayer un contenu sensible.
        }
      } finally {
        this.driver = undefined;
      }
    }

    if (this.caseDir) {
      try {
        await rm(this.caseDir, { recursive: true, force: true });
      } catch {
        cleanupFailed = true;
      }
    }
    this.client = undefined;
    activeSessions.delete(this);
    if (cleanupFailed) {
      throw new Error("Nettoyage incomplet de la session E2E native.");
    }
  }

  // Backstop synchrone pour l'événement `exit`, où aucune promesse n'est attendue.
  cleanupSync(): void {
    if (this.driver?.pid) {
      try {
        signalGroup(this.driver.pid, "SIGKILL");
      } catch {
        // Le processus a probablement déjà disparu.
      }
    }
    if (this.caseDir) {
      try {
        rmSync(this.caseDir, { recursive: true, force: true });
      } catch {
        // Le script parent supprime encore tout le répertoire jetable.
      }
    }
    activeSessions.delete(this);
  }
}

export function startE2ESession(): Promise<E2ESession> {
  return NativeSession.start();
}

for (const [signal, exitCode] of [
  ["SIGINT", 130],
  ["SIGTERM", 143],
  ["SIGHUP", 129],
  ["SIGQUIT", 131],
] as const) {
  process.once(signal, () => {
    if (handlingSignal) return;
    handlingSignal = true;
    void Promise.all([...activeSessions].map((session) => session.close(false)))
      .catch(() => undefined)
      .then(() => process.exit(exitCode));
  });
}

process.on("exit", () => {
  for (const session of [...activeSessions]) session.cleanupSync();
});
