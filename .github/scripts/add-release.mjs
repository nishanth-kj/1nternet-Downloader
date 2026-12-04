#!/usr/bin/env node
// Adds a published release to site/src/data/releases.json, which the website's download
// page is built from (no GitHub API calls in the browser). release.yml runs this after
// it publishes a release, with the folder of files it uploaded, on the site-data branch.
//
//   node .github/scripts/add-release.mjs <tag> <dist-folder> [releases.json]
//
// A release that is already listed is replaced, so re-running a release is safe.
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [tag, dist, dataPath] = process.argv.slice(2);
if (!tag || !dist || !/^v\d+\.\d+\.\d+/.test(tag)) {
  console.error("usage: add-release.mjs v<version> <dist-folder> [releases.json]");
  process.exit(2);
}

const dataFile = dataPath ?? new URL("../../site/src/data/releases.json", import.meta.url);
const releases = JSON.parse(readFileSync(dataFile, "utf8"));

const files = readdirSync(dist)
  .filter((name) => statSync(join(dist, name)).isFile())
  .sort()
  .map((name) => ({ name, size: statSync(join(dist, name)).size }));
if (files.length === 0) {
  console.error(`no files in ${dist}`);
  process.exit(1);
}

const entry = { tag, date: new Date().toISOString().slice(0, 10), files };
const versionKey = (t) => t.replace(/^v/, "").split(/[.-]/).map((p) => Number.parseInt(p, 10) || 0);
const newerFirst = (a, b) => {
  const [x, y] = [versionKey(a.tag), versionKey(b.tag)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (y[i] ?? 0) - (x[i] ?? 0);
  }
  return 0;
};

const next = [entry, ...releases.filter((r) => r.tag !== tag)].sort(newerFirst);
writeFileSync(dataFile, JSON.stringify(next, null, 2) + "\n");
console.log(`releases.json: ${tag} with ${files.length} files; ${next.length} releases listed`);
