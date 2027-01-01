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
/** the name each request came under */
const names = [];

before(async () => {
  server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      asked = { method: req.method, url: req.url, type: req.headers["content-type"], body };
      names.push(req.headers["idempotency-key"]);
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

test("a command that gives no answer in time fails, and says which", async () => {
  answer = () => {};
  await assert.rejects(httpInvoke("session_finish", { sessionId: 1 }, 50), message("Tilde no ha respondido (session_finish)."));
  // also when it stops halfway
  answer = (res) => res.writeHead(200, { "Content-Type": "application/json" }).write('{"xp":');
  await assert.rejects(httpInvoke("session_finish", { sessionId: 1 }, 50), message("Tilde no ha respondido (session_finish)."));
});

test("what got no answer is asked again under the same name, and only that", async () => {
  const story = { id: "el-perro", correct: 3, durationMs: 1000 };
  const lost = [
    (res) => res.destroy(),
    () => {},
    says(200, "<html>Log in</html>"),
    says(502, "<html>Bad Gateway</html>"),
    says(504, '{"error":"timeout"}'),
  ];
  names.length = 0;
  for (answer of lost) await assert.rejects(httpInvoke("story_finish", story, 50));
  // another command, or the same with something else in it, is another question
  answer = says(200, "null");
  await httpInvoke("story_get", story);
  await httpInvoke("story_finish", { ...story, correct: 2 });
  await httpInvoke("story_finish", story);
  const [first, ...rest] = names;
  assert.match(first, /^[0-9a-f]{32}$/);
  assert.deepEqual(rest.slice(0, 4), Array(4).fill(first));
  assert.equal(new Set(rest.slice(4, 6)).has(first), false);
  assert.equal(rest[6], first);
  // it has been answered: the next time it is the player reading it once more
  await httpInvoke("story_finish", story);
  assert.notEqual(names.at(-1), first);
});

test("a no is an answer, and two at the same time are two", async () => {
  names.length = 0;
  answer = says(422, '"No existe esa historia."');
  await assert.rejects(httpInvoke("story_finish", { id: "x" }));
  await assert.rejects(httpInvoke("story_finish", { id: "x" }));
  answer = says(200, "null");
  await Promise.all([httpInvoke("session_start", {}), httpInvoke("session_start", {})]);
  assert.equal(new Set(names).size, 4);
});
