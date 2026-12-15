# DXNKEL — Branding & Visual Identity Audit

Status labels used below: **DONE** (changed in this work), **KEEP** (intentionally
unchanged), **DECISION** (needs the maintainer's call before changing).

This document inventories every place the strings `VODKA` / `vodka` appear in the
repository and classifies each as **USER-FACING**, **ATTRIBUTION / LEGAL**,
**INTERNAL**, or **HISTORICAL**. DXNKEL is a GPL-3.0-or-later fork of
[VODKA](./VODKA-README.md) by skuza; the goal of this audit is to present a
clean, original DXNKEL identity to end users **without** erasing the legally
required upstream attribution or breaking internal compatibility.

---

## 1. Visual identity (new, original)

| Asset | Path | Notes | Status |
|-------|------|-------|--------|
| Primary symbol ("D" + forward chevron) | `launcher/src/assets/brand/dxnkel-mark.svg` | Monochrome, `currentColor`; themes with the UI | **DONE** |
| App tile / icon | `launcher/src/assets/brand/dxnkel-icon.svg` | Ember mark on `#141210` rounded tile | **DONE** |
| Horizontal lockup | `launcher/src/assets/brand/dxnkel-logo.svg` | Mark + wordmark, for docs/README | **DONE** |
| Favicon (SVG) | `launcher/public/favicon.svg` | Wired in `launcher/index.html` | **DONE** |
| Favicon (PNG 32) | `launcher/public/favicon-32.png` | Rasterized fallback | **DONE** |
| Apple touch icon | `launcher/public/apple-touch-icon.png` | 180×180 | **DONE** |
| Sidebar lockup | `launcher/src/main.ts` (`.wordmark`) | Inline mark + DXNKEL wordmark | **DONE** |

**Design rationale.** The mark is an original geometric "D" ring with a
forward-pointing chevron carved into the counter. The chevron reads as
*frame-forward / fast-forward*, which matches what DXNKEL is: a GPU performance
and frame-generation compatibility runtime. It is recognizable without the
wordmark, works in a single colour, and sits on the Ember accent (`#f97316`).
No part of it is derived from upstream VODKA artwork.

The mark is drawn as raw SVG paths (no external font dependency), so it
rasterizes deterministically on any machine. PNG rasters were produced with the
pre-installed Chromium via Playwright (ImageMagick on this host has no SVG
delegate).

---

## 2. USER-FACING surfaces — already DXNKEL

These are what an end user actually sees. All were already rebranded in prior
work and are verified DXNKEL:

| Surface | Source | Value | Status |
|---------|--------|-------|--------|
| Window title | `launcher/src-tauri/tauri.conf.json` | `DXNKEL` | KEEP (correct) |
| Product name | `launcher/src-tauri/tauri.conf.json` `productName` | `DXNKEL` | KEEP |
| Bundle identifier | `tauri.conf.json` `identifier` | `app.dxnkel.launcher` | KEEP |
| Installer app name | `scripts/dxnkel-setup.nsi` `APP_NAME` | `DXNKEL` | KEEP |
| HTML `<title>` | `launcher/index.html` | `DXNKEL` | KEEP |
| Sidebar wordmark | `launcher/src/main.ts` | `DXNKEL` + new mark | **DONE** |

---

## 3. ATTRIBUTION / LEGAL — must stay (GPL + ethical)

Removing these would break the GPL-3.0 attribution chain or misrepresent whose
work this is. **KEEP.**

| Item | Path | Why kept |
|------|------|----------|
| License | `LICENSE` | GPL-3.0-or-later text |
| Attribution notice | `NOTICE` | Upstream copyright |
| Upstream readme | `docs/VODKA-README.md` | Preserved original project readme |
| License | `LICENSE` | GPL-3.0-or-later full text |
| Attribution notice | `NOTICE` | Upstream copyright — the legally required credit now lives **only** here + `LICENSE` + source headers, not in the app UI |
| Upstream readme | `docs/VODKA-README.md` | Preserved original project readme |

---

## 4. INTERNAL — not user-visible, breaking to rename

These are implementation identifiers. Renaming them risks breaking config
compatibility, update channels, or build wiring, with **zero** user-facing
benefit. **KEEP.**

| Item | Path | Why kept |
|------|------|----------|
| Linux config dir | `linux/` scripts → `~/.config/vodka/` | Existing installs' data path |
| Runner env var | `linux/` → `VODKA_RUNNER` | Stable contract with runtime |
| Linux dir / binary names | `linux/setup.sh`, `run.sh`, `package.py` | Internal packaging layout |
| Update mirror source | `launcher/src-tauri/src/updater.rs` | Internal update channel URL |
| Workspace crate names | `Cargo.toml` members | Renaming breaks the build graph |
| `apps/larp` test argv | `apps/larp/src/main.rs` | Test fixture placeholder only |

> Renaming internal identifiers is explicitly out of scope: it would break
> working installs and the 145-test frontend / Rust suites without changing
> anything a user sees.

---

## 5. HISTORICAL — changelog / provenance

| Item | Path | Why kept |
|------|------|----------|
| Upstream changelog entries | `CHANGELOG.md` (e.g. `vodka nv-profile` / `#906`) | Historical record + contributor credit (rinsrevenge). Rewriting history would falsify provenance. |

---

## 6. Fixed in this work — full UI purge of VODKA / skuza

Per the maintainer's instruction ("delete everything VODKA"), **every
user-facing** VODKA / skuza / Fluxer / Ko-fi reference was removed from the app.
The legal credit (§3) and breaking internals (§4) are the only things kept.

| Change | Scope | Status |
|--------|-------|--------|
| Sidebar "VODKA by skuza" pill removed | `main.ts`, `shell.css` | **DONE** — sidebar now shows only the DXNKEL mark + wordmark |
| Fluxer + Ko-fi rail links removed | `main.ts` | **DONE** |
| Fluxer + Ko-fi URLs removed from allow-list | `src-tauri/src/main.rs` `COMMUNITY_LINKS` | **DONE** (Windows CI compiles) |
| Dead `.rail-link*` / `.wordmark-by` CSS removed | `shell.css` | **DONE** |
| Unused `kofi` icon removed | `controls.ts` | **DONE** (`chat` kept — used by Dashboard + Discord) |
| 7 orphan VODKA/skuza locale keys removed | 12 locales (84 lines) | **DONE** — `Join the VODKA server…`, `Join Fluxer`, `VODKA community`, `Support VODKA`, `Support VODKA on Ko-fi`, `Buy me a Ko-fi`, `by skuza` |
| Stale `DXNKEL by skuza` orphan key removed | `fr.ts` | **DONE** |
| Orphan locale key `vodka nvprofile` → `dxnkel nvprofile` | 12 locales | **DONE** — zero live refs, token parity kept, live binary is `dxnkel` |
| Source comments de-VODKA'd | `shell.css`, `fr.ts`, `ko.ts`, `types.ts` | **DONE** |
| CSS keyframe `vodka-update-slide` → `dxnkel-update-slide` | `style.css` | **DONE** (internal, self-contained) |
| `localStorage` key `vodka.uiScale` → `dxnkel.uiScale` | `main.ts` | **DONE** — with a one-time migration that preserves the user's saved UI-scale (old key read once, copied, removed) |

After the purge, the only remaining `vodka` token in `launcher/src` is the
**legacy migration constant** used to move old users' saved UI-scale to the new
key — which must stay until that migration is retired.

Verification: `pnpm run build` clean, `pnpm run test` **145/145**. (The
`main.rs` allow-list edit is a two-line array change; the Windows `check` CI is
the compile authority.)

---

## 7. Decisions — resolved

The maintainer chose to **remove all user-facing VODKA branding.**

1. **Sidebar Fluxer / Ko-fi links** — **REMOVED.**
2. **"VODKA by skuza" pill** — **REMOVED**; sidebar shows only the DXNKEL mark +
   wordmark.
3. **README fork line** (PR #31): still open. The legal fork acknowledgment lives
   in `NOTICE` + `LICENSE`, so the README prose does **not** need a VODKA version
   line. Recommended: drop the "builds on VODKA v0.7.1" sentence from the README
   body and keep a one-line "License & credits → see NOTICE" pointer. This keeps
   the GPL attribution intact while removing VODKA from the headline prose.
   Pending the maintainer's go-ahead on PR #31.

> **Legal floor (non-negotiable):** `LICENSE`, `NOTICE`, the preserved
> `docs/VODKA-README.md`, and per-file source copyright headers stay. GPL-3.0
> requires the upstream copyright and license to travel with the code. Removing
> *those* would be a license violation, not a rebrand — so they are kept even
> under "delete everything VODKA." They are repository files, not app UI, and no
> end user sees them in the running launcher.

---

## 8. What was explicitly NOT done

- No "from-zero rebuild." The launcher is a mature, released, 145-test app; a
  rebuild would destroy working functionality and conflict with the "no fakes,
  preserve functionality" constraint. This is an **incremental identity pass.**
- No fabricated screens, no fake telemetry, no invented FPS numbers.
- No vendor SDK/DLL bundling, no changes to game files or platform security.
- No renaming of **breaking** internal identifiers — config dirs
  (`~/.config/vodka`), `VODKA_RUNNER`, crate names, the update mirror URL (see
  §4). Self-contained ones that break nothing *were* cleaned (CSS keyframe,
  `localStorage` key with migration).
- No release published or re-tagged.
