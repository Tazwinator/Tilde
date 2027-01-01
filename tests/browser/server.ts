import { spawn, type ChildProcess } from "node:child_process";
import { createServer } from "node:net";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "../..");

/** What setup.ts made, for every worker. */
export const made = () => {
  const dir = process.env.TILDE_BROWSER_TESTS;
  if (!dir) throw new Error("setup.ts hasn't run");
  return { dir, voice: join(dir, "voice"), grown: join(dir, "grown") };
};

export interface Tilde {
  url: string;
  /** Where its progress is. */
  dir: string;
  /** Calls a command as a screen does. */
  call<T>(command: string, args?: object): Promise<T>;
  stop(): Promise<void>;
  /** After a stop: the same progress at the same address. */
  start(): Promise<void>;
}

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const probe = createServer().once("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address() as { port: number };
      probe.close(() => resolve(port));
    });
  });
}

/** Starts a tilde-server over the progress in this directory. */
export async function startTilde(dataDir: string): Promise<Tilde> {
  const address = `127.0.0.1:${await freePort()}`;
  const url = `http://${address}`;
  let server: ChildProcess;
  let ended: Promise<void>;
  async function start() {
    let said = "";
    const starting = spawn(join(ROOT, "target/debug/tilde-server"), {
      env: {
        // the stand-in voice, and not the one this machine may have
        PATH: `${made().voice}:${process.env.PATH}`,
        HOME: dataDir,
        TZ: process.env.TZ ?? "",
        TILDE_ADDR: address,
        TILDE_DATA_DIR: dataDir,
        TILDE_CONTENT_DB: join(ROOT, "src-tauri/resources/content.db"),
        TILDE_WEB_DIR: join(ROOT, "build"),
      },
      stdio: ["ignore", "ignore", "pipe"],
    });
    starting.stderr.on("data", (text) => (said += text));
    starting.on("error", (e) => (said += `${e} (cargo build -p tilde-server)`));
    server = starting;
    ended = new Promise((resolve) => starting.on("close", () => resolve()));

    const healthy = async () => (await fetch(`${url}/healthz`).catch(() => null))?.ok ?? false;
    for (let tries = 0; !(await healthy()); tries++) {
      if (tries === 200 || starting.exitCode !== null) throw new Error(`tilde-server didn't start: ${said}`);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  await start();
  return {
    url,
    dir: dataDir,
    start,
    async call<T>(command: string, args: object = {}) {
      const answer = await fetch(`${url}/api/${command}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(args),
      });
      if (!answer.ok) throw new Error(`${command}: ${answer.status} ${await answer.text()}`);
      return (await answer.json()) as T;
    },
    async stop() {
      server.kill();
      await ended;
    },
  };
}
