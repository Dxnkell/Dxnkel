# DXNKEL Launcher — Design System

The canonical reference for the launcher's visual language, extracted from the
**real** source (`launcher/src/theme.css`, `shell.css`, `style.css`,
`palette.ts`, `ui.ts`, `controls.ts`, `main.ts`). Every rule here is enforced by
code that ships today. New UI must reuse these tokens and components — no ad-hoc
colors, no one-off spacing.

> Scope: this documents what exists. It introduces no new screen, control, or
> value. Where a contract is only partially verified, it says so.

---

## 1. Color tokens

All color flows from **14 semantic tokens** defined per theme in `theme.css`.
Components never hardcode a palette value; they reference a token.

| Token | Role |
|---|---|
| `--bg` | Primary window canvas |
| `--bg-elevated` | Cards, side rail, top bar, slide-over panels |
| `--surface` | Inputs, buttons, segmented tracks, badges |
| `--surface-hover` | Hover state for interactive surfaces |
| `--border` | 1px structural dividers |
| `--border-strong` | Emphasized borders, active outlines, focus frames |
| `--fg` | Primary text & high-emphasis icons |
| `--fg-muted` | Secondary labels, descriptions, metadata |
| `--fg-subtle` | Tertiary captions, placeholders, inactive glyphs |
| `--accent` | Primary interactive fill (Play button, active ticks) |
| `--accent-fg` | Ink on top of `--accent` |
| `--ok` | Configured / verified readiness |
| `--warn` | Missing / caution / stderr |
| `--danger` | Error / destructive |

**Status is never color-only.** `--ok`/`--warn`/`--danger` always appear with an
icon and/or text label (WCAG 2.2 §1.4.1). Example: the facts-bar runtime chip
pairs a status dot with a text count.

### Permitted non-token colors
Only two categories, both intentional and documented:
- **OS affordance:** the window **close** button hover (`#c42b1c`/white) matches
  the platform's destructive-close convention across all themes.
- **Brand links:** the rail's community (`#4641d9`) and Ko-fi (`#1e9fd6`) buttons
  use each service's brand color via the local `--link-bg`/`--link-hi` vars.

## 2. Themes (light + dark)

Six presets select the 14 tokens via `:root[data-theme="…"]`, mirrored in
`palette.ts` `PALETTE_PRESETS`. Each sets `color-scheme` so native controls and
scrollbars match.

| Preset | Scheme | Character |
|---|---|---|
| Ember | dark | Default; warm orange accent |
| Obsidian | dark | Neutral monochrome |
| Zinc | dark | Cool grey |
| Ink | dark | Pure-black, maximum contrast |
| Paper | light | Warm off-white |
| Chalk | light | Neutral light grey |

Users may also hand-tune tokens in the in-app Palette Studio (`palette.ts`); a
custom palette persists and is applied the same way (via `data-theme` + inline
vars). The theme chips expose `aria-pressed`.

## 3. Typography

Per-locale font stacks (`shell.css`) so CJK and Arabic render with correct
glyphs; Latin locales lead with **Archivo** then Segoe UI Variable / system.

| Token | Use |
|---|---|
| `--font-display` | Headings, wordmark, section titles |
| `--font-sans` | Body, labels, controls |
| `--font-mono` | Console output, numeric telemetry, hex fields |

Arabic (`[lang]`-scoped) swaps to a Noto Sans Arabic / Tahoma stack; `dir="rtl"`
is set on `<html>` by `i18n.ts`, with FSI/PDI isolation on interpolated values.

## 4. Spacing, radius, elevation

- **Radius:** `--radius-xs` (≈6px), `--radius-sm`/`--r` (8px), `--radius-md`
  (10px), `--radius-pill` (999px). Cards and controls use the small/medium steps;
  pills for chips/badges.
- **Rail width:** `--rail-width` (212px desktop; collapses to 68px icon-rail and
  176/186px at breakpoints).
- **Elevation:** conveyed by `--bg-elevated`/`--surface` layering + `--border`,
  not heavy shadows; the primary button adds a subtle inset sheen only.

## 5. Components

Defined in `style.css`/`shell.css`, assembled in `main.ts`, with shared helpers
in `ui.ts` (`renderChoices`, `renderSwitch`, `navigationIndex`, `esc`).

| Component | Notes |
|---|---|
| Button | `.btn` with `primary` / `ghost` / `sm` / `icon-only`. Icon-only buttons carry `aria-label`. |
| Card / section | `.card`, `.quick-card`, `section-head` + `section-title`. |
| Select | `.select-native` (native `<select>` for OS a11y), labeled. |
| Switch / radio | `renderSwitch` / `renderChoices`; keyboard + `aria` wired. |
| Segmented control | `renderSegmentedHtml`, `role` + roving focus. |
| Tabs | Rail (`role="tablist"` vertical) + Settings underline-tabs; roving `tabindex` (0 selected / −1 rest), arrow-key nav, `aria-selected`. |
| Tooltip | `title` attribute (native, keyboard-reachable). |
| Modal / dialog | Version dialog: `aria-labelledby`, focus management. |
| Toast / notice | `#notice` with dismiss button (`aria-label`), `role="status"` text. |
| Progress | `.progress-track` `role="progressbar"` + `aria-label`; indeterminate variant. |
| Skeleton / loading | Per-panel loading states (GPU, Account, Technologies). |
| Empty / error | Explicit panels — e.g. Technologies retry, GPU detect failure. |
| Badge / chip | `.nav-pill`, status dots, theme chips, tech badges. |

## 6. Icons

A single in-house SVG set in `controls.ts` (`icons`), currentColor-driven so
icons inherit the active text token. Icon-only controls always pair the glyph
with an `aria-label`.

## 7. Motion

- Transitions on hover, panel swaps, and notices only; durations are short.
- A global `@media (prefers-reduced-motion: reduce)` rule (`style.css`) forces
  `animation-duration`/`transition-duration` to ~0 and caps iterations for every
  element and pseudo-element — including indeterminate progress.
- New motion must be transform/opacity-only and must inherit this rule (no
  per-element animation that bypasses it).

## 8. Accessibility contract (WCAG 2.2 AA target)

Verified in source today:
- **Keyboard:** roving tabindex on tablists/radiogroups; arrow-key navigation
  (`navigationIndex`, RTL-aware); every control reachable.
- **Labels:** icon-only buttons, selects, color inputs, progress, log region, and
  landmarks carry `aria-label`/`aria-labelledby`.
- **Landmarks/roles:** `role="tablist"`/`tab`/`log`/`progressbar`/`group`,
  `aria-controls`, `aria-selected`, `aria-current` on the active view.
- **Focus visible:** focus-frame styling via `--border-strong`.
- **Status not color-only:** icon + text accompany every status color.
- **RTL:** Arabic sets `dir="rtl"` + isolation.
- **Reduced motion:** honored globally.

Not yet formally verified (tracked, NOT RUN here — needs the running Windows
app): per-theme contrast-ratio measurement, a full screen-reader pass, and a
200% text-zoom reflow check.

## 9. Rules for contributors

1. Use a semantic token; never a raw hex (brand/OS exceptions in §1 only).
2. Reuse an existing component before adding one.
3. Every interactive element: keyboard-operable + labeled.
4. Any status color also carries an icon or text.
5. Any animation inherits the reduced-motion rule.
6. Never surface a value you did not measure, or a control that does nothing.
7. `pnpm run build` and `pnpm run test` must stay green.
