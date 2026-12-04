# RIDE name clearance

Status: accepted

The release workflow reads the line above. A tagged release is blocked until it reads
`Status: accepted` (the owner accepts the results below) or the product is renamed. See
[checklist.md](checklist.md).

This is a record of searches, not legal advice or a legal opinion. "No conflict found" in a
search below means only that the search returned nothing relevant on that date. RIDE is
**not** trademark-cleared by anything in this file, and domain, package or store
availability says nothing about trademark rights.

- Proposed name: **RIDE**, expanded as **Rapid Internet Download Engine**
- Product: download manager (desktop app for Windows, macOS and Linux, Android app, browser extension)
- First checks: 2026-12-04

## 1. Existing software named RIDE

Web searches for "RIDE" together with "software", "download manager", "IDE" and the full
name, on 2026-12-04:

| Finding | What it is | Risk for a download manager |
| --- | --- | --- |
| [Robot Framework RIDE](https://github.com/robotframework/RIDE) ([PyPI: robotframework-ride](https://pypi.org/project/robotframework-ride/)) | Open-source test editor (IDE) for Robot Framework, maintained, release 2.2.x; widely known as "RIDE" in software testing | **Material.** Same exact name, also software, also on Windows/macOS/Linux. Different purpose and users, but searches for "RIDE download" or "install RIDE" return it. |
| Dyalog APL "RIDE" (Remote IDE) | Open-source development environment for Dyalog APL | Same name, software, niche audience. |
| RIDE (Milestone S.r.l.) | Motorcycle racing video game series | Same name, software (games), large audience; download sites list it as "RIDE free download". |
| "Ride" consumer apps (ride hailing, cycling, e.g. SIGMA RIDE, TADA, Ride Line) | Mobile apps with "Ride" in the name | Low: different category, but they crowd Play Store results for "RIDE". |
| "Rapid Internet Download Engine" | Exact full name | No other use found; only this project's issues. |
| Download managers with a similar name | "Rapid Downloader" (Windows freeware, 2012), "RAPID" (Reliable Asynchronous Parallel Internet Downloader, GitHub, GPLv3) | Low to medium: similar wording, not the same mark. |

## 2. Trademark registries

**Not yet searched.** The registries' search pages need an interactive session; an
automated search of them is not reliable and was not done. To complete before release:

| Registry | Jurisdiction | Query | Classes | Result | Date | Record links |
| --- | --- | --- | --- | --- | --- | --- |
| USPTO Trademark Search | United States | `RIDE` (word mark), and `RIDE` + `download` | 9 (software), 42 (SaaS/software services) | | | |
| EUIPO eSearch plus / TMview | European Union (TMview also covers national offices) | `RIDE` | 9, 42 | | | |
| WIPO Global Brand Database | International (Madrid) | `RIDE` | 9, 42 | | | |
| IP India public search | India | `RIDE` | 9, 42 | | | |

Record every live mark for `RIDE` in classes 9 or 42, its owner, goods and services, and
status. A live class 9 registration for "RIDE" covering computer software is a blocking
conflict unless the owner decides otherwise with legal advice.

## 3. Domains

DNS delegation (NS records through 8.8.8.8) on 2026-12-04. A domain with NS records is
registered; one without may still be registered, so check with a registrar before relying
on it.

| Domain | Result |
| --- | --- |
| ride.app | registered (Cloudflare DNS) |
| ride.dev | registered (AWS DNS) |
| getride.app | registered |
| ride-engine.com | registered |
| ride.download | no NS records |
| ridedownloader.com | no NS records |
| rapidinternetdownloadengine.com | no NS records |
| rideapp.dev | no NS records |

The website currently lives at `nishanth-kj.github.io/Rapid-Internet-Download-Engine/`,
which doesn't depend on any of these.

## 4. Package names and stores

Checked on 2026-12-04:

| Channel | Name or id | Result |
| --- | --- | --- |
| crates.io | `ride` | taken (unrelated crate, 0.0.1) |
| npm | `ride` | taken (unrelated monkey-patching library) |
| PyPI | `ride`, `robotframework-ride` | taken; the second is Robot Framework RIDE |
| Homebrew cask | `ride` | free |
| Flathub | `io.github.nishanth_kj.ride` | free |
| WinGet | a `RIDE` package identifier | no match found in a code search of microsoft/winget-pkgs; verify with `winget search RIDE` |
| Google Play | app title "RIDE" / "RIDE Download Manager" | **not checked**; the package id is `com.nishanth_kj.ride`. Search the Play Console and the store before the release. |
| Microsoft Store, Mac App Store | "RIDE" | **not checked** (no store listing is planned for this release) |

## 5. Social handles

**Not checked.** Record availability of the handles you intend to use (for example GitHub
organization, X, Mastodon, Reddit) before announcing the name.

## 6. Summary for the owner

- No other **download manager** called RIDE or "Rapid Internet Download Engine" was found.
- The bare name RIDE is already used by other **software**, most visibly the Robot
  Framework IDE and the RIDE racing games. Expect shared search results and possible
  objections; using the full name "RIDE — Rapid Internet Download Engine" everywhere
  reduces, but doesn't remove, the confusion.
- Trademark registries, Google Play, and social handles still have to be searched (sections
  2, 4 and 5).
- If a blocking conflict turns up, alternatives to consider keep the `idr://` scheme and the
  data folder unchanged (they don't depend on the name), so a second rename costs only
  display text and assets.

## Decision

- Decision: accept RIDE
- Decided by, date: Nishanth K J (owner), 2026-12-05
- Notes: accepted for the 0.1.1 pre-release with the checks above as they stand; the
  items marked **not checked** (including trademark registers and Google Play) were not
  done before this decision.
