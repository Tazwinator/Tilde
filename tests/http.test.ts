// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// Commands over HTTP, asked of a real server that answers badly.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { httpInvoke } from "../src/lib/http.ts";

const realFetch = globalThis.fetch;
let server;
/** what the server does with the next request */
let answer;
let asked;

before(async () => {
  server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      asked = { method: req.method, url: req.url, type: req.headers["content-type"], body };
      answer(res);
    });
  });
  await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
  // a page asks its own server, without saying which
  const origin = `http://127.0.0.1:${server.address().port}`;
  globalThis.fetch = (path, init) => realFetch(origin + path, init);
});

after(() => {
  globalThis.fetch = realFetch;
  server.closeAllConnections();
  server.close();
});

const says = (status, text) => (res) => res.writeHead(status, { "Content-Type": "application/json" }).end(text);
const message = (text) => (e) => (e instanceof Error ? e.message : e) === text;

test("a command's answer is its JSON, and null is an answer too", async () => {
  answer = says(200, '{"xp":3}');
  assert.deepEqual(await httpInvoke("word_detail", { wordId: 62 }), { xp: 3 });
  assert.deepEqual(asked, { method: "POST", url: "/api/word_detail", type: "application/json", body: '{"wordId":62}' });
  // a player who was never placed; and a command without arguments sends {}
  answer = says(200, "null");
  assert.equal(await httpInvoke("placement_status"), null);
  assert.equal(asked.body, "{}");
});

test("a command that fails says why", async () => {
  answer = says(422, '"No existe esa copia."');
  await assert.rejects(httpInvoke("backup_restore"), message("No existe esa copia."));
  // from something between here and Tilde, which has no message for the player
  answer = says(502, "<html>Bad Gateway</html>");
  await assert.rejects(httpInvoke("profile_get"), message("Tilde ha fallado (502)."));
  answer = says(502, '{"error":"down"}');
  await assert.rejects(httpInvoke("profile_get"), message("Tilde ha fallado (502)."));
});

test("an answer that can't be read is a failure, never null", async () => {
  const unreachable = message("No se puede conectar con Tilde.");
  // a proxy's login page, and nothing at all
  for (const text of ["<html>Log in</html>", ""]) {
    answer = says(200, text);
    await assert.rejects(httpInvoke("placement_status"), unreachable, text);
  }
  // half of it, and the connection goes: with its length said beforehand, and without
  for (const headers of [{ "Content-Length": 40 }, { Connection: "close" }]) {
    answer = (res) => {
      res.writeHead(200, { "Content-Type": "application/json", ...headers });
      res.write('{"sessionId":7,"rou', () => res.destroy());
    };
    await assert.rejects(httpInvoke("session_start"), unreachable, JSON.stringify(headers));
  }
  // and no connection
  answer = (res) => res.destroy();
  await assert.rejects(httpInvoke("session_start"), unreachable);
});
