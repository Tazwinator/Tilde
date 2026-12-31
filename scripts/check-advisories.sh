#!/usr/bin/env bash
# Is there a known security hole in the packages that Tilde is built from?
# Ends with 1 if there is, and with 2 if it couldn't find out.
#
#   cargo install --locked cargo-deny    (once)
#   scripts/check-advisories.sh
#
# Not part of check.sh, because the answer changes while the code doesn't.
# .github/workflows/dependencies.yml runs it every week, and for each pull
# request that changes the packages.
#
# To put things right: `cargo update -p PACKAGE`, `npm audit fix`. What can't
# be updated and doesn't touch Tilde is let through with a reason: Rust's in
# deny.toml, npm's below.
# without pipefail: npm audit fails for the holes that are let through too
set -u
cd "$(dirname "$0")/.."

holes=0
unknown=0

echo "--- Rust packages (Cargo.lock)"
cargo deny --version >/dev/null 2>&1 || { echo "Needs cargo-deny: cargo install --locked cargo-deny" >&2; exit 2; }
if cargo deny fetch db index >/dev/null 2>&1; then
  cargo deny --offline check --hide-inclusion-graph advisories 2>&1 || holes=1
else
  echo "Couldn't get the list of known holes."
  unknown=1
fi

echo "--- npm packages (package-lock.json)"
npm audit --json 2>/dev/null | node -e '
  const kit = "is about what SvelteKit does on a server, and Tilde only has it build files (adapter-static). " +
    "Fixed in SvelteKit 3, which needs Node 22: a server on Debian 13 has 20";
  const accepted = {
    "GHSA-pfhg-q3qv-9q6r": kit, // form actions
    "GHSA-27mw-82g8-phjj": kit, // headers of prerendered pages
    "GHSA-3r8g-jcqq-3p5j": kit, // remote functions
    "GHSA-6cf5-gc4q-fm3x": kit, // remote functions
  };
  let report;
  try {
    report = JSON.parse(require("fs").readFileSync(0, "utf8"));
  } catch {}
  if (!report?.vulnerabilities) {
    console.log("npm audit gave no answer.", report?.message ?? "");
    process.exit(2);
  }
  // `via` has the holes of a package itself, and the names of packages it gets others from
  const found = new Map();
  for (const { name, via } of Object.values(report.vulnerabilities))
    for (const hole of via) if (hole.url) found.set(hole.url.split("/").pop(), { name, ...hole });
  let bad = 0;
  for (const [id, hole] of found) {
    if (accepted[id] || hole.severity === "low") continue;
    bad++;
    console.log(`${hole.severity}: ${hole.name} ${hole.range}: ${hole.title}\n  ${hole.url}`);
  }
  for (const id in accepted) if (!found.has(id)) console.log(`${id} is gone: take it out of scripts/check-advisories.sh`);
  console.log(bad ? `${bad} known holes` : "npm ok");
  process.exit(bad ? 1 : 0);
'
case $? in 0) ;; 1) holes=1 ;; *) unknown=1 ;; esac

if [ $holes = 1 ]; then exit 1; fi
if [ $unknown = 1 ]; then exit 2; fi
