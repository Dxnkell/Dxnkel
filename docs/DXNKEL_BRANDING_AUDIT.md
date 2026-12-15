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
| README fork line | `README.md` | "builds on the VODKA … codebase" — see §6 DECISION |
| Sidebar attribution pill | `launcher/src/main.ts` `.wordmark-by` | "VODKA by skuza" — see §6 DECISION |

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

## 6. Fixed in this work

| Change | Scope | Status |
|--------|-------|--------|
| Orphan locale key `vodka nvprofile` → `dxnkel nvprofile` | 12 locale files | **DONE** — key had **zero** live references in `launcher/src`, is not in the localization test's required-message set, and token parity (`<code>`) is preserved. The live CLI binary is `dxnkel`, so the previous text was simply wrong. |

Verification after the change: `pnpm run build` clean, `pnpm run test` 145/145.

---

## 7. Open decisions for the maintainer

These are intentionally **not** changed unilaterally because they touch
attribution or upstream community resources.

1. **README fork base version** (`README.md`, PR #31): currently says the fork
   builds on `VODKA v0.7.1 (0585b40)`. The published release is
   `v0.7.2-dxnkel.1`. Keep `v0.7.1` (the actual upstream base commit) or update
   the prose to `v0.7.2`? — **DECISION**

2. **Sidebar Fluxer / Ko-fi links** (`launcher/src-tauri/src/main.rs`): these
   point to **skuza's own** community server and personal Ko-fi, not DXNKEL's.
   The redesign brief says "remove unnecessary external links", but these are the
   upstream author's real resources — removing them is an attribution/ethics
   call, not a cosmetic one. Keep as skuza's, relabel, or remove? — **DECISION**

3. **"VODKA by skuza" attribution pill** (sidebar): keep as the visible upstream
   credit, or move this credit to an About/Technologies panel and let the sidebar
   show only the DXNKEL wordmark? — **DECISION**

---

## 8. What was explicitly NOT done

- No "from-zero rebuild." The launcher is a mature, released, 145-test app; a
  rebuild would destroy working functionality and conflict with the "no fakes,
  preserve functionality" constraint. This is an **incremental identity pass.**
- No fabricated screens, no fake telemetry, no invented FPS numbers.
- No vendor SDK/DLL bundling, no changes to game files or platform security.
- No renaming of internal identifiers (see §4).
- No release published or re-tagged.
