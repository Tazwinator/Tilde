/**
 * Commands over HTTP, for Tilde in a browser: `POST /api/<command>`, answered
 * by tilde-server (crates/tilde-server). No `$lib` imports, so `node --test`
 * can load it.
 */
import { UNREACHABLE } from "./errors.ts";

/**
 * Questions that got no answer, and the name each was asked under. Whether
 * Tilde heard one of them can't be known from here. So the next time the same
 * thing is asked it goes by the same name, and Tilde, which remembers what it
 * answered last, doesn't do it twice (`Answered` in crates/tilde-server).
 */
const unanswered = new Map<string, string>();
/** longer ones (a whole backup) aren't kept: done twice, they are as done once */
const LONGEST_KEPT = 100_000;

function newName(): string {
  // (`crypto.randomUUID` is only there on https)
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
}

/**
 * Fails with the command's own message, as a Tauri command's `Err` does, so
 * callers can't tell the two apart.
 *
 * Every answer of tilde-server is JSON, `null` too. What can't be read as
 * that isn't an answer, whatever its status: a connection that broke halfway,
 * or a proxy that shows its own page in Tilde's place. It has to fail, or the
 * screens would take it for "nothing there" (no session, never placed).
 */
export async function httpInvoke<T>(cmd: string, args?: unknown, timeoutMs = 30_000): Promise<T> {
  const question = JSON.stringify(args ?? {});
  const asked = `${cmd} ${question}`;
  const name = unanswered.get(asked) ?? newName();
  // While this one is out, the same from another part of the page is another.
  unanswered.delete(asked);
  const nothing = (message: string) => {
    if (asked.length <= LONGEST_KEPT) unanswered.set(asked, name);
    return new Error(message);
  };

  const giveUp = new AbortController();
  const timer = setTimeout(() => giveUp.abort(), timeoutMs);
  const unheard = () => nothing(giveUp.signal.aborted ? `Tilde no ha respondido (${cmd}).` : UNREACHABLE);
  let res: Response;
  let body: unknown;
  try {
    try {
      res = await fetch(`/api/${cmd}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", "Idempotency-Key": name },
        body: question,
        signal: giveUp.signal,
      });
    } catch {
      throw unheard();
    }
    try {
      body = await res.json();
    } catch {
      throw res.ok || giveUp.signal.aborted ? unheard() : nothing(`Tilde ha fallado (${res.status}).`);
    }
  } finally {
    clearTimeout(timer);
  }
  if (res.ok) return body as T;
  // from something between here and Tilde: it has no message for the player
  if (typeof body !== "string") throw nothing(`Tilde ha fallado (${res.status}).`);
  throw body;
}
