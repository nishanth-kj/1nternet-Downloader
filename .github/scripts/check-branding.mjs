#!/usr/bin/env node
// Branding audit for the RIDE rename (#152). Lists every tracked line that still uses an
// old product name (1nternet Downloader, 1IDM, InternetDownloader) and fails when one
// isn't covered by .github/branding-allowlist.json, where each allowed use is recorded
// as "compatibility" (must stay for upgrades and integrations) or "historical" (explains
// the rename). No dependencies:
//
//   node .github/scripts/check-branding.mjs            # check (CI)
//   node .github/scripts/check-branding.mjs --report   # also list every allowed use by class
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const allowlist = JSON.parse(readFileSync(join(root, ".github", "branding-allowlist.json"), "utf8"));
const report = process.argv.includes("--report");

const LEGACY = /1nternet[ -]?Downloader|\b1IDM\b|InternetDownloader/i;
const BINARY = /\.(png|jpe?g|gif|ico|icns|webp|woff2?|ttf|otf|zip|gz|jar|so|dll|exe|keystore|jks|pdf|mp4|db)$/i;

function globToRegExp(glob) {
  let re = "";
  for (let i = 0; i < glob.length; i++) {
    const c = glob[i];
    if (c === "*" && glob[i + 1] === "*") {
      re += ".*";
      i++;
      if (glob[i + 1] === "/") i++;
    } else if (c === "*") re += "[^/]*";
    else if (c === "?") re += "[^/]";
    else re += c.replace(/[.+^${}()|[\]\\]/g, "\\$&");
  }
  return new RegExp(`^${re}$`);
}

const rules = allowlist.rules.map((r, i) => {
  if (!["compatibility", "historical"].includes(r.class)) throw new Error(`rule ${i}: class must be compatibility or historical`);
  if (!r.reason) throw new Error(`rule ${i}: reason is required`);
  return { ...r, index: i, used: 0, paths: (r.paths ?? ["**"]).map(globToRegExp), line: r.line ? new RegExp(r.line, "i") : null };
});

const files = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 })
  .split("\0")
  .filter((f) => f && !BINARY.test(f));

const unexpected = [];
const allowed = new Map();
for (const file of files) {
  let text;
  try {
    text = readFileSync(join(root, file), "utf8");
  } catch {
    continue; // deleted in the working tree
  }
  if (text.includes("\0")) continue;
  const lines = text.split(/\r?\n/);
  lines.forEach((line, n) => {
    if (!LEGACY.test(line)) return;
    const rule = rules.find((r) => r.paths.some((p) => p.test(file)) && (!r.line || r.line.test(line)));
    const where = `${file}:${n + 1}: ${line.trim().slice(0, 160)}`;
    if (!rule) {
      unexpected.push(where);
      return;
    }
    rule.used++;
    if (!allowed.has(rule.class)) allowed.set(rule.class, []);
    allowed.get(rule.class).push(`${where}\n      (${rule.reason})`);
  });
}

if (report) {
  for (const [cls, hits] of allowed) {
    console.log(`\n## ${cls} (${hits.length})\n`);
    for (const h of hits) console.log(`  ${h}`);
  }
}

const unused = rules.filter((r) => r.used === 0);
for (const r of unused) {
  console.log(`note: allowlist rule ${r.index} (${r.reason}) matched nothing; remove it if it's obsolete`);
}

const counts = [...allowed].map(([c, h]) => `${h.length} ${c}`).join(", ") || "none";
if (unexpected.length) {
  console.log(`\n${unexpected.length} line(s) still use an old product name (allowed: ${counts}):\n`);
  for (const u of unexpected) console.log(`  ${u}`);
  console.log(
    "\nUse RIDE instead, or, when the old name must stay (upgrade compatibility, or text that explains the rename),\n" +
      "add a rule with a reason to .github/branding-allowlist.json.",
  );
  process.exit(1);
}
console.log(`Branding check passed: no unexpected old product names (allowed: ${counts}).`);
