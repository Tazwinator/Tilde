// Keeps one issue about the known holes that scripts/check-advisories.sh
// finds, for as long as there are any. .github/workflows/dependencies.yml
// runs it, on GitHub or on a Forgejo: it uses only what both understand.
//
//   node scripts/advisories-issue.mjs CODE REPORT
//
// CODE is how check-advisories.sh ended. 2 is "couldn't find out", which is
// not worth an issue.
import { readFileSync } from "node:fs";

const [code, report] = process.argv.slice(2);
const { GITHUB_API_URL, GITHUB_REPOSITORY, TOKEN } = process.env;
const title = "Known security holes in the packages Tilde is built from";

async function issues(method, path, body) {
  const answer = await fetch(`${GITHUB_API_URL}/repos/${GITHUB_REPOSITORY}/issues${path}`, {
    method,
    headers: { Authorization: `token ${TOKEN}`, "Content-Type": "application/json" },
    body: body && JSON.stringify(body),
  });
  if (!answer.ok) throw new Error(`${method} issues${path}: ${answer.status} ${await answer.text()}`);
  return answer.json();
}

if (code === "0" || code === "1") {
  // anybody can open an issue with the same title, but not under these names
  const ours = ["github-actions[bot]", "forgejo-actions"];
  const open = (await issues("GET", "?state=open&per_page=100")).find(
    (issue) => issue.title === title && ours.includes(issue.user.login),
  );
  if (code === "1") {
    const body = [
      "From `scripts/check-advisories.sh`, which says what to do about them. This issue is kept up to date every week, and closes by itself.",
      "~~~~~",
      readFileSync(report, "utf8").slice(0, 50000),
      "~~~~~",
    ].join("\n");
    if (open) await issues("PATCH", `/${open.number}`, { body });
    else await issues("POST", "", { title, body });
  } else if (open) {
    await issues("POST", `/${open.number}/comments`, { body: "None is known any more." });
    await issues("PATCH", `/${open.number}`, { state: "closed" });
  }
}
