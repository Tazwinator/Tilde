/**
 * Commands over HTTP, for Tilde in a browser: `POST /api/<command>`, answered
 * by tilde-server (crates/tilde-server). No runtime imports, so `node --test`
 * can load it.
 */

const UNREACHABLE = "No se puede conectar con Tilde.";

/**
 * Fails with the command's own message, as a Tauri command's `Err` does, so
 * callers can't tell the two apart.
 *
 * Every answer of tilde-server is JSON, `null` too. What can't be read as
 * that isn't an answer, whatever its status: a connection that broke halfway,
 * or a proxy that shows its own page in Tilde's place. It has to fail, or the
 * screens would take it for "nothing there" (no session, never placed).
 */
export async function httpInvoke<T>(cmd: string, args?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api/${cmd}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(args ?? {}),
    });
  } catch {
    throw new Error(UNREACHABLE);
  }
  let body: unknown;
  try {
    body = await res.json();
  } catch {
    throw new Error(res.ok ? UNREACHABLE : `Tilde ha fallado (${res.status}).`);
  }
  if (!res.ok) throw typeof body === "string" ? body : `Tilde ha fallado (${res.status}).`;
  return body as T;
}
