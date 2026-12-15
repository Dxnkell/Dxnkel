# DXNKEL — UX / UI Audit and Design System

Grounded UX audit of the **actual** launcher, the design system it already
has, and an honest map of the requested "PC-optimization suite" screens onto
what the product really is. Labels: **EXISTS · PARTIAL · BLOCKED · WOULD-BE-FAKE
· NOT RUN**. No screen is reported as done unless it is backed by real code and
real (or clearly-unavailable) data.

- **Repository:** `Dxnkell/dxnkel` · **Date:** 2026-12-15 · audited from source.
- **Environment:** Linux container — frontend builds/tests here; live telemetry
  (FPS, temps, VRAM, power) and the Tauri/Windows shell run only on Windows+GPU.

---

## 1. What DXNKEL's launcher actually is

A **Tauri desktop launcher for one Xbox-Scarlett title** run through the DXNKEL
compatibility layer — not a general NVIDIA-App/Afterburner-style PC tuner. This
distinction drives every scope decision below.

**It is not a blank slate.** The launcher already ships a mature design system:

| Layer | Reality | Evidence |
|---|---|---|
| Theme tokens | 14 CSS custom properties (`--bg`, `--surface`, `--fg`, `--accent`, `--ok`, `--warn`, `--danger`, `--border`, …) | `launcher/src/theme.css` |
| Themes | **6 presets, dark + light**: Ember, Obsidian, Zinc, Ink (dark), Paper, Chalk (light); `color-scheme` set | `theme.css`, `palette.ts` (`PALETTE_PRESETS`) |
| App shell | Left **rail** sidebar + `nav-item`s, top bar, content pane | `shell.css` (1773 lines), `main.ts` |
| Components | Cards, buttons, selects, switches, tooltips, toasts/notices, modals, skeleton/loading, empty/error states | `style.css` (3191 lines), `ui.ts` |
| Icons | In-house set | `controls.ts` `icons` |
| i18n | 12 languages + source English, RTL for Arabic | `locales/*.ts`, `i18n.ts` |
| A11y | ~91 `aria-*`/`role`/focus usages; `prefers-reduced-motion` honored | `main.ts`, `style.css:2497` |
| Panels | Play, PC Setup, Settings, GPU, Mods, Runtimes, Console, Account, Technologies | `main.ts` `TABS` |

**Verdict:** the foundation is already strong. The work is consolidation,
documentation, a11y polish, and a grounded overview screen — **not** a rebuild.

## 2. Information architecture (current)

```
Rail
├── Play        — launch the title, status, quick live chip
├── PC Setup    — system checks & fixes
├── Settings    — graphics / upscaling / keybinds / game / advanced
├── GPU         — detected GPUs, per-feature support, live perf section
├── Mods        — mod list & toggles
├── Runtimes    — signed runtimes & MFG-Unlocker (SHA-256)
├── Console     — captured logs
├── Account     — Discord sign-in, free-access membership
└── Technologies— vendor technology matrix (capability-gated)
```

This IA is coherent for a single-title launcher. The requested suite adds a
different mental model (a multi-game PC tuner); §4 maps the two honestly.

## 3. Design system (formalized from the real code)

- **Color:** semantic tokens only (`--ok`/`--warn`/`--danger` + neutrals +
  `--accent`). Status is never color-only — icons + text accompany it (keeps
  WCAG 2.2 §1.4.1). 6 themes, dark & light, via `data-theme`.
- **Typography:** Archivo (bundled woff2), one family, weight/size hierarchy in
  `style.css`.
- **Spacing/radius/border:** consistent scale in `style.css`; cards use
  `--border` + `--border-strong`.
- **Components:** button (primary/ghost/sm/icon-only), card, select, switch,
  tooltip (`title`), modal/dialog, toast/notice, skeleton/loading, empty & error
  states, badges/chips (added for the Technologies panel).
- **Motion:** transitions on hover/panel swaps; `@media (prefers-reduced-motion:
  reduce)` disables them.
- **A11y target:** WCAG 2.2 AA — focus-visible, keyboard nav, aria labels, RTL.

This section is the canonical spec; new screens must reuse these tokens and
components (no new ad-hoc colors).

## 4. Requested suite → reality map

| Requested screen | Status | Reality |
|---|---|---|
| A. Dashboard | **PARTIAL / BLOCKED** | An overview can be built from real data, but live FPS/temps/VRAM come from the Windows+GPU runtime telemetry — **BLOCKED** here. Buildable as a real screen that shows measured values or an explicit "unavailable" state. |
| B. GPU Center | **EXISTS** | GPU tab + `gpuPanel.ts`: model, driver, VRAM (kept apart from shared RAM), DX feature level, RT tier, per-feature support. |
| C. Performance Center | **PARTIAL / BLOCKED** | GPU perf section + `telemetry.rs` exist; live metrics need hardware → NOT RUN here. Charts can be wired only to real sources. |
| D. AI Optimization | **WOULD-BE-FAKE** | No AI engine exists. The directive forbids faking it. **Not built.** Could be an honest "rule-based safe-settings advisor" instead, clearly not "AI". |
| E. Game Center (library) | **WOULD-BE-FAKE / OUT OF SCOPE** | DXNKEL launches **one** title. A multi-game library/launcher is a different product; a fake library would violate the no-fake rule. |
| F. Frame Generation Center | **PARTIAL** | Covered by Settings (upscaling) + the Technologies tab (DLSS/FSR/XeSS, real-vs-generated distinction). Live FG metrics need hardware. |
| G. Graphics Settings | **EXISTS** | Settings tab — only controls the layer actually changes; already honest. |
| H. System Center | **PARTIAL** | `hardware_info` command exists; a System screen can present it. |
| I. Benchmark Center | **BLOCKED** | Harness exists (`scripts/bench_*.py`); live runs need a GPU + game → faking results is forbidden. UI can show imported real results only. |
| J. Settings | **EXISTS** | Settings + theme (6) + language (12) + account. |
| K. Account & Discord | **EXISTS** | Account tab + real backend OAuth (loopback+PKCE) + server-side membership. Free forever — no paid code. |

**Summary:** ~6/11 already exist or map to real features; 3 (AI Optimization,
Game library, live Benchmark Center) cannot be made real here without faking or
hardware; the rest need live telemetry (Windows+GPU).

## 5. Accessibility status (WCAG 2.2 AA)

| Area | Status |
|---|---|
| Keyboard navigation | EXISTS (nav + arrow handling, tested in `localization.test.mjs`) |
| Focus visible | EXISTS (`focus-visible` styles) |
| Color contrast | PARTIAL — token-based; a per-theme contrast audit is NOT RUN |
| Status not color-only | EXISTS (icon + text with status) |
| Screen-reader labels | PARTIAL — ~91 aria/role usages; full SR pass NOT RUN |
| Reduced motion | EXISTS |
| Scalable text | PARTIAL — rem/em usage; zoom test NOT RUN |
| RTL | EXISTS (Arabic) |

## 6. Motion

Hover/panel/notice transitions exist and respect reduced-motion. No heavy,
main-thread, or layout-thrashing animation is introduced. Any new chart
animation must be transform/opacity-only (GPU-friendly) and off under reduced
motion.

## 7. What can be genuinely built + tested on Linux now (no fakery)

1. **Design-system consolidation** — document tokens, de-duplicate ad-hoc
   values, ensure every component uses semantic tokens. Testable via build +
   existing suites.
2. **Overview/Dashboard screen** — a real panel that renders measured telemetry
   when present and an explicit "unavailable (needs the running game / Windows
   GPU runtime)" state otherwise. No invented numbers.
3. **A11y polish** — per-theme contrast fixes, missing aria labels, zoom check.
4. **Motion pass** — transform/opacity transitions, reduced-motion verified.

Each ships as a small PR with `pnpm run build` + `pnpm run test` green and no
regression to the 137 frontend tests.

## 8. What is BLOCKED or out (and why)

- Live FPS/frametime/temps/VRAM/power charts → **BLOCKED** (Windows + GPU +
  running game). Wire-only; no fake data.
- Windows EXE / Tauri shell render → **BLOCKED** (no WebView/D3D here) → Windows CI.
- AI Optimization, multi-game library, live Benchmark runs → **WOULD-BE-FAKE** →
  not built; honest alternatives noted above.

## 9. Deliverables status (directive §12)

| Deliverable | Status |
|---|---|
| UX audit | **PASS** (this document) |
| Information architecture | **PASS** (§2) |
| Design System | **PASS** (§3; canonical from real code) |
| Reality map of screens | **PASS** (§4) |
| Accessibility report | **PARTIAL** (§5; full SR/contrast pass NOT RUN) |
| All screens designed+integrated | **NOT RUN** — staged; will not fake |
| UI performance report | **NOT RUN** — needs the running Windows app |
| Screenshots | **BLOCKED** — Tauri shell renders only on Windows |
| Missing-features list | **PASS** (§4, §8) |

## 10. Rules kept

No fake data/buttons/screens. Working features preserved. Architecture and
framework unchanged (Tauri + TS). No paid/Pro/subscription. No unmeasured value
reported as real. No merge/release without authorization.

---

*Every claim rests on source inspection or executed tests. Live-data screens are
wired to real sources only; where data needs hardware this environment lacks, it
is BLOCKED, never faked.*
