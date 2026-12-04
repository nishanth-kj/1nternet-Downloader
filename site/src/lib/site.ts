import { readdirSync } from "node:fs";
import { resolve } from "node:path";

// The version is the name of the repository's root file .version_<version> (e.g.
// .version_0.1.1). This module only runs at build time, from site/ (npm run build).
function rootVersion(): string {
  const root = resolve(process.cwd(), "..");
  const found = readdirSync(root).filter((n) => n.startsWith(".version_"));
  if (found.length !== 1) {
    throw new Error(`expected one .version_<version> file in ${root}, found: ${found.join(", ") || "none"}`);
  }
  return found[0].slice(".version_".length);
}

export const SITE_CONFIG = {
  brand: "RIDE",
  name: "Rapid Internet Download Engine",
  shortTitle: "RIDE | Rapid Internet Download Engine",
  defaultTitle: "RIDE | Rapid Internet Download Engine — Download Manager",
  description:
    "Download, manage, pause, resume, and organize files on Windows, macOS, Linux, Android, and from the browser with segmented HTTP(S) downloads and BitTorrent support.",
  siteUrl: "https://nishanth-kj.github.io/Rapid-Internet-Download-Engine/",
  origin: "https://nishanth-kj.github.io",
  repositoryUrl: "https://github.com/nishanth-kj/Rapid-Internet-Download-Engine",
  releaseUrl: "https://github.com/nishanth-kj/Rapid-Internet-Download-Engine/releases",
  licenseUrl: "https://github.com/nishanth-kj/Rapid-Internet-Download-Engine/blob/main/LICENSE",
  authorName: "Nishanth K J",
  authorUrl: "https://github.com/nishanth-kj",
  version: rootVersion(),
  keywords: [
    "RIDE",
    "Rapid Internet Download Engine",
    "RIDE download manager",
    "Windows download manager",
    "macOS download manager",
    "Linux download manager",
    "Android download manager",
    "segmented download manager",
    "resume downloads",
    "pause and resume downloader",
    "browser download handoff",
    "BitTorrent download manager",
    "Rust desktop downloader",
    "1nternet Downloader",
    "1IDM",
  ],
} as const;

export function withBase(path: string): string {
  const base = import.meta.env.BASE_URL.replace(/\/+$/, "");
  const clean = path.startsWith("/") ? path : `/${path}`;
  return `${base}${clean}`;
}
