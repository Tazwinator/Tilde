// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url));
const page = read("src/app.html").toString();
const manifest = JSON.parse(read("static/manifest.webmanifest").toString());

/** A picture's width and height, from its first bytes. */
function pngSize(path) {
  const bytes = read(`static${path}`);
  assert.equal(bytes.toString("latin1", 1, 4), "PNG", path);
  return `${bytes.readUInt32BE(16)}x${bytes.readUInt32BE(20)}`;
}

// What Chrome on Android asks of a site before it installs it as an app:
// https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_Installable
test("the manifest has what a phone needs to install Tilde", () => {
  assert.ok(manifest.name && manifest.short_name);
  assert.equal(manifest.display, "standalone");
  assert.equal(manifest.start_url, "/");
  const plain = manifest.icons.filter((icon) => !icon.purpose).map((icon) => icon.sizes);
  assert.deepEqual(plain, ["192x192", "512x512"]);
  assert.ok(manifest.icons.some((icon) => icon.purpose === "maskable"), "one that Android can cut to its own shape");
  for (const icon of manifest.icons) {
    assert.equal(pngSize(icon.src), icon.sizes, icon.src);
    // the server lets phones fetch these without the password, and only these
    assert.match(icon.src, /^\/icons\//);
  }
});

test("the page points to the manifest and to an iPhone's icon", () => {
  assert.match(page, /<link rel="manifest" href="%sveltekit\.assets%\/manifest\.webmanifest" \/>/);
  const icon = /<link rel="apple-touch-icon" href="%sveltekit\.assets%(\/icons\/[^"]+)" \/>/.exec(page);
  assert.ok(icon);
  assert.equal(pngSize(icon[1]), "180x180");
});

test("the phone's own bars and the app's first moment have the page's colour", () => {
  const colour = /<html[^>]* style="background:(#\w+)"/.exec(page)[1];
  assert.equal(manifest.background_color, colour);
  assert.equal(manifest.theme_color, colour);
  assert.ok(page.includes(`<meta name="theme-color" content="${colour}" />`));
});
