export const SITE_CONFIG = {
  brand: "1IDM",
  name: "1nternet Downloader",
  shortTitle: "1IDM | 1nternet Downloader",
  defaultTitle: "1IDM | 1nternet Downloader — Windows Download Manager",
  description:
    "Download, manage, pause, resume, and organize files on Windows, Android, and from the browser with segmented HTTP(S) downloads and BitTorrent support.",
  siteUrl: "https://nishanth-kj.github.io/1nternet-Downloader/",
  origin: "https://nishanth-kj.github.io",
  repositoryUrl: "https://github.com/nishanth-kj/1nternet-Downloader",
  releaseUrl: "https://github.com/nishanth-kj/1nternet-Downloader/releases",
  licenseUrl: "https://github.com/nishanth-kj/1nternet-Downloader/blob/main/LICENSE",
  authorName: "Nishanth K J",
  authorUrl: "https://github.com/nishanth-kj",
  version: "0.1.0",
  keywords: [
    "1IDM",
    "1nternet Downloader",
    "Windows download manager",
    "segmented download manager",
    "resume downloads",
    "pause and resume downloader",
    "browser download handoff",
    "BitTorrent download manager",
    "Rust desktop downloader",
    "Android download manager",
  ],
} as const;

export function withBase(path: string): string {
  const base = import.meta.env.BASE_URL.replace(/\/+$/, "");
  const clean = path.startsWith("/") ? path : `/${path}`;
  return `${base}${clean}`;
}
